//! The requests as they travel.

use std::{collections::BTreeMap, fmt};

use griddo_ai::{ModelChoice, UsageReading};
use griddo_contacts::Fields;
use griddo_core::{
    backup::{Backup, BackupId},
    cleanup::{CleanupApp, LastUse},
    device::{Condition, DataSizes, DetectedDevice, DeviceId},
    edit::Edit,
    organize::{OrganizeOptions, Wishes},
    stack::WidgetChange,
    widget::WidgetRef,
};
use griddo_media::MediaId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    contact_view::{
        CompanyAnswer, CompanyQuestion, ContactCopies, ContactView, ContactsDoor, ContactsPlan,
        ContactsView, ContactsWritten, TipPick,
    },
    contacts::TypedLogin,
    failure::{Failure, ServiceError},
    file::FileContent,
    health::{HealthHistory, HealthView},
    photos::{PhotosExported, PhotosView},
    service::Service,
    settings::Settings,
    view::{
        About, AiPreview, AiSuggestion, AiView, BackupLook, BackupsView, DraftView, FoundWidgets,
        Home, PhonePicture, PlanView, ProposalView, Removed, Restored, ScreensView, WidgetPlanView,
        WidgetsView, Written,
    },
};

/// Writes, for each method of the service, the request that calls it and the reply that it gives.
macro_rules! requests {
    ($(
        $request:ident $({ $($field:ident: $type:ty),+ })? => $method:ident -> $reply:ty;
    )+) => {
        /// What the interface can ask for. Each one is a method of [`Service`].
        #[derive(Clone, Deserialize)]
        #[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
        pub enum Request {
            $($request $({ $($field: $type),+ })?),+
        }

        /// Shows only the name: there may be keys, names of apps and pictures in the rest.
        impl fmt::Debug for Request {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(match self {
                    $(Self::$request { .. } => stringify!($request)),+
                })
            }
        }

        impl Service {
            /// Answers a request, whatever brought it.
            pub async fn answer(&self, request: Request) -> Result<Value, Failure> {
                match request {
                    $(Request::$request $({ $($field),+ })? => {
                        let reply: $reply = self.$method($($($field),+)?).await?;
                        to_json(&reply)
                    })+
                }
            }
        }

        /// The reply to each request.
        #[cfg(feature = "ts")]
        #[derive(ts_rs::TS)]
        #[ts(export, rename_all = "camelCase")]
        #[expect(dead_code, reason = "only the TypeScript version is used")]
        struct Replies {
            $($method: $reply),+
        }
    };
}

requests! {
    Devices => devices -> Vec<DetectedDevice>;
    Connect { id: DeviceId } => connect -> Home;
    StartDemo => start_demo -> Home;
    Disconnect => disconnect -> ();
    Refresh => refresh -> Home;
    Icon { identifier: String } => icon -> String;
    FirstScreen => first_screen -> Option<String>;
    Condition => condition -> Condition;
    NewPicture { have: Option<Vec<String>> } => new_picture -> Option<PhonePicture>;

    Preview { edit: Edit } => preview -> ScreensView;
    Edit { edit: Edit, make_room: bool } => edit -> DraftView;
    Undo => undo -> DraftView;
    Redo => redo -> DraftView;
    Reset => reset -> DraftView;
    GuessWishes => guess_wishes -> Wishes;
    Organize { wishes: Wishes, options: OrganizeOptions } => organize -> DraftView;

    MarkWidgets => mark_widgets -> Home;
    FindWidgets => find_widgets -> FoundWidgets;
    NameWidget { widget: WidgetRef, name: String } => name_widget -> WidgetsView;
    ForgetNickname { name: String } => forget_nickname -> WidgetsView;
    PlanWidgetChange { change: WidgetChange } => plan_widget_change -> WidgetPlanView;
    WriteWidgetChange { fingerprint: String } => write_widget_change -> Written;
    AddDemoWidget { size: String } => add_demo_widget -> ();

    AnalyzePhotos => analyze_photos -> PhotosView;
    Photos => photos -> Option<PhotosView>;
    FindRepeated => find_repeated -> PhotosView;
    PhotoPreview { id: MediaId } => photo_preview -> Option<String>;
    ExportPhotos { ids: Vec<MediaId>, with_the_rest: bool, keep_list: bool } => export_photos -> PhotosExported;
    StopPhotos => stop_photos -> ();

    MeasureHealth => measure_health -> HealthView;
    Health => health -> Option<HealthView>;
    HealthHistory => health_history -> HealthHistory;
    ForgetHealth { key: String } => forget_health -> HealthHistory;
    StopHealth => stop_health -> ();

    Propose => propose -> ProposalView;
    Write { fingerprint: String } => write -> Written;
    Backups => backups -> BackupsView;
    SaveBackup => save_backup -> Backup;
    ImportBackup { file: FileContent } => import_backup -> Backup;
    LookAtBackup { id: BackupId } => look_at_backup -> BackupLook;
    Restore { id: BackupId } => restore -> Restored;

    Cleanup => cleanup -> Vec<CleanupApp>;
    SetLastUses { uses: BTreeMap<String, Option<LastUse>> } => set_last_uses -> Vec<CleanupApp>;
    MeasureData { bundle_ids: Vec<String> } => measure_data -> DataSizes;
    PlanRemoval { chosen: Vec<String>, warned: Vec<String> } => plan_removal -> PlanView;
    Remove { fingerprint: String } => remove -> Removed;
    StopRemoval => stop_removal -> ();

    About => about -> About;
    Settings => settings -> Settings;
    SaveSettings { settings: Settings } => save_settings -> Settings;

    Ai => ai -> AiView;
    SetAiKey { provider: String, key: String, keep: bool } => set_ai_key -> AiView;
    ForgetAiKey { provider: String } => forget_ai_key -> AiView;
    TestAiKey { provider: String, key: String } => test_ai_key -> Vec<ModelChoice>;
    AiModels => ai_models -> Vec<ModelChoice>;
    AiPreview { wishes: Wishes, words: String } => ai_preview -> AiPreview;
    AiOrganize { wishes: Wishes, words: String } => ai_organize -> AiSuggestion;
    AiReadUsage { files: Vec<FileContent> } => ai_read_usage -> UsageReading;
    AiCancel => ai_cancel -> ();

    ContactsDoor => contacts_door -> ContactsDoor;
    EnterContacts { login: Option<TypedLogin>, keep: bool } => enter_contacts -> ContactsView;
    ReadContacts => read_contacts -> ContactsView;
    Contacts => contacts -> Option<ContactsView>;
    LeaveContacts => leave_contacts -> ();
    PickTips { picks: Vec<TipPick>, is_on: bool } => pick_tips -> Vec<ContactView>;
    ContactFields { id: String, tip: Option<String> } => contact_fields -> Fields;
    EditContact { id: String, fields: Fields } => edit_contact -> ContactView;
    DropContactEdit { id: String } => drop_contact_edit -> ContactView;
    FillCompany { ids: Vec<String>, company: String } => fill_company -> Vec<ContactView>;
    PlanContacts => plan_contacts -> ContactsPlan;
    WriteContacts { fingerprint: String } => write_contacts -> ContactsWritten;
    StopContacts => stop_contacts -> ();
    ContactCopies => contact_copies -> ContactCopies;
    PlanContactCopy { id: String } => plan_contact_copy -> ContactsPlan;
    CompanyQuestion => company_question -> CompanyQuestion;
    AskCompanies => ask_companies -> CompanyAnswer;
    ModelsForPeople => models_for_people -> Vec<ModelChoice>;
}

fn to_json(reply: &impl Serialize) -> Result<Value, Failure> {
    Ok(serde_json::to_value(reply).map_err(ServiceError::BadReply)?)
}

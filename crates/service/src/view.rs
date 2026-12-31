//! What the interface gets to show.

use griddo_ai::{Provider, Tokens};
use griddo_core::{
    backup::Backup,
    compare::Change,
    device::{DeviceInfo, InstalledApp},
    grid::{Cell, GridSpec, Span},
    item::{GridSize, ItemId, ItemKind},
    layout::Layout,
    nickname::Doubt,
    removal::RemovedApp,
    widget::{ClaudeWidget, WidgetContent, WidgetPosition, WidgetRef},
};
use serde::Serialize;
use std::fmt;

/// The open iPhone.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Home {
    pub device: DeviceInfo,
    pub grid: GridSpec,
    /// Everything on the screens and in the dock.
    pub items: Vec<ItemView>,
    /// Apps that the person installed and that are only in the App Library.
    pub library: Vec<AppName>,
    /// The screens as they are on the iPhone.
    pub now: ScreensView,
    pub draft: DraftView,
    /// The copy with the screens as they are on the iPhone, unless it could not be saved.
    pub copy: Option<Backup>,
    /// What the iPhone did by itself with the last screens that were sent, when nobody saw how that
    /// ended. `None` too when it still has the ones from before.
    pub aftermath: Option<Aftermath>,
    pub widgets: WidgetsView,
}

/// The widgets, one by one, with those inside the stacks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WidgetsView {
    pub widgets: Vec<WidgetView>,
    /// Names that may be of more than one widget now.
    pub doubts: Vec<Doubt>,
    /// Whether this iPhone takes stacks and copies made here.
    pub can_change: bool,
}

/// One widget. What the person chose in it stays in Rust.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WidgetView {
    pub at: WidgetRef,
    /// Name of its app.
    pub app: String,
    pub icon: Option<String>,
    /// What kind of widget of Claude it is, when it is one.
    pub claude: Option<ClaudeWidget>,
    pub size: GridSize,
    pub nickname: Option<String>,
    /// Whether the iPhone tells what was chosen in it, so that it can be checked after a write.
    pub has_choice: bool,
}

/// What came since the person went to add a widget.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FoundWidgets {
    pub home: Home,
    pub new: Vec<WidgetRef>,
    /// Widgets that were there and show something else now.
    pub changed: Vec<WidgetRef>,
}

/// How a change inside the widgets would leave the screens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WidgetPlanView {
    /// Goes back with the yes, to say what it is about.
    pub fingerprint: String,
    pub items: Vec<ItemView>,
    pub after: ScreensView,
}

/// What became of a widget, or of a whole stack, after a write.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WidgetCheckView {
    /// `None` when it is not there any more.
    pub id: Option<ItemId>,
    /// The name that the person gave, or the one of its app.
    pub name: String,
    pub position: WidgetPosition,
    pub content: WidgetContent,
    /// How many widgets were in the stack. One for a widget that is alone.
    pub had: usize,
    pub has: usize,
    pub reordered: bool,
    /// Whether nothing is left for the person to look at on the iPhone.
    pub confirmed: bool,
}

/// An app, by the id that gives its icon and by the name to show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AppName {
    pub bundle_id: String,
    pub name: String,
}

impl From<&InstalledApp> for AppName {
    fn from(app: &InstalledApp) -> Self {
        Self {
            bundle_id: app.bundle_id.clone(),
            name: app.name.clone(),
        }
    }
}

/// A layout ready to be drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ScreensView {
    pub layout: Layout,
    /// Place of each entry of each screen, in the same order. `None` for what does not fit.
    pub cells: Vec<Vec<Option<Cell>>>,
}

/// An app, a site or a widget.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ItemView {
    pub id: ItemId,
    pub kind: ItemKind,
    pub name: String,
    pub size: GridSize,
    /// `None` when this version does not know the size.
    pub span: Option<Span>,
    /// What to ask an icon for. A widget has the one of its app.
    pub icon: Option<String>,
    /// Whether iOS took the app away to free space, leaving its icon and its data.
    pub offloaded: bool,
}

impl From<&InstalledApp> for ItemView {
    /// An app that is only in the App Library, as it will be on a screen.
    fn from(app: &InstalledApp) -> Self {
        Self {
            id: ItemId::of_app(&app.bundle_id),
            kind: ItemKind::App,
            name: app.name.clone(),
            size: GridSize::Icon,
            span: Some(Span::ICON),
            icon: Some(app.bundle_id.clone()),
            offloaded: app.offloaded,
        }
    }
}

/// The layout that the person is working on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DraftView {
    pub layout: Layout,
    /// The same as in [`ScreensView`].
    pub cells: Vec<Vec<Option<Cell>>>,
    /// Whether it is different from what is on the iPhone.
    pub changed: bool,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// What will happen if the person says yes to the draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProposalView {
    /// Goes back with the yes, to say what it is about.
    pub fingerprint: String,
    pub changes: Vec<Change>,
    /// Widgets that may forget their settings.
    pub widgets: Vec<ItemId>,
    /// Apps that are only in the App Library and will get an icon on the last screen. Apps of
    /// iOS may do the same, and there is no way to know which.
    pub coming_back: Vec<ItemView>,
    /// The screens as they should be in the end, with what comes back.
    pub after: ScreensView,
}

/// What the iPhone did with the new screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum WriteOutcome {
    /// What was asked for, except maybe for the place of a widget on its screen.
    Done,
    /// Nothing, which is what happens when its screen is locked.
    Ignored,
    /// Something in between.
    Different,
}

/// The result of a write.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Written {
    pub outcome: WriteOutcome,
    /// From what was asked for to what is there. Empty when nothing was done.
    pub differences: Vec<Change>,
    pub aftermath: Aftermath,
    /// The copy to go back to.
    pub backup: Backup,
    /// The iPhone as it is now. When it is not as asked, the draft is still there to try again.
    pub home: Home,
}

/// What an iPhone does by itself when it gets new screens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Aftermath {
    /// Names of what is no longer on the screens.
    pub missing: Vec<String>,
    /// What appeared without being asked for.
    pub unexpected: Vec<ItemId>,
    /// Apps that were only in the App Library and now are on the last screen.
    pub came_back: Vec<ItemId>,
    /// Screens where the iPhone chose other places for the widgets, among the same icons in the
    /// same order.
    pub adjusted: Vec<usize>,
    /// Widgets that lost what the person had chosen in them, such as a city.
    pub reset: Vec<ItemId>,
    pub widgets: Vec<WidgetCheckView>,
}

/// The copies of the screens of this iPhone, the newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BackupsView {
    /// Where they are on the computer.
    pub folder: String,
    pub backups: Vec<Backup>,
    /// Files that are not what they should be.
    pub unreadable: Vec<String>,
}

/// What a copy would give on the iPhone of now, before it goes to the draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BackupLook {
    pub screens: ScreensView,
    /// Whether the iPhone already lists its screens like this, which leaves nothing to write.
    pub same: bool,
    /// Names of the apps of the copy that the iPhone no longer has.
    pub gone: Vec<String>,
    /// Names of what else the copy has and the screens do not, such as a widget that was taken off
    /// or an app that is only in the App Library.
    pub away: Vec<String>,
    /// What the copy does not have. It goes to the end.
    pub added: Vec<ItemId>,
}

/// A copy that went to the draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Restored {
    pub draft: DraftView,
    /// The same as in [`BackupLook`].
    pub gone: Vec<String>,
    /// The same as in [`BackupLook`].
    pub away: Vec<String>,
    /// What the copy did not have. It went to the end.
    pub added: Vec<ItemId>,
}

/// The apps that will be removed if the person says yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PlanView {
    /// Goes back with the yes, to say what it is about.
    pub fingerprint: String,
    pub apps: Vec<InstalledApp>,
}

/// The result of a removal.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Removed {
    pub apps: Vec<RemovedApp>,
    /// Copy of the screens from before the first removal.
    pub backup: Backup,
    /// Code of what made the work stop before the end of the list.
    pub stopped_by: Option<String>,
    /// The iPhone as it is now, unless it could not be read.
    pub home: Option<Home>,
}

/// This program, and what it knows before an iPhone is open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct About {
    pub version: &'static str,
    /// The limits that most iPhones have.
    pub grid: GridSpec,
    /// Whether there were settings that could not be used when the program started, so that the
    /// person has to choose again.
    pub settings_lost: bool,
}

/// The AI in use and the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AiView {
    pub providers: Vec<Provider>,
    /// Id of the one in use.
    pub provider: String,
    pub model: Option<String>,
    pub has_key: bool,
    /// Whether the password manager of the system answers. Without it, a key lasts until the
    /// app closes.
    pub can_keep_key: bool,
    /// Whether there is nothing left to set up.
    pub ready: bool,
}

/// Everything that would be sent to the AI, for the person to read before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AiPreview {
    /// `None` for the provider that the person described.
    pub provider: Option<String>,
    pub address: String,
    pub model: Option<String>,
    pub instructions: String,
    pub text: String,
}

/// A suggestion of the AI that went to the draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AiSuggestion {
    pub draft: DraftView,
    /// What the AI did, in its own words.
    pub summary: String,
    /// What the AI left out. Widgets stayed on their screen, and the rest went to the end.
    pub forgotten: Vec<ItemId>,
    pub tokens: Tokens,
}

/// A screenshot that the person has just taken.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PhonePicture {
    /// What tells it from the others on the same iPhone.
    pub name: String,
    /// Ready to be shown.
    pub source: String,
}

/// Shows nothing of what the person has on the iPhone.
impl fmt::Debug for PhonePicture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PhonePicture")
    }
}

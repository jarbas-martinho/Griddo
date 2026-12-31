//! What the interface can ask for, whatever carries the question.
//!
//! The window of the app and the browser used in development send the same [`Request`]s to a
//! [`Service`], which keeps the open iPhone, the open contacts, the draft and the settings. The
//! rules live in [`griddo_core`] and [`griddo_contacts`]: nothing here writes to an iPhone or to an
//! account, or removes an app, without the fingerprint of what the person approved.

mod agenda;
mod ai;
mod contact_view;
mod contacts;
mod event;
mod failure;
mod file;
mod health;
mod job;
mod photos;
mod request;
mod service;
mod settings;
mod steady;
mod vault;
mod view;
mod widgets;
mod work;

pub use contact_view::{
    CompanyAnswer, CompanyQuestion, ContactCopies, ContactCopyView, ContactView, ContactsDoor,
    ContactsPlan, ContactsView, ContactsWritten, PlannedContact, RepeatedView, TipPick, TipView,
};
pub use contacts::{AddressBooks, ICloud, PASSWORD_PAGE, TypedLogin};
pub use event::{ContactsStep, Event, PhotosStep};
pub use failure::Failure;
pub use file::FileContent;
pub use health::{AppHealth, DataReading, HealthHistory, HealthView, Told};
pub use photos::{PhotoView, PhotosExported, PhotosView};
pub use request::Request;
pub use service::{Computer, Service};
pub use settings::{
    CableSettings, ContactSettings, HealthSettings, PhotoSettings, PictureSettings, Settings, Theme,
};
pub use vault::{MemoryVault, SystemVault, Vault, VaultError};
pub use view::{
    About, Aftermath, AiPreview, AiSuggestion, AiView, AppName, BackupLook, BackupsView, DraftView,
    FoundWidgets, Home, ItemView, PlanView, ProposalView, Removed, Restored, ScreensView,
    WidgetCheckView, WidgetPlanView, WidgetView, WidgetsView, WriteOutcome, Written,
};
pub use widgets::CLAUDE_PAGE;

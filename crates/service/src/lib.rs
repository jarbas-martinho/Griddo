//! What the interface can ask for, whatever carries the question.
//!
//! The window of the app and the browser used in development send the same [`Request`]s to a
//! [`Service`], which keeps the open iPhone, the draft and the settings. The rules live in
//! [`griddo_core`]: nothing here writes to an iPhone or removes an app without the fingerprint
//! of what the person approved.

mod ai;
mod event;
mod failure;
mod file;
mod request;
mod service;
mod settings;
mod steady;
mod vault;
mod view;
mod work;

pub use event::Event;
pub use failure::Failure;
pub use file::FileContent;
pub use request::Request;
pub use service::{Computer, Service};
pub use settings::{CableSettings, PictureSettings, Settings, Theme};
pub use vault::{MemoryVault, SystemVault, Vault, VaultError};
pub use view::{
    About, Aftermath, AiPreview, AiSuggestion, AiView, AppName, BackupLook, BackupsView, DraftView,
    Home, ItemView, PlanView, ProposalView, Removed, Restored, ScreensView, WriteOutcome, Written,
};

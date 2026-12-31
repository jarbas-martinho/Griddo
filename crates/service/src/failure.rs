//! Errors as the interface sees them.

use std::{fmt, io};

use griddo_ai::{AiError, OrganizeError};
use griddo_contacts::{AccountError, ChangeError, copies::CopyError};
use griddo_core::{
    CoreError, backup::BackupError, device::DeviceError, edit::EditError, health::HistoryError,
    nickname::NicknameError, removal::RemovalError, stack::WidgetChangeError, write::WriteError,
};
use griddo_media::MediaError;
use serde::Serialize;
use thiserror::Error;

use crate::{agenda::NoSuchContact, vault::VaultError};

/// Why a request could not be answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Failure {
    /// Stable identifier, which picks the text that the person reads.
    pub code: String,
    /// Technical description in English, for whoever reports a problem. It may name apps and
    /// folders, so it goes to the screen and never to a log.
    pub detail: String,
}

impl Failure {
    fn new(code: &str, error: impl fmt::Display) -> Self {
        Self {
            code: code.to_owned(),
            detail: error.to_string(),
        }
    }
}

/// What can go wrong in the service itself.
#[derive(Debug, Error)]
pub(crate) enum ServiceError {
    #[error("no iPhone is open")]
    NoIphone,
    #[error("there is nothing to compare the widgets with")]
    NoWidgetsBefore,
    #[error("the draft has to be written or undone first")]
    DraftOpen,
    #[error("something else is being done with this iPhone")]
    Busy,
    #[error("the photos were not analysed yet")]
    NoAnalysis,
    #[error("no folder was chosen")]
    NoFolder,
    #[error("the person gave up waiting")]
    Cancelled,
    #[error("the address of the USB service is not like 127.0.0.1:27015")]
    BadCableAddress,
    #[error("the address of the contacts is not valid or not safe")]
    BadContactsAddress,
    #[error("no account of contacts is open")]
    NoAccount,
    #[error("no e-mail and password were given")]
    NoLogin,
    #[error("this is not an e-mail")]
    BadEmail,
    #[error("this is not a password that Apple made for an app")]
    NotAppPassword,
    #[error("the settings could not be saved: {0}")]
    SettingsNotSaved(io::Error),
    #[error("the reply could not be sent: {0}")]
    BadReply(serde_json::Error),
}

impl ServiceError {
    fn code(&self) -> &'static str {
        match self {
            Self::NoIphone => "service.noIphone",
            Self::NoWidgetsBefore => "widget.noBefore",
            Self::DraftOpen => "widget.draftOpen",
            Self::Busy => "service.busy",
            Self::NoAnalysis => "photos.noAnalysis",
            Self::NoFolder => "photos.noFolder",
            Self::Cancelled => "ai.cancelled",
            Self::BadCableAddress => "settings.badCableAddress",
            Self::BadContactsAddress => "settings.badContactsAddress",
            Self::NoAccount => "contacts.noAccount",
            Self::NoLogin => "contacts.noLogin",
            Self::BadEmail => "contacts.badEmail",
            Self::NotAppPassword => "contacts.notAppPassword",
            Self::SettingsNotSaved(_) => "settings.notSaved",
            Self::BadReply(_) => "service.badReply",
        }
    }
}

macro_rules! failures {
    ($($error:ty),+ $(,)?) => {$(
        impl From<$error> for Failure {
            fn from(error: $error) -> Self {
                Self::new(error.code(), error)
            }
        }
    )+};
}

failures!(
    AccountError,
    AiError,
    BackupError,
    ChangeError,
    CopyError,
    CoreError,
    DeviceError,
    EditError,
    HistoryError,
    MediaError,
    NicknameError,
    NoSuchContact,
    OrganizeError,
    RemovalError,
    ServiceError,
    VaultError,
    WidgetChangeError,
    WriteError,
);

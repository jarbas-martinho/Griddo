//! The contacts of an iCloud account, over CardDAV (RFC 6352).
//!
//! It only reads: `PROPFIND` and `REPORT` are the only requests here, and none of them changes an
//! account. The password goes to the servers of Apple and to nowhere else.

mod answer;
mod book;
mod login;

pub use book::{AddressBook, Contents, Options, StoredCard};
pub use login::{AppPassword, Login, Server};

use std::time::Duration;

use thiserror::Error;

/// What can go wrong with the account. None of them has data of the person.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ICloudError {
    #[error("the account does not take this e-mail and this password")]
    WrongPassword,
    #[error("the account does not let its contacts be read")]
    NotAllowed,
    /// With how long to wait, when the server says it.
    #[error("the server asked to wait")]
    Busy(Option<Duration>),
    #[error("the server took too long")]
    TimedOut,
    #[error("the server cannot be reached")]
    Unreachable,
    /// The password would go to a place that nobody chose.
    #[error("the server pointed to an address that is not its own")]
    StrangeAddress,
    #[error("the address of the server is not valid or not safe")]
    BadAddress,
    #[error("the account has no address book")]
    NoAddressBook,
    /// The server gave only a part of the address book, and a part is not enough to decide.
    #[error("the server gave only a part of the contacts")]
    Incomplete,
    #[error("the answer of the server makes no sense")]
    BadAnswer,
    #[error("the server answered {0}")]
    Failed(u16),
}

impl ICloudError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::WrongPassword => "icloud.wrongPassword",
            Self::NotAllowed => "icloud.notAllowed",
            Self::Busy(_) => "icloud.busy",
            Self::TimedOut => "icloud.timedOut",
            Self::Unreachable => "icloud.unreachable",
            Self::StrangeAddress => "icloud.strangeAddress",
            Self::BadAddress => "icloud.badAddress",
            Self::NoAddressBook => "icloud.noAddressBook",
            Self::Incomplete => "icloud.incomplete",
            Self::BadAnswer => "icloud.badAnswer",
            Self::Failed(_) => "icloud.failed",
        }
    }
}

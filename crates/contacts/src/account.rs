//! The contract between Griddo and an account with contacts.
//!
//! `crates/contacts-icloud` implements it for iCloud. An account only carries cards: every rule
//! about what may be written is in this crate.

use std::{fmt, time::Duration};

use async_trait::async_trait;
use thiserror::Error;

use crate::card::Card;

/// Where a card is in the account. It may have the number of the account, so it is not for a log.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CardId(String);

impl CardId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for CardId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CardId(…)")
    }
}

/// A card as the account keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredCard {
    pub id: CardId,
    /// Changes with the card. It is how to know that nobody changed it in the meantime.
    pub version: String,
    pub card: Card,
}

/// What came out of an account.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    pub cards: Vec<StoredCard>,
    /// Cards that Griddo does not understand. They are only counted.
    pub unreadable: usize,
}

/// A card that passed every check and that the person approved.
///
/// Only this crate creates one, so the code that talks to an account cannot be asked to write
/// anything else, and it takes the card away, so it cannot do it twice.
#[must_use = "an approved card does nothing until it is sent to the account"]
pub struct ApprovedCard {
    id: CardId,
    version: String,
    text: String,
}

impl ApprovedCard {
    pub(crate) fn new(id: CardId, version: String, card: &Card) -> Self {
        let text = card.file_text();
        Self { id, version, text }
    }

    /// Skips the approval. Only for tests of crates that implement the contract.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_tests(id: CardId, version: impl Into<String>, card: &Card) -> Self {
        Self::new(id, version.into(), card)
    }

    pub fn id(&self) -> &CardId {
        &self.id
    }

    /// The version that the person saw. With any other, the account has to refuse the card.
    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

impl fmt::Debug for ApprovedCard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ApprovedCard(…)")
    }
}

#[async_trait]
pub trait ContactAccount: Send + Sync {
    /// Who the account is of. It only keeps the copies of two accounts apart.
    fn owner(&self) -> &str;

    /// Every card. A part of them is an error, never an answer. `progress` is told how many were
    /// read, and of how many.
    async fn read(
        &self,
        progress: &(dyn Fn(usize, usize) + Send + Sync),
    ) -> Result<Contents, AccountError>;

    /// Only these cards. One that does not exist any more is not in the answer.
    async fn read_some(&self, ids: &[CardId]) -> Result<Contents, AccountError>;

    /// Sends a card once, and never again by itself: an error may come after it arrived.
    ///
    /// The account has to refuse it with [`AccountError::Changed`] if the card is not in the
    /// approved version any more. It never creates a card.
    async fn write_card(&self, card: ApprovedCard) -> Result<(), AccountError>;
}

/// What can go wrong with an account. None of them has data of the person.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AccountError {
    #[error("the account does not take this e-mail and this password")]
    WrongPassword,
    #[error("the account does not allow it")]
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
    /// The server gave only a part of the contacts, and a part is not enough to decide.
    #[error("the server gave only a part of the contacts")]
    Incomplete,
    #[error("the answer of the server makes no sense")]
    BadAnswer,
    /// Somebody changed or deleted the card, maybe in the iPhone. It was not written.
    #[error("the card is not the one that was approved any more")]
    Changed,
    /// The account does not tell one version of the card from another for sure. Without that, the
    /// card could go over what changed in the iPhone.
    #[error("the account does not say for sure which version of the card it has")]
    NoVersion,
    /// The server does not want this card, and may want the others.
    #[error("the server refused the card with {0}")]
    Refused(u16),
    #[error("the account has no space left")]
    Full,
    #[error("the server answered {0}")]
    Failed(u16),
}

impl AccountError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::WrongPassword => "account.wrongPassword",
            Self::NotAllowed => "account.notAllowed",
            Self::Busy(_) => "account.busy",
            Self::TimedOut => "account.timedOut",
            Self::Unreachable => "account.unreachable",
            Self::StrangeAddress => "account.strangeAddress",
            Self::BadAddress => "account.badAddress",
            Self::NoAddressBook => "account.noAddressBook",
            Self::Incomplete => "account.incomplete",
            Self::BadAnswer => "account.badAnswer",
            Self::Changed => "account.changed",
            Self::NoVersion => "account.noVersion",
            Self::Refused(_) => "account.refused",
            Self::Full => "account.full",
            Self::Failed(_) => "account.failed",
        }
    }

    /// Whether a card may have reached the account in spite of the error.
    pub(crate) fn may_have_arrived(&self) -> bool {
        matches!(
            self,
            Self::TimedOut | Self::Unreachable | Self::BadAnswer | Self::Failed(_)
        )
    }

    /// A clear answer about one card says nothing about the others. After anything else, sending
    /// more would be a risk.
    pub(crate) fn is_about_one_card(&self) -> bool {
        matches!(self, Self::Changed | Self::NoVersion | Self::Refused(_))
    }
}

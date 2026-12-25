//! Errors raised while reading or rebuilding a home screen.

use thiserror::Error;

use crate::item::ItemId;

/// What can go wrong inside the core.
///
/// The messages are for logs. The interface shows its own text, picked by [`CoreError::code`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CoreError {
    /// The iPhone or a backup file sent something that is not a dock followed by screens.
    #[error("unexpected home screen format: {0}")]
    UnexpectedFormat(String),

    /// The bytes are not a property list.
    #[error("invalid property list: {0}")]
    InvalidPlist(String),

    /// The new layout would lose, repeat or invent items, so nothing was built from it.
    #[error(
        "the layout does not hold the same items (missing: {}, repeated: {}, unknown: {})",
        missing.len(),
        repeated.len(),
        unknown.len()
    )]
    ItemsDoNotMatch {
        missing: Vec<ItemId>,
        repeated: Vec<ItemId>,
        unknown: Vec<ItemId>,
    },

    /// There is no way to fit the items within the limits of the iPhone.
    #[error("the items do not fit on the iPhone")]
    NoRoom,
}

impl CoreError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnexpectedFormat(_) => "core.unexpectedFormat",
            Self::InvalidPlist(_) => "core.invalidPlist",
            Self::ItemsDoNotMatch { .. } => "core.itemsDoNotMatch",
            Self::NoRoom => "core.noRoom",
        }
    }
}

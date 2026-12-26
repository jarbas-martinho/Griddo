//! Contacts: what a card says and how it could be tidier.
//!
//! Nothing here talks to the network, and nothing is changed without being asked: an account only
//! takes what this crate checked, copied and got a yes for ([`write::write`]). A card keeps the
//! text that it came with: accepting a suggestion rewrites only the lines that the suggestion is
//! about, so what Griddo does not know stays as it was.

pub mod account;
pub mod card;
pub mod change;
pub mod compare;
pub mod contact;
pub mod copies;
pub mod diagnosis;
pub mod name;
pub mod phone;
pub mod repeated;
pub mod suggest;
pub mod write;

pub use account::{AccountError, ApprovedCard, CardId, ContactAccount, Contents, StoredCard};
pub use card::{Card, CardError, CardFile};
pub use change::{Accepted, ApprovedChanges, ChangeError, ChangePlan};
pub use copies::CopyStore;
pub use diagnosis::Diagnosis;
pub use phone::PhoneRules;
pub use suggest::{Suggestion, suggestions};

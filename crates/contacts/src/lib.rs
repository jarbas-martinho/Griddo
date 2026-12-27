//! Contacts: what a card says and how it could be tidier.
//!
//! Nothing here talks to the network, and nothing is changed without being asked: an account only
//! takes what this crate checked, copied and got a yes for ([`write::write`]). A card keeps the
//! text that it came with: a suggestion, or what the person filled in, only touches the lines that
//! it is about, so what Griddo does not know stays as it was.

pub mod account;
pub mod card;
pub mod change;
pub mod company;
pub mod compare;
pub mod contact;
pub mod copies;
pub mod diagnosis;
pub mod fields;
pub mod label;
pub mod name;
pub mod phone;
pub mod repeated;
pub mod suggest;
pub mod write;

pub use account::{AccountError, ApprovedCard, CardId, ContactAccount, Contents, StoredCard};
pub use card::{Card, CardError, CardFile};
pub use change::{Accepted, ApprovedChanges, ChangeError, ChangePlan, Wanted};
pub use company::{Clue, Companies};
pub use copies::CopyStore;
pub use diagnosis::Diagnosis;
pub use fields::{Address, Entry, Fields};
pub use label::{Kind, Label};
pub use phone::PhoneRules;
pub use suggest::{Suggestion, suggestions};

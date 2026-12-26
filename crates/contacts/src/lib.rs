//! Contacts: what a card says and how it could be tidier.
//!
//! Nothing here talks to an account, a cable or the network, and nothing is changed without
//! being asked. A card keeps the text that it came with: accepting a suggestion rewrites only the
//! lines that the suggestion is about, so what Griddo does not know stays as it was.

pub mod card;
pub mod contact;
pub mod diagnosis;
pub mod name;
pub mod phone;
pub mod repeated;
pub mod suggest;

pub use card::{Card, CardError, CardFile};
pub use diagnosis::Diagnosis;
pub use phone::PhoneRules;
pub use suggest::{Suggestion, suggestions};

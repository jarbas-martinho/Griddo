//! The contacts of an iCloud account, over CardDAV (RFC 6352).
//!
//! It only carries cards. The rules about what may be written are in `griddo-contacts`, which is
//! the only one that creates an [`ApprovedCard`](griddo_contacts::ApprovedCard), and there is no
//! request here that creates or deletes a card. The password goes to the servers of Apple and to
//! nowhere else.

mod answer;
mod book;
mod login;

pub use book::{AddressBook, Options};
pub use login::{AppPassword, Login, Server};

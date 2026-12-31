//! Griddo core: what a home screen is and what may be done to it.
//!
//! Nothing here talks to a cable, a window or the network. The crates around it plug in
//! through the traits in [`device`], and every write to an iPhone has to come out of this
//! crate as an [`approval::ApprovedWrite`] or an [`approval::ApprovedRemoval`].

pub mod approval;
pub mod backup;
pub mod carry;
pub mod check;
pub mod cleanup;
pub mod compare;
pub mod device;
pub mod disk;
pub mod draft;
pub mod edit;
pub mod error;
pub mod grid;
pub mod health;
pub mod item;
pub mod layout;
pub mod matcher;
pub mod names;
pub mod nickname;
pub mod order;
pub mod organize;
pub mod protect;
pub mod raw;
pub mod removal;
pub mod repair;
pub mod snapshot;
pub mod stack;
pub mod stop;
pub mod topics;
pub mod widget;
pub mod write;

pub use error::CoreError;

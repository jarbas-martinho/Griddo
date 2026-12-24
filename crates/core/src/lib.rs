//! Griddo core: what a home screen is and what may be done to it.
//!
//! Nothing here talks to a cable, a window or the network. The crates around it plug in
//! through the traits in [`device`], and every write to an iPhone has to come out of this
//! crate as an [`approval::ApprovedWrite`] or an [`approval::ApprovedRemoval`].

pub mod approval;
pub mod check;
pub mod device;
pub mod error;
pub mod grid;
pub mod item;
pub mod layout;
pub mod raw;
pub mod snapshot;

pub use error::CoreError;

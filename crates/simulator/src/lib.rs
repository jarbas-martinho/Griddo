//! An iPhone and an account of contacts made up in memory, to use and test Griddo without the real
//! ones.
//!
//! They keep what they receive and answer like the real ones, including the ways in which the
//! real ones fail. They have no opinion on how the screens or the cards should look: that belongs
//! to the core and to the crate of the contacts.

mod account;
mod album;
mod demo;
mod gateway;
mod iphone;
mod picture;
mod screens;

pub use account::{AccountFault, SimulatedAccount};
pub use album::{Shot, SimulatedMedia};
pub use gateway::SimulatedGateway;
pub use iphone::{Fault, SimulatedIphone};

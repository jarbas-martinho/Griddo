//! An iPhone made up in memory, to use and test Griddo without a device.
//!
//! It keeps what it receives and answers like the real one, including the ways in which the
//! real one fails. It has no opinion on how the screens should look: that belongs to the core.

mod demo;
mod gateway;
mod iphone;
mod picture;
mod screens;

pub use gateway::SimulatedGateway;
pub use iphone::{Fault, SimulatedIphone};

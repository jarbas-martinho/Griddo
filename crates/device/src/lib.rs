//! Talks to an iPhone over the USB cable.
//!
//! This is the only crate that knows how to reach a real iPhone. It implements the contract of
//! [`griddo_core::device`] on top of the `idevice` library and only carries data: every rule
//! about what may be written or removed lives in the core.
//!
//! The iPhone is reached through the USB service that the system already has: "Apple Devices"
//! or iTunes on Windows, `usbmuxd` on Linux and the one that comes with macOS.

mod config;
mod diagnostics;
mod error;
mod gateway;
mod link;
mod media;
mod photos;
mod service;
mod session;

pub use config::UsbConfig;
pub use diagnostics::BatteryProbe;
pub use gateway::UsbGateway;

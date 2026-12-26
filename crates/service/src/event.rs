//! News for the person who waits.

use griddo_contacts::write::ChangeStep;
use griddo_core::{removal::RemovalStep, write::WriteStep};
use serde::Serialize;

/// What is being done in a request that takes long.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Event {
    Write { step: WriteStep },
    Removal { step: RemovalStep },
    Contacts { step: ContactsStep },
}

/// What is being done with the contacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ContactsStep {
    Entering,
    Reading {
        /// How many are here already.
        number: usize,
        total: usize,
    },
    /// Looking for what could be tidier.
    Looking,
    Writing {
        step: ChangeStep,
    },
}

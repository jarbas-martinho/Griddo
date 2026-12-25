//! News for the person who waits.

use griddo_core::{removal::RemovalStep, write::WriteStep};
use serde::Serialize;

/// What is being done in a request that takes long.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Event {
    Write { step: WriteStep },
    Removal { step: RemovalStep },
}

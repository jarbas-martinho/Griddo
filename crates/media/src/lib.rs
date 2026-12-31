//! The photos and videos of an iPhone: what is there, what is repeated, and copies on the computer.
//!
//! It only reads the iPhone. What it writes goes to the folder that the person chose, never over
//! something that is there, and counts as done only after it was read back from the disk.
//!
//! Names, places and pictures of the person stay in memory. The list of what was copied is saved
//! only when the person says so, next to the copies.

mod exif;
mod export;
mod library;
mod list;
mod look;
mod movie;
mod source;

pub use export::{
    Drive, ExportFailure, ExportOptions, ExportProgress, ExportReport, Exported, Output, OwnDrive,
    export,
};
pub use griddo_core::stop::Stop;
pub use library::{
    Analysis, AnalysisStep, Group, GroupKind, Library, Limits, Media, MediaId, Repeated,
};
pub use look::{Format, Kind};

use griddo_core::device::DeviceError;
use thiserror::Error;

/// Why something about the photos could not be done.
#[derive(Debug, Error)]
pub enum MediaError {
    #[error(transparent)]
    Device(#[from] DeviceError),
    #[error("the person asked to stop")]
    Stopped,
    #[error("there is no such photo in this analysis")]
    UnknownMedia,
    #[error("the photo changed since it was analysed")]
    SourceChanged,
}

impl MediaError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Device(error) => error.code(),
            Self::Stopped => "photos.stopped",
            Self::UnknownMedia => "photos.unknown",
            Self::SourceChanged => "photos.sourceChanged",
        }
    }
}

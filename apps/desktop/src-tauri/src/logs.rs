//! The file that helps to understand a problem.
//!
//! It never has identifiers, names of apps, contacts, passwords or keys. Our crates do not write them, and the others
//! can only write warnings and errors: `idevice` puts the pairing keys and the identifier of the
//! iPhone in its `debug` records, whatever the build.
//!
//! All of them, `idevice` too, write with `tracing`. Its feature `log` hands the records to `log`,
//! where the plugin of Tauri takes them to the file.

use log::LevelFilter;
use tauri::{AppHandle, Runtime};
use tauri_plugin_log::{
    Builder, Error, RotationStrategy, Target, TargetKind, TimezoneStrategy, attach_logger, log,
};

/// The crates of this repository.
const OURS: [&str; 9] = [
    "griddo_ai",
    "griddo_app",
    "griddo_contacts",
    "griddo_contacts_icloud",
    "griddo_core",
    "griddo_device",
    "griddo_media",
    "griddo_service",
    "griddo_simulator",
];

/// Where `idevice` warns at the end of every answer about the apps, also when all went well. Dozens
/// of these lines would hide a real warning.
const NOISY: &str = "idevice::services::installation_proxy";

/// How much our crates tell.
const LEVEL: LevelFilter = if cfg!(debug_assertions) {
    LevelFilter::Debug
} else {
    LevelFilter::Info
};

/// The largest size of a file, in bytes. There are two at most: the one in use and the one before.
const LARGEST: u128 = 1_000_000;

const FILE: &str = "griddo";

/// Opens the file, in the folder of the system for logs.
pub(crate) fn start<R: Runtime>(app: &AppHandle<R>) -> Result<(), Error> {
    let file = TargetKind::LogDir {
        file_name: Some(FILE.into()),
    };
    let mut builder = builder(LEVEL).target(Target::new(file));
    if cfg!(debug_assertions) {
        builder = builder.target(Target::new(TargetKind::Stdout));
    }
    // The plugin itself stays out, since the page has nothing to write.
    let (_, level, logger) = builder.split(app)?;
    // It only fails when there is a logger already, which only a test has.
    drop(attach_logger(level, logger));
    Ok(())
}

/// What goes to the file and what does not. The level is only about our crates.
pub fn builder(level: LevelFilter) -> Builder {
    let builder = Builder::new()
        .clear_targets()
        .max_file_size(LARGEST)
        .rotation_strategy(RotationStrategy::KeepSome(1))
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .level(LevelFilter::Warn)
        .level_for(NOISY, LevelFilter::Error);
    OURS.into_iter()
        .fold(builder, |builder, ours| builder.level_for(ours, level))
}

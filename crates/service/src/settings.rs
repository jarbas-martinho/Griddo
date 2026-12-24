//! What the person chose, kept in a file from one day to the next.

use std::{fs, io, net::SocketAddr, path::PathBuf, time::Duration};

use griddo_ai::AiSettings;
use griddo_core::{
    cleanup::CleanupPolicy, organize::OrganizeOptions, protect::OwnProtections, topics::Language,
    write::Patience,
};
use griddo_device::UsbConfig;
use serde::{Deserialize, Serialize};

use crate::failure::ServiceError;

/// Colors of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Theme {
    /// The same as the system.
    #[default]
    System,
    Light,
    Dark,
}

/// Every choice of the person. The keys of the AI companies are not here: they stay in the vault.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Settings {
    /// `None` until the interface finds out the one of the system or the person chooses.
    pub language: Option<Language>,
    pub theme: Theme,
    /// Whether to change the screens without movement, even when the system does not ask for it.
    pub reduce_motion: bool,
    pub organize: OrganizeOptions,
    pub cleanup: CleanupPolicy,
    pub protections: OwnProtections,
    pub patience: Patience,
    pub cable: CableSettings,
    pub pictures: PictureSettings,
    pub ai: AiSettings,
}

impl Settings {
    /// Brings back the values that would make the app wait forever or not work at all.
    fn within_limits(mut self) -> Self {
        fn limit<T: Ord>(value: &mut T, least: T, most: T) {
            if *value < least {
                *value = least;
            } else if *value > most {
                *value = most;
            }
        }
        limit(&mut self.organize.smallest_folder, 1, 99);
        limit(&mut self.cleanup.unused_days, 1, 3_650);
        // Two equal reads in a row are what tells that the iPhone finished.
        limit(&mut self.patience.reads, 2, 240);
        limit(&mut self.patience.wait_ms, 50, 10_000);
        for seconds in self.cable.all_seconds() {
            limit(seconds, 1, 600);
        }
        limit(&mut self.pictures.longest_side, 640, 4_096);
        limit(&mut self.pictures.most, 1, 20);
        limit(&mut self.ai.max_output_tokens, 1_000, 128_000);
        limit(&mut self.ai.timeout_seconds, 10, 3_600);
        self
    }
}

/// How to reach the iPhone and how long to wait for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CableSettings {
    /// Where the USB service listens, such as `127.0.0.1:27015`. Empty means the usual place.
    pub address: String,
    pub detection_seconds: u32,
    pub request_seconds: u32,
    pub pairing_seconds: u32,
    pub apps_seconds: u32,
    pub removal_seconds: u32,
    pub write_reply_seconds: u32,
}

impl Default for CableSettings {
    fn default() -> Self {
        let usual = UsbConfig::default();
        let seconds = |time: Duration| u32::try_from(time.as_secs()).unwrap_or(u32::MAX);
        Self {
            address: String::new(),
            detection_seconds: seconds(usual.detection_timeout),
            request_seconds: seconds(usual.request_timeout),
            pairing_seconds: seconds(usual.pairing_timeout),
            apps_seconds: seconds(usual.apps_timeout),
            removal_seconds: seconds(usual.removal_timeout),
            write_reply_seconds: seconds(usual.write_reply_timeout),
        }
    }
}

impl CableSettings {
    fn all_seconds(&mut self) -> [&mut u32; 6] {
        [
            &mut self.detection_seconds,
            &mut self.request_seconds,
            &mut self.pairing_seconds,
            &mut self.apps_seconds,
            &mut self.removal_seconds,
            &mut self.write_reply_seconds,
        ]
    }

    fn socket(&self) -> Result<Option<SocketAddr>, ServiceError> {
        match self.address.trim() {
            "" => Ok(None),
            address => {
                let address = address.parse();
                Ok(Some(address.map_err(|_| ServiceError::BadCableAddress)?))
            }
        }
    }
}

impl From<&CableSettings> for UsbConfig {
    fn from(settings: &CableSettings) -> Self {
        let time = |seconds: u32| Duration::from_secs(seconds.into());
        Self {
            address: settings.socket().ok().flatten(),
            detection_timeout: time(settings.detection_seconds),
            request_timeout: time(settings.request_seconds),
            pairing_timeout: time(settings.pairing_seconds),
            apps_timeout: time(settings.apps_seconds),
            removal_timeout: time(settings.removal_seconds),
            write_reply_timeout: time(settings.write_reply_seconds),
            ..Self::default()
        }
    }
}

/// How the pictures of the storage screen are prepared before they go to the AI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PictureSettings {
    /// Larger pictures are reduced to this many pixels, which costs less and loses no text.
    pub longest_side: u32,
    /// How many can be sent at a time.
    pub most: u32,
}

impl Default for PictureSettings {
    fn default() -> Self {
        Self {
            longest_side: 1_800,
            most: 10,
        }
    }
}

/// The file with the settings.
#[derive(Debug)]
pub(crate) struct SettingsFile {
    folder: PathBuf,
}

impl SettingsFile {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Reads the file. Without one that makes sense, the settings are the usual ones, and the
    /// damaged file is kept aside.
    pub(crate) fn read(&self) -> Settings {
        let path = self.folder.join("settings.json");
        let settings = match fs::read(&path) {
            Ok(content) => serde_json::from_slice(&content).unwrap_or_else(|error| {
                // The message of the error may quote the file, which has apps of the person.
                let (line, column) = (error.line(), error.column());
                tracing::warn!(line, column, "the settings file is damaged");
                let kept = fs::rename(&path, self.folder.join("settings.damaged.json"));
                if let Err(error) = kept {
                    tracing::warn!(%error, "the damaged settings file could not be kept");
                }
                Settings::default()
            }),
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    tracing::warn!(%error, "the settings file could not be read");
                }
                Settings::default()
            }
        };
        settings.within_limits()
    }

    /// Replaces the file in one step, so that a power cut leaves either the old or the new one.
    pub(crate) fn save(&self, settings: Settings) -> Result<Settings, ServiceError> {
        settings.cable.socket()?;
        let settings = settings.within_limits();
        let replace = || -> io::Result<()> {
            fs::create_dir_all(&self.folder)?;
            let new = self.folder.join("settings.new.json");
            fs::write(&new, serde_json::to_vec_pretty(&settings)?)?;
            fs::rename(&new, self.folder.join("settings.json"))
        };
        replace().map_err(ServiceError::SettingsNotSaved)?;
        Ok(settings)
    }
}

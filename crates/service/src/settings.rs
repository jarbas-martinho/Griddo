//! What the person chose, kept in a file from one day to the next.

use std::{
    fs,
    io::{self, Write},
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    thread,
    time::Duration,
};

use griddo_ai::AiSettings;
use griddo_contacts::write;
use griddo_core::{
    backup::create_private_folder, cleanup::CleanupPolicy, organize::OrganizeOptions,
    protect::OwnProtections, topics::Language, write::Patience,
};
use griddo_device::UsbConfig;
use serde::{Deserialize, Serialize};

use crate::failure::ServiceError;

/// How many times to try to read the file with the settings before going on without it.
const READS: u32 = 5;
const TIME_BETWEEN_READS: Duration = Duration::from_millis(200);

const LONGEST_AREA_CODE: usize = 5;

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
    pub photos: PhotoSettings,
    pub health: HealthSettings,
    pub ai: AiSettings,
    pub contacts: ContactSettings,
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
        limit(&mut self.pictures.look_seconds, 1, 60);
        limit(&mut self.photos.piece_kb, 64, 4_096);
        limit(&mut self.photos.large_video_mb, 1, 100_000);
        limit(&mut self.photos.preview_mb, 1, 64);
        limit(&mut self.photos.page, 12, 500);
        limit(&mut self.health.keep_days, 1, 3_650);
        limit(&mut self.health.batch, 1, 100);
        limit(&mut self.ai.max_output_tokens, 1_000, 128_000);
        limit(&mut self.ai.timeout_seconds, 10, 3_600);
        limit(&mut self.contacts.timeout_seconds, 5, 600);
        limit(&mut self.contacts.batch, 1, 200);
        limit(&mut self.contacts.reads, 1, 60);
        limit(&mut self.contacts.wait_ms, 50, 30_000);
        if !griddo_contacts::phone::is_region(&self.contacts.region) {
            self.contacts.region = ContactSettings::default().region;
        }
        let area_code = self.contacts.area_code.chars();
        let area_code = area_code
            .filter(char::is_ascii_digit)
            .take(LONGEST_AREA_CODE);
        self.contacts.area_code = area_code.collect();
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

/// How the pictures of the storage screen get here, and how they are prepared before they go to the
/// AI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PictureSettings {
    /// Larger pictures are reduced to this many pixels, which costs less and loses no text.
    pub longest_side: u32,
    /// How many can be sent at a time.
    pub most: u32,
    /// Whether to take the new screenshots from the iPhone while the person is on their step.
    pub from_iphone: bool,
    /// How long to wait between two looks at the iPhone.
    pub look_seconds: u32,
}

impl Default for PictureSettings {
    fn default() -> Self {
        Self {
            longest_side: 1_800,
            most: 10,
            from_iphone: true,
            look_seconds: 2,
        }
    }
}

/// How to look at the photos and how to copy them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PhotoSettings {
    /// How much of a file to have in memory at a time.
    pub piece_kb: u32,
    /// From how much on a video is a large one.
    pub large_video_mb: u32,
    /// The largest photo to open only to show it, when it has no small picture inside.
    pub preview_mb: u32,
    /// How many photos to show at a time.
    pub page: u32,
}

impl Default for PhotoSettings {
    fn default() -> Self {
        Self {
            piece_kb: 1_024,
            large_video_mb: 100,
            preview_mb: 8,
            page: 60,
        }
    }
}

/// How to measure the iPhone and what to remember of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HealthSettings {
    /// Whether the measurements stay on the computer after the app closes.
    pub keep_history: bool,
    pub keep_days: u32,
    /// How many apps to measure at a time.
    pub batch: u32,
}

impl Default for HealthSettings {
    fn default() -> Self {
        Self {
            keep_history: false,
            keep_days: 365,
            batch: 10,
        }
    }
}

/// How to read the contacts and how long to wait for the account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContactSettings {
    /// Two letters of the country of the phones that do not say theirs, such as `BR`.
    pub region: String,
    /// For the phones that have none. Empty while the person does not say it.
    pub area_code: String,
    /// Another server of contacts. Empty means the one of Apple.
    pub address: String,
    pub timeout_seconds: u32,
    /// How many contacts to read at a time.
    pub batch: u32,
    /// How many times to look for what was written.
    pub reads: u32,
    /// Time between two looks, in milliseconds.
    pub wait_ms: u32,
}

impl Default for ContactSettings {
    fn default() -> Self {
        let patience = write::Patience::default();
        Self {
            region: griddo_contacts::PhoneRules::default().region,
            area_code: String::new(),
            address: String::new(),
            timeout_seconds: 30,
            batch: 50,
            reads: patience.reads,
            wait_ms: u32::try_from(patience.wait_ms).unwrap_or(u32::MAX),
        }
    }
}

impl ContactSettings {
    pub(crate) fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_seconds.into())
    }

    pub(crate) fn patience(&self) -> write::Patience {
        write::Patience {
            reads: self.reads,
            wait_ms: self.wait_ms.into(),
        }
    }
}

/// The file with the settings.
#[derive(Debug)]
pub(crate) struct SettingsFile {
    folder: PathBuf,
    /// Whether what the file has was never used and is still in it. Saving holds this, so that two
    /// saves at a time do not take the new file for the old one.
    unread: Mutex<bool>,
    was_lost: bool,
}

impl SettingsFile {
    /// Reads the file. Without one that makes sense, the settings are the usual ones, and the
    /// file is kept aside: a damaged one at once, and one that could not be read before the first
    /// save.
    pub(crate) fn open(folder: PathBuf) -> (Self, Settings) {
        let path = folder.join("settings.json");
        let (settings, was_lost, unread) = match patiently(|| fs::read(&path)) {
            Ok(content) => match serde_json::from_slice(&content) {
                Ok(settings) => (settings, false, false),
                Err(error) => {
                    // The message of the error may quote the file, which has apps of the person.
                    let (line, column) = (error.line(), error.column());
                    tracing::warn!(line, column, "the settings file is damaged");
                    let kept = fs::rename(&path, aside(&folder, "damaged"));
                    if let Err(error) = &kept {
                        tracing::warn!(%error, "the damaged settings file could not be kept");
                    }
                    (Settings::default(), true, kept.is_err())
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                (Settings::default(), false, false)
            }
            Err(error) => {
                tracing::warn!(%error, "the settings file could not be read");
                (Settings::default(), true, true)
            }
        };
        let file = Self {
            folder,
            unread: Mutex::new(unread),
            was_lost,
        };
        (file, settings.within_limits())
    }

    /// Whether there was a file that could not be used.
    pub(crate) fn was_lost(&self) -> bool {
        self.was_lost
    }

    /// Replaces the file in one step, so that a power cut leaves either the old or the new one.
    pub(crate) fn save(&self, settings: Settings) -> Result<Settings, ServiceError> {
        settings.cable.socket()?;
        let server = settings.contacts.server();
        server.map_err(|_| ServiceError::BadContactsAddress)?;
        let settings = settings.within_limits();
        self.replace(&settings)
            .map_err(ServiceError::SettingsNotSaved)?;
        Ok(settings)
    }

    fn replace(&self, settings: &Settings) -> io::Result<()> {
        let mut unread = self.unread.lock().unwrap_or_else(PoisonError::into_inner);
        create_private_folder(&self.folder)?;
        let path = self.folder.join("settings.json");
        let new = self.folder.join("settings.new.json");
        let mut file = fs::OpenOptions::new();
        file.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
        let mut file = file.open(&new)?;
        file.write_all(&serde_json::to_vec_pretty(settings)?)?;
        // Without this, some systems could keep the new name and not what is in the file.
        file.sync_all()?;
        drop(file);

        if *unread {
            match fs::rename(&path, aside(&self.folder, "unread")) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => *unread = false,
            }
        }
        fs::rename(&new, path)
    }
}

/// Where to keep a settings file that was not used. The ones that are there already stay.
fn aside(folder: &Path, why: &str) -> PathBuf {
    let mut path = folder.join(format!("settings.{why}.json"));
    let mut number = 1;
    while path.is_file() {
        number += 1;
        path = folder.join(format!("settings.{why}-{number}.json"));
    }
    path
}

/// Tries again for a moment when a file is there and cannot be read, since another program, such as
/// an antivirus, may be holding it.
fn patiently(read: impl Fn() -> io::Result<Vec<u8>>) -> io::Result<Vec<u8>> {
    for _ in 1..READS {
        match read() {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                thread::sleep(TIME_BETWEEN_READS);
            }
            result => return result,
        }
    }
    read()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_file_that_is_held_for_a_moment_is_read_again() {
        // How many reads it takes, when this is the error until the last one.
        let reads = |kind: io::ErrorKind, failures: u32| {
            let reads = Cell::new(0);
            let result = patiently(|| {
                reads.set(reads.get() + 1);
                let is_ready = reads.get() > failures;
                is_ready.then(Vec::new).ok_or(kind.into())
            });
            (reads.get(), result.is_ok())
        };

        assert_eq!(reads(io::ErrorKind::PermissionDenied, 2), (3, true));
        assert_eq!(reads(io::ErrorKind::PermissionDenied, 99), (READS, false));
        assert_eq!(reads(io::ErrorKind::NotFound, 99), (1, false));
    }
}

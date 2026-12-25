//! Copies of the home screen, kept on the computer.
//!
//! A copy holds the position of the icons and nothing else: no app and no data of an app.

use std::{
    ffi::OsStr,
    fmt, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use time::{OffsetDateTime, macros::format_description};

use crate::{
    device::{DeviceId, DeviceInfo},
    error::CoreError,
    item::ItemKind,
    raw::RawIconState,
    snapshot::Snapshot,
};

const SCREENS: &str = "plist";
const DETAILS: &str = "json";

/// Many times the size of the fullest home screen.
const LARGEST_IMPORT: usize = 4 * 1024 * 1024;

/// Name of a copy among those of the same iPhone.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "string"))]
pub struct BackupId(String);

impl BackupId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BackupId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<BackupId> for String {
    fn from(id: BackupId) -> Self {
        id.0
    }
}

/// The id becomes a file name, so it cannot hold anything that leads to another folder.
impl TryFrom<String> for BackupId {
    type Error = BackupError;

    fn try_from(id: String) -> Result<Self, BackupError> {
        let is_safe = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        if !id.is_empty() && id.bytes().all(is_safe) {
            Ok(Self(id))
        } else {
            Err(BackupError::NotFound)
        }
    }
}

/// Why a copy was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum BackupReason {
    /// The iPhone was opened, before any change.
    Opened,
    /// The person asked for it.
    Asked,
    BeforeWrite,
    /// The iPhone answered a write with screens that no copy had.
    AfterWrite,
    BeforeRemoval,
    AfterRemoval,
    /// It came from a file, such as the `backup-telas.plist` of the original script.
    Imported,
}

/// What there is on the screens of a copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Contents {
    pub screens: usize,
    pub folders: usize,
    pub apps: usize,
    pub web_clips: usize,
    pub widgets: usize,
}

impl Contents {
    pub fn of(snapshot: &Snapshot) -> Self {
        let count = |matches: fn(ItemKind) -> bool| {
            let items = snapshot.items();
            items.filter(|item| matches(item.kind())).count()
        };
        Self {
            screens: snapshot.layout().normalized().pages.len(),
            folders: snapshot.layout().folders().count(),
            apps: count(|kind| kind == ItemKind::App),
            web_clips: count(|kind| kind == ItemKind::WebClip),
            widgets: count(ItemKind::is_widget),
        }
    }
}

/// What the interface shows about a copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Backup {
    pub id: BackupId,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub created_at: OffsetDateTime,
    pub reason: BackupReason,
    pub device_name: String,
    pub product_type: String,
    pub ios_version: String,
    pub contents: Contents,
    /// Fingerprint of the file with the screens, to notice when it was changed or damaged.
    pub sha256: String,
}

/// The copies of one iPhone, the newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupList {
    pub backups: Vec<Backup>,
    /// Files that are not what they should be.
    pub unreadable: Vec<String>,
}

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("could not use {path}: {error}")]
    File { path: PathBuf, error: io::Error },
    #[error("there is no such copy")]
    NotFound,
    /// The file is not the one that was saved.
    #[error("the copy {0} was changed or damaged")]
    Damaged(BackupId),
    #[error(transparent)]
    Format(#[from] CoreError),
}

impl BackupError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::File { .. } => "backup.file",
            Self::NotFound => "backup.notFound",
            Self::Damaged(_) => "backup.damaged",
            Self::Format(error) => error.code(),
        }
    }
}

/// The folder where the copies of every iPhone are.
///
/// Nothing here replaces or deletes a copy.
#[derive(Clone, Debug)]
pub struct BackupStore {
    root: PathBuf,
}

impl BackupStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Folder with the copies of every iPhone, created when there is none yet.
    pub fn ready_root(&self) -> Result<&Path, BackupError> {
        create_private_folder(&self.root).map_err(in_file(&self.root))?;
        Ok(&self.root)
    }

    /// Folder with the copies of one iPhone.
    ///
    /// Its name is a fingerprint, so that the identifier of the iPhone is not on the disk.
    pub fn folder_of(&self, device: &DeviceId) -> PathBuf {
        let fingerprint = sha256(format!("griddo:{}", device.as_str()).as_bytes());
        self.root.join(&fingerprint[..16])
    }

    /// The file with the screens of a copy, in the same format of the original script.
    pub fn file_of(&self, device: &DeviceId, id: &BackupId) -> PathBuf {
        self.path(device, id, SCREENS)
    }

    /// Saves a copy and reads it back to be sure.
    pub fn save(
        &self,
        device: &DeviceInfo,
        screens: &RawIconState,
        reason: BackupReason,
        now: OffsetDateTime,
    ) -> Result<Backup, BackupError> {
        let folder = self.folder_of(&device.id);
        create_private_folder(&folder).map_err(in_file(&folder))?;
        let bytes = screens.to_plist_bytes()?;
        let id = self.save_screens(device, &bytes, now)?;
        let backup = Backup {
            id,
            created_at: now,
            reason,
            device_name: device.name.clone(),
            product_type: device.product_type.clone(),
            ios_version: device.ios_version.clone(),
            contents: Contents::of(&Snapshot::from_raw(screens)),
            sha256: sha256(&bytes),
        };
        let details = serde_json::to_vec_pretty(&backup).map_err(io::Error::from);
        let path = self.path(&device.id, &backup.id, DETAILS);
        details
            .and_then(|details| write_new(&path, &details))
            .map_err(in_file(&path))?;
        if self.read(&device.id, &backup.id)? == *screens {
            Ok(backup)
        } else {
            Err(BackupError::Damaged(backup.id))
        }
    }

    /// Saves a copy unless the newest one already has the same screens.
    pub fn save_if_new(
        &self,
        device: &DeviceInfo,
        screens: &RawIconState,
        reason: BackupReason,
        now: OffsetDateTime,
    ) -> Result<Backup, BackupError> {
        let newest = self.list(&device.id)?.backups.into_iter().next();
        match newest {
            Some(newest) if self.read(&device.id, &newest.id).ok().as_ref() == Some(screens) => {
                Ok(newest)
            }
            _ => self.save(device, screens, reason, now),
        }
    }

    /// Saves as a copy the content of a file chosen by the person, which has to be in XML.
    pub fn import(
        &self,
        device: &DeviceInfo,
        bytes: &[u8],
        now: OffsetDateTime,
    ) -> Result<Backup, BackupError> {
        // A binary list can point many times to the same part, so a tiny file could fill the memory.
        // Copies are in XML, where what is read is never much larger than the file.
        let problem = if bytes.starts_with(b"bplist") {
            Some("binary property lists are not accepted as copies")
        } else if bytes.len() > LARGEST_IMPORT {
            Some("the file is too large to be a copy")
        } else {
            None
        };
        if let Some(problem) = problem {
            return Err(CoreError::InvalidPlist(problem.into()).into());
        }
        let screens = RawIconState::from_plist_bytes(bytes)?;
        if Snapshot::from_raw(&screens).items().next().is_none() {
            return Err(CoreError::InvalidPlist("there is nothing on the screens".into()).into());
        }
        self.save(device, &screens, BackupReason::Imported, now)
    }

    pub fn list(&self, device: &DeviceId) -> Result<BackupList, BackupError> {
        let folder = self.folder_of(device);
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(BackupList::default());
            }
            Err(error) => return Err(in_file(&folder)(error)),
        };
        let mut list = BackupList::default();
        for entry in entries {
            let path = entry.map_err(in_file(&folder))?.path();
            if path.extension() != Some(OsStr::new(DETAILS)) {
                continue;
            }
            match self.details(device, &path) {
                Some(backup) => list.backups.push(backup),
                None => list.unreadable.push(path.display().to_string()),
            }
        }
        list.backups
            .sort_by(|one, other| (other.created_at, &other.id).cmp(&(one.created_at, &one.id)));
        list.unreadable.sort();
        Ok(list)
    }

    /// Reads the screens of a copy, refusing a file that is not the one that was saved.
    pub fn read(&self, device: &DeviceId, id: &BackupId) -> Result<RawIconState, BackupError> {
        let details = self.path(device, id, DETAILS);
        if !details.exists() {
            return Err(BackupError::NotFound);
        }
        let backup = self
            .details(device, &details)
            .ok_or_else(|| BackupError::Damaged(id.clone()))?;
        let path = self.file_of(device, id);
        let bytes = fs::read(&path).map_err(in_file(&path))?;
        if sha256(&bytes) != backup.sha256 {
            return Err(BackupError::Damaged(id.clone()));
        }
        Ok(RawIconState::from_plist_bytes(&bytes)?)
    }

    fn details(&self, device: &DeviceId, path: &Path) -> Option<Backup> {
        let backup: Backup = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        (self.path(device, &backup.id, DETAILS) == path).then_some(backup)
    }

    /// Writes the screens to a file named after the moment, adding a number when it is taken.
    fn save_screens(
        &self,
        device: &DeviceInfo,
        bytes: &[u8],
        now: OffsetDateTime,
    ) -> Result<BackupId, BackupError> {
        let moment = now
            .to_offset(time::UtcOffset::UTC)
            .format(format_description!(
                "[year]-[month]-[day]T[hour]-[minute]-[second]Z"
            ))
            .map_err(|error| in_file(&self.root)(io::Error::other(error)))?;
        let mut number = 1;
        loop {
            let id = BackupId(match number {
                1 => moment.clone(),
                number => format!("{moment}-{number}"),
            });
            let path = self.file_of(&device.id, &id);
            match write_new(&path, bytes) {
                Ok(()) => return Ok(id),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(in_file(&path)(error)),
            }
        }
    }

    fn path(&self, device: &DeviceId, id: &BackupId, extension: &str) -> PathBuf {
        let folder = self.folder_of(device);
        folder.join(format!("{id}.{extension}"))
    }
}

fn in_file(path: &Path) -> impl Fn(io::Error) -> BackupError + use<> {
    let path = path.to_owned();
    move |error| BackupError::File {
        path: path.clone(),
        error,
    }
}

/// Creates a folder that only the owner can open, where the system has such a thing.
pub fn create_private_folder(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// Writes a file that does not exist yet, and waits until it is on the disk.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn sha256(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

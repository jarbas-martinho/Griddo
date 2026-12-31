//! How an iPhone is, and what changed since the last time that somebody looked.
//!
//! It is about the device. Nothing here comes from the Health app of iOS.

use std::{collections::BTreeMap, fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::{Duration, OffsetDateTime};

use crate::{
    device::{Condition, DeviceId, InstalledApp},
    disk::{fingerprint_of, replace_private_file},
};

const VERSION: u32 = 1;

/// How much an app takes. What the iPhone did not tell stays `None`, which is not zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSize {
    pub app: Option<u64>,
    pub data: Option<u64>,
    #[serde(default)]
    pub offloaded: bool,
}

/// A whole look at an iPhone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub total: Option<u64>,
    pub free: Option<u64>,
    /// By bundle id.
    pub apps: BTreeMap<String, AppSize>,
}

impl Measurement {
    pub fn new(
        at: OffsetDateTime,
        condition: Condition,
        apps: &[InstalledApp],
        data: &BTreeMap<String, u64>,
    ) -> Self {
        let size = |app: &InstalledApp| AppSize {
            app: app.app_bytes,
            data: data.get(&app.bundle_id).copied(),
            offloaded: app.offloaded,
        };
        Self {
            at,
            total: condition.total_bytes,
            free: condition.free_bytes,
            apps: apps
                .iter()
                .map(|app| (app.bundle_id.clone(), size(app)))
                .collect(),
        }
    }

    fn space(&self) -> SpaceAt {
        SpaceAt {
            at: self.at,
            total: self.total,
            free: self.free,
        }
    }
}

/// The space of an iPhone at some moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SpaceAt {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub at: OffsetDateTime,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub total: Option<u64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub free: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum AppPresence {
    /// It was there and still is.
    Stayed,
    New,
    Removed,
    /// iOS took the app away and kept its data.
    Offloaded,
}

/// What changed in an app between two measurements, in bytes. `None` means that one of them does not
/// tell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AppChange {
    pub bundle_id: String,
    pub presence: AppPresence,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub data: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub app: Option<i64>,
}

impl AppChange {
    fn grew(&self) -> i64 {
        self.data.unwrap_or(0).saturating_add(self.app.unwrap_or(0))
    }
}

/// What changed since an older measurement of the same iPhone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Growth {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub since: OffsetDateTime,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub free: Option<i64>,
    /// What grew the most comes first.
    pub apps: Vec<AppChange>,
}

fn change(before: Option<u64>, now: Option<u64>) -> Option<i64> {
    let (before, now) = (i64::try_from(before?).ok()?, i64::try_from(now?).ok()?);
    Some(now - before)
}

/// Compares two measurements, which may be of an iPhone that was only partly measured.
pub fn growth(before: &Measurement, now: &Measurement) -> Growth {
    let mut apps: Vec<AppChange> = now
        .apps
        .iter()
        .map(|(bundle_id, size)| {
            let old = before.apps.get(bundle_id);
            AppChange {
                bundle_id: bundle_id.clone(),
                presence: match old {
                    None => AppPresence::New,
                    Some(old) if size.offloaded && !old.offloaded => AppPresence::Offloaded,
                    Some(_) => AppPresence::Stayed,
                },
                data: old.and_then(|old| change(old.data, size.data)),
                app: old.and_then(|old| change(old.app, size.app)),
            }
        })
        .collect();
    let gone = before.apps.keys().filter(|id| !now.apps.contains_key(*id));
    apps.extend(gone.map(|bundle_id| AppChange {
        bundle_id: bundle_id.clone(),
        presence: AppPresence::Removed,
        data: None,
        app: None,
    }));
    apps.sort_by_key(|app| std::cmp::Reverse(app.grew()));
    Growth {
        since: before.at,
        free: change(before.free, now.free),
        apps,
    }
}

/// What is known of an iPhone from other days: its space at each time, and the apps of the last one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    version: u32,
    space: Vec<SpaceAt>,
    last: Option<Measurement>,
}

impl History {
    /// Takes in a whole measurement. One that was only partly done does not belong here, or the next
    /// comparison would be with what nobody measured.
    pub fn add(&mut self, measurement: Measurement) {
        self.version = VERSION;
        self.space.push(measurement.space());
        self.space.sort_by_key(|space| space.at);
        let is_newer = |last: &Measurement| last.at <= measurement.at;
        if self.last.as_ref().is_none_or(is_newer) {
            self.last = Some(measurement);
        }
    }

    /// Forgets what is older than so many days.
    pub fn keep(&mut self, days: u32, now: OffsetDateTime) {
        let oldest = now - Duration::days(days.into());
        self.space.retain(|space| space.at >= oldest);
        self.last = self.last.take().filter(|last| last.at >= oldest);
    }

    /// Joins what another one knows.
    pub fn join(&mut self, other: Self) {
        for space in other.space {
            if !self.space.contains(&space) {
                self.space.push(space);
            }
        }
        self.space.sort_by_key(|space| space.at);
        self.version = VERSION;
        let when = |last: &Option<Measurement>| last.as_ref().map(|last| last.at);
        if when(&other.last) > when(&self.last) {
            self.last = other.last;
        }
    }

    pub fn space(&self) -> &[SpaceAt] {
        &self.space
    }

    pub fn last(&self) -> Option<&Measurement> {
        self.last.as_ref()
    }

    pub fn is_empty(&self) -> bool {
        self.space.is_empty()
    }
}

#[derive(Debug, Error)]
pub enum HistoryError {
    #[error("the history could not be changed on the disk: {0}")]
    NotSaved(io::Error),
    #[error("there is no such history")]
    Unknown,
}

impl HistoryError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotSaved(_) => "health.notSaved",
            Self::Unknown => "health.unknown",
        }
    }
}

/// The history of an iPhone that is on the disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct KeptHistory {
    /// Names the file. It does not tell which iPhone it is.
    pub key: String,
    pub count: usize,
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(feature = "ts", ts(type = "string | null"))]
    pub last: Option<OffsetDateTime>,
}

/// A file for each iPhone, that only the owner of the computer reads. It has dates, sizes and the
/// codes of the apps, and nothing that names the iPhone or its owner.
#[derive(Debug)]
pub struct HistoryStore {
    root: PathBuf,
}

impl HistoryStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn key_of(device: &DeviceId) -> String {
        fingerprint_of(device)
    }

    fn file_of(&self, key: &str) -> PathBuf {
        self.root.join(format!("{key}.json"))
    }

    fn read_key(&self, key: &str) -> Option<History> {
        let content = fs::read(self.file_of(key)).ok()?;
        let history: History = serde_json::from_slice(&content).ok()?;
        (history.version == VERSION).then_some(history)
    }

    /// A file that makes no sense counts as none.
    pub fn read(&self, device: &DeviceId) -> History {
        self.read_key(&fingerprint_of(device)).unwrap_or_default()
    }

    /// Adds this to what is on the disk, and forgets there what is too old.
    pub fn save(
        &self,
        device: &DeviceId,
        history: &History,
        days: u32,
        now: OffsetDateTime,
    ) -> Result<(), HistoryError> {
        let mut all = self.read(device);
        all.join(history.clone());
        all.keep(days, now);
        let content = serde_json::to_vec(&all).map_err(io::Error::from);
        let path = self.file_of(&fingerprint_of(device));
        content
            .and_then(|content| replace_private_file(&path, &content))
            .map_err(HistoryError::NotSaved)
    }

    /// Every history on the disk, the newest first.
    pub fn list(&self) -> Vec<KeptHistory> {
        let files = fs::read_dir(&self.root).into_iter().flatten().flatten();
        let mut kept: Vec<_> = files
            .filter_map(|file| {
                let name = file.file_name().into_string().ok()?;
                let key = name.strip_suffix(".json")?;
                let history = self.read_key(key).unwrap_or_default();
                Some(KeptHistory {
                    count: history.space.len(),
                    last: history.space.last().map(|space| space.at),
                    key: key.to_owned(),
                })
            })
            .collect();
        kept.sort_by_key(|kept| std::cmp::Reverse(kept.last));
        kept
    }

    /// Erases one history. Only a key that the list has is good, so no other file can go.
    pub fn forget(&self, key: &str) -> Result<(), HistoryError> {
        if self.list().iter().all(|kept| kept.key != key) {
            return Err(HistoryError::Unknown);
        }
        fs::remove_file(self.file_of(key)).map_err(HistoryError::NotSaved)
    }
}

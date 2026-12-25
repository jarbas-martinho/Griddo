//! Removing apps, one at a time and only the ones that the person approved.
//!
//! Removing an app erases its data, and there is no way back.

use std::{collections::BTreeSet, ops::ControlFlow};

use plist::Value;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;

use crate::{
    approval::ApprovedRemoval,
    backup::{Backup, BackupError, BackupReason, BackupStore},
    device::{AppSource, DeviceError, DeviceSession, InstalledApp},
    item::content_hash,
    protect::{Protection, Protections},
    write::may_have_arrived,
};

/// A list of apps that is ready to be shown to the person, who decides whether they go.
#[derive(Clone, Debug)]
pub struct RemovalPlan {
    apps: Vec<InstalledApp>,
    fingerprint: String,
}

impl RemovalPlan {
    /// Checks each chosen app against the list of installed ones.
    ///
    /// A protected app is refused unless it is also in `warned`: the apps that the person still
    /// wants to remove after reading why they are protected.
    pub fn new(
        chosen: &[String],
        warned: &[String],
        installed: &[InstalledApp],
        protections: &Protections,
    ) -> Result<Self, RemovalError> {
        let mut seen = BTreeSet::new();
        let mut apps = Vec::new();
        for bundle_id in chosen.iter().filter(|bundle_id| seen.insert(*bundle_id)) {
            let app = installed
                .iter()
                .find(|app| app.bundle_id == *bundle_id)
                .ok_or_else(|| RemovalError::NotInstalled(bundle_id.clone()))?;
            if app.source != AppSource::User {
                return Err(RemovalError::PartOfIos(bundle_id.clone()));
            }
            if let Some(protection) = protections.of(app)
                && !warned.contains(bundle_id)
            {
                return Err(RemovalError::Protected {
                    bundle_id: bundle_id.clone(),
                    protection,
                });
            }
            apps.push(app.clone());
        }
        if apps.is_empty() {
            return Err(RemovalError::NothingChosen);
        }
        let ids = apps.iter().map(|app| Value::String(app.bundle_id.clone()));
        let fingerprint = content_hash(&Value::Array(ids.collect()));
        Ok(Self { apps, fingerprint })
    }

    pub fn apps(&self) -> &[InstalledApp] {
        &self.apps
    }

    /// Says exactly which list this is. The approval has to repeat it.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Takes the yes of the person, who has to have seen this list and not another.
    pub fn approve(&self, fingerprint: &str) -> Result<ApprovedPlan, RemovalError> {
        if fingerprint == self.fingerprint {
            Ok(ApprovedPlan(self.apps.clone()))
        } else {
            Err(RemovalError::NotApproved)
        }
    }
}

/// A list of apps that the person said yes to.
#[derive(Clone, Debug)]
pub struct ApprovedPlan(Vec<InstalledApp>);

/// What is being done, for the person who waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum RemovalStep {
    Copying,
    Removing {
        /// Counted from one.
        number: usize,
        total: usize,
        name: String,
    },
    Checking,
}

/// What became of an app on the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Fate {
    /// It is not on the iPhone any more.
    Removed,
    /// It is still there. `code` says why, when the iPhone gave a reason.
    StillThere { code: Option<String> },
    /// The work stopped before its turn, and it was not touched.
    NotTried,
    /// The iPhone did not say, or the connection was lost, so it is not known.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RemovedApp {
    pub bundle_id: String,
    pub name: String,
    pub fate: Fate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovalReport {
    pub apps: Vec<RemovedApp>,
    /// Copy of the screens from before the first removal.
    pub backup: Backup,
    /// What made the work stop before the end of the list.
    pub stopped_by: Option<DeviceError>,
}

#[derive(Debug, Error)]
pub enum RemovalError {
    #[error("no app was chosen")]
    NothingChosen,
    #[error("{0} is not on the iPhone")]
    NotInstalled(String),
    #[error("{0} is part of iOS")]
    PartOfIos(String),
    #[error("{bundle_id} is protected: {protection:?}")]
    Protected {
        bundle_id: String,
        protection: Protection,
    },
    #[error("this is not the list that was approved")]
    NotApproved,
    #[error("the copy of the screens failed, so nothing was removed: {0}")]
    Backup(#[from] BackupError),
    #[error("nothing was removed: {0}")]
    Device(#[from] DeviceError),
}

impl RemovalError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NothingChosen => "removal.nothingChosen",
            Self::NotInstalled(_) => "removal.notInstalled",
            Self::PartOfIos(_) => "removal.partOfIos",
            Self::Protected { .. } => "removal.protected",
            Self::NotApproved => "removal.notApproved",
            Self::Backup(error) => error.code(),
            Self::Device(error) => error.code(),
        }
    }
}

/// Removes the approved apps one by one, and lists the apps again to see what really left.
///
/// An app that the iPhone refuses to remove does not stop the others. Any other problem does,
/// and so does `progress` when it breaks at the turn of an app.
pub async fn remove(
    iphone: &dyn DeviceSession,
    copies: &BackupStore,
    ApprovedPlan(apps): ApprovedPlan,
    now: OffsetDateTime,
    progress: &(dyn Fn(RemovalStep) -> ControlFlow<()> + Send + Sync),
) -> Result<RemovalReport, RemovalError> {
    let _ = progress(RemovalStep::Copying);
    let device = iphone.info().await?;
    let screens = iphone.read_icon_state().await?;
    let backup = copies.save_if_new(&device, &screens, BackupReason::BeforeRemoval, now)?;

    let mut results = Vec::with_capacity(apps.len());
    let mut stopped_by = None;
    for (index, app) in apps.iter().enumerate() {
        let turn = progress(RemovalStep::Removing {
            number: index + 1,
            total: apps.len(),
            name: app.name.clone(),
        });
        if turn.is_break() {
            break;
        }
        let removal = ApprovedRemoval::new(&app.bundle_id);
        let result = iphone.remove_app(removal).await;
        let stop = result.as_ref().err().filter(|error| stops_the_work(error));
        stopped_by = stop.cloned();
        results.push(result);
        if stopped_by.is_some() {
            break;
        }
    }

    let _ = progress(RemovalStep::Checking);
    let left = iphone.apps().await.ok();
    let is_left = |app: &InstalledApp| {
        let mut left = left.iter().flatten();
        left.any(|other| other.bundle_id == app.bundle_id)
    };
    let mut results = results.into_iter();
    let apps = apps
        .iter()
        .map(|app| {
            let fate = match (results.next(), &left) {
                (None, _) => Fate::NotTried,
                (Some(_), None) => Fate::Unknown,
                (Some(_), Some(_)) if !is_left(app) => Fate::Removed,
                // It may still be on its way out.
                (Some(Err(error)), Some(_)) if may_have_arrived(&error) => Fate::Unknown,
                (Some(result), Some(_)) => Fate::StillThere {
                    code: result.err().map(|error| error.code().to_owned()),
                },
            };
            RemovedApp {
                bundle_id: app.bundle_id.clone(),
                name: app.name.clone(),
                fate,
            }
        })
        .collect();
    Ok(RemovalReport {
        apps,
        backup,
        stopped_by,
    })
}

/// A refusal is a clear answer about one app. After anything else, it is not known what the
/// iPhone is doing, and removing more would be a risk.
fn stops_the_work(error: &DeviceError) -> bool {
    !matches!(error, DeviceError::Refused(_))
}

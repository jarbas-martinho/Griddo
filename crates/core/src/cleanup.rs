//! Finding apps that may leave.
//!
//! The iPhone does not tell the computer when an app was last used, so that comes from the
//! person: typed in, or read from pictures of the storage screen. Nothing here removes anything.

use std::{cmp::Reverse, collections::BTreeMap};

use serde::{Deserialize, Serialize};
use time::Date;

use crate::{
    device::{AppSource, DataSizes, InstalledApp},
    protect::{Protection, Protections},
    snapshot::Snapshot,
    topics::{Language, Topic},
};

time::serde::format_description!(iso_date, Date, "[year]-[month]-[day]");

/// When an app was last opened, as shown on the iPhone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum LastUse {
    On {
        #[serde(with = "iso_date")]
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        date: Date,
    },
    Never,
}

/// Last use by bundle id. An app that is not here has an unknown last use.
pub type LastUses = BTreeMap<String, LastUse>;

/// What makes an app a candidate to leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CleanupPolicy {
    /// An app not opened for more days than this is a candidate.
    pub unused_days: u16,
    /// Whether an app that iOS already took away to free space is a candidate too.
    pub offloaded: bool,
}

impl Default for CleanupPolicy {
    fn default() -> Self {
        Self {
            unused_days: 21,
            offloaded: true,
        }
    }
}

/// Why Griddo suggests removing an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum CleanupReason {
    NotUsedFor {
        days: i64,
    },
    NeverUsed,
    /// iOS took the app away to free space, and only its data is left.
    Offloaded,
}

/// An app that the person installed, seen as a candidate to leave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CleanupApp {
    pub bundle_id: String,
    pub name: String,
    /// Name of its subject, such as "Finance".
    pub subject: String,
    pub offloaded: bool,
    /// Widgets and stacks on the screens with something of this app, which leaves with it.
    pub widgets: usize,
    pub app_bytes: Option<u64>,
    /// Size of the documents and data, which are lost with the app.
    pub data_bytes: Option<u64>,
    pub last_use: Option<LastUse>,
    /// Why Griddo does not suggest it, whatever the last use.
    pub protection: Option<Protection>,
    /// Why it looks unused, whether it is protected or not.
    pub idle: Option<CleanupReason>,
    /// The same reason, and nothing for a protected app.
    pub suggestion: Option<CleanupReason>,
}

impl CleanupApp {
    pub fn total_bytes(&self) -> u64 {
        let (app, data) = (self.app_bytes, self.data_bytes);
        app.unwrap_or(0).saturating_add(data.unwrap_or(0))
    }
}

/// What is known about the apps of an iPhone.
#[derive(Clone, Copy, Debug)]
pub struct Inventory<'a> {
    pub apps: &'a [InstalledApp],
    pub screens: &'a Snapshot,
    /// Size of the documents and data, for the apps that were measured.
    pub data_sizes: &'a DataSizes,
    pub last_uses: &'a LastUses,
}

impl Inventory<'_> {
    fn widgets_of(&self, app: &InstalledApp) -> usize {
        let items = self.screens.items();
        let widgets = items.filter(|item| item.kind().is_widget());
        widgets
            .filter(|widget| widget.owners().contains(&app.bundle_id))
            .count()
    }
}

/// Goes over the apps that the person installed: suggestions first, then the largest ones.
///
/// Apps that are part of iOS are left out, since they cannot be removed from here.
pub fn review(
    inventory: Inventory<'_>,
    protections: &Protections,
    policy: CleanupPolicy,
    today: Date,
    language: Language,
) -> Vec<CleanupApp> {
    let apps = inventory.apps.iter();
    let mut review: Vec<CleanupApp> = apps
        .filter(|app| app.source == AppSource::User)
        .map(|app| {
            let last_use = inventory.last_uses.get(&app.bundle_id).copied();
            let protection = protections.of(app);
            let idle = idle(app, last_use, policy, today);
            let suggestion = idle.filter(|_| protection.is_none());
            CleanupApp {
                bundle_id: app.bundle_id.clone(),
                name: app.name.clone(),
                subject: Topic::of(app).name(language).to_owned(),
                offloaded: app.offloaded,
                widgets: inventory.widgets_of(app),
                app_bytes: app.app_bytes,
                data_bytes: inventory.data_sizes.get(&app.bundle_id).copied(),
                last_use,
                protection,
                idle,
                suggestion,
            }
        })
        .collect();
    review.sort_by_cached_key(|app| {
        (
            app.suggestion.is_none(),
            Reverse(app.total_bytes()),
            app.name.to_lowercase(),
        )
    });
    review
}

fn idle(
    app: &InstalledApp,
    last_use: Option<LastUse>,
    policy: CleanupPolicy,
    today: Date,
) -> Option<CleanupReason> {
    // The person asked to leave these alone, however long ago they were used.
    if app.offloaded && !policy.offloaded {
        return None;
    }
    match last_use {
        Some(LastUse::On { date }) => {
            let days = (today - date).whole_days();
            (days > i64::from(policy.unused_days)).then_some(CleanupReason::NotUsedFor { days })
        }
        Some(LastUse::Never) => Some(CleanupReason::NeverUsed),
        None => app.offloaded.then_some(CleanupReason::Offloaded),
    }
}

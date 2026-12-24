//! The contract between Griddo and an iPhone.
//!
//! `crates/device` implements it over the USB cable and `crates/simulator` in memory. Both
//! only carry data: every rule about what may be written lives in the core.

use std::{fmt, sync::Arc, time::Duration};

use async_trait::async_trait;
use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    approval::{ApprovedRemoval, ApprovedWrite},
    grid::GridSpec,
    item::text,
    raw::RawIconState,
};

/// Identifier of an iPhone (its UDID). It is personal data: never log or send it anywhere.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceId(String);

impl DeviceId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Shows only the last characters, so that a log never holds the whole identifier.
impl fmt::Debug for DeviceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hidden = self.0.chars().count().saturating_sub(4);
        let end: String = self.0.chars().skip(hidden).collect();
        write!(formatter, "DeviceId(…{end})")
    }
}

/// How the computer reaches the iPhone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Connection {
    Usb,
    Network,
    Simulated,
}

/// Whether the iPhone can be used now, or what the person has to do on it first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Readiness {
    Ready,
    /// The screen has to be unlocked.
    Locked,
    /// The person has to tap "Trust" on the iPhone.
    NeedsTrust,
}

/// An iPhone that the computer can see, ready or not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DetectedDevice {
    pub id: DeviceId,
    pub connection: Connection,
    pub readiness: Readiness,
    /// Name given by the owner. Usually only known after "Trust".
    pub name: Option<String>,
}

/// What Griddo shows about the connected iPhone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub connection: Connection,
    /// Name given by the owner, such as "iPhone de Ana".
    pub name: String,
    /// Apple's internal model, such as `iPhone17,1`.
    pub product_type: String,
    pub ios_version: String,
}

/// Who installed an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum AppSource {
    /// Installed by the person. Only these can be removed.
    User,
    /// Part of iOS.
    System,
}

/// An app on the iPhone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InstalledApp {
    pub bundle_id: String,
    pub name: String,
    pub version: Option<String>,
    pub source: AppSource,
    /// Size of the app itself, in bytes.
    pub app_bytes: Option<u64>,
    /// Size of the documents and data that are erased with the app, in bytes.
    pub data_bytes: Option<u64>,
}

impl InstalledApp {
    /// Reads one entry of the `installation_proxy` reply (`Lookup` or `Browse`).
    ///
    /// Returns `None` when the entry has no bundle id.
    pub fn from_attributes(attributes: &Dictionary) -> Option<Self> {
        let bundle_id = text(attributes, "CFBundleIdentifier")?.to_owned();
        let name = text(attributes, "CFBundleDisplayName")
            .or_else(|| text(attributes, "CFBundleName"))
            .unwrap_or(&bundle_id)
            .to_owned();
        let version = text(attributes, "CFBundleShortVersionString")
            .or_else(|| text(attributes, "CFBundleVersion"))
            .map(str::to_owned);
        let source = match text(attributes, "ApplicationType") {
            Some("User") => AppSource::User,
            _ => AppSource::System,
        };
        let bytes = |key| attributes.get(key).and_then(Value::as_unsigned_integer);
        Some(Self {
            name,
            version,
            source,
            app_bytes: bytes("StaticDiskUsage"),
            data_bytes: bytes("DynamicDiskUsage"),
            bundle_id,
        })
    }

    /// Total space that removing the app gives back, when the iPhone reported any size.
    pub fn total_bytes(&self) -> Option<u64> {
        match (self.app_bytes, self.data_bytes) {
            (None, None) => None,
            (app, data) => Some(app.unwrap_or(0).saturating_add(data.unwrap_or(0))),
        }
    }
}

/// What can go wrong between the computer and the iPhone.
///
/// The messages are for logs. The interface shows its own text, picked by [`DeviceError::code`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DeviceError {
    /// The service that talks to iPhones is missing or stopped: "Apple Devices" or iTunes on
    /// Windows, `usbmuxd` on Linux.
    #[error("the USB service for iPhones is not available: {0}")]
    ServiceUnavailable(String),

    #[error("the iPhone is no longer connected")]
    Disconnected,

    #[error("the iPhone is locked")]
    Locked,

    /// The question is on the screen of the iPhone, waiting for an answer.
    #[error("the iPhone has not trusted this computer yet")]
    NeedsTrust,

    #[error("the person chose not to trust this computer")]
    TrustDenied,

    #[error("the iPhone did not answer within {0:?}")]
    TimedOut(Duration),

    /// The iPhone understood the request and refused it.
    #[error("the iPhone refused the request: {0}")]
    Refused(String),

    /// The reply did not have the expected format.
    #[error("unexpected reply from the iPhone: {0}")]
    UnexpectedReply(String),
}

impl DeviceError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::ServiceUnavailable(_) => "device.serviceUnavailable",
            Self::Disconnected => "device.disconnected",
            Self::Locked => "device.locked",
            Self::NeedsTrust => "device.needsTrust",
            Self::TrustDenied => "device.trustDenied",
            Self::TimedOut(_) => "device.timedOut",
            Self::Refused(_) => "device.refused",
            Self::UnexpectedReply(_) => "device.unexpectedReply",
        }
    }
}

/// Finds iPhones and connects to them.
#[async_trait]
pub trait DeviceGateway: fmt::Debug + Send + Sync {
    /// Lists the iPhones that the computer sees now.
    ///
    /// The interface calls it every few seconds, so it must be quick and must not make the
    /// iPhone ask anything.
    async fn devices(&self) -> Result<Vec<DetectedDevice>, DeviceError>;

    /// Connects to an iPhone, which asks "Trust This Computer?" the first time.
    ///
    /// Returns [`DeviceError::NeedsTrust`] while the question is unanswered. The interface
    /// calls again after the person answers.
    async fn connect(&self, id: &DeviceId) -> Result<Arc<dyn DeviceSession>, DeviceError>;
}

/// An iPhone that trusts this computer.
///
/// Implementations handle calls one at a time and never repeat a write or a removal on their
/// own: when the connection drops in the middle, the core reads again and decides.
#[async_trait]
pub trait DeviceSession: fmt::Debug + Send + Sync {
    async fn info(&self) -> Result<DeviceInfo, DeviceError>;

    /// Limits of the home screen, from `getHomeScreenIconMetrics`.
    async fn grid(&self) -> Result<GridSpec, DeviceError>;

    /// Reads the dock and the screens.
    async fn read_icon_state(&self) -> Result<RawIconState, DeviceError>;

    /// Replaces the dock and the screens.
    ///
    /// Success only means that the iPhone took the request. The core reads again to compare.
    async fn write_icon_state(&self, write: ApprovedWrite) -> Result<(), DeviceError>;

    /// Lists the installed apps with their sizes.
    async fn apps(&self) -> Result<Vec<InstalledApp>, DeviceError>;

    /// Removes one app and all its data. There is no way back.
    async fn remove_app(&self, removal: ApprovedRemoval) -> Result<(), DeviceError>;

    /// Icon of an app or web clip as PNG, by the `displayIdentifier` of the item.
    async fn icon_png(&self, display_identifier: &str) -> Result<Vec<u8>, DeviceError>;

    /// Home screen wallpaper as PNG, when the iPhone offers it.
    async fn wallpaper_png(&self) -> Result<Option<Vec<u8>>, DeviceError> {
        Ok(None)
    }
}

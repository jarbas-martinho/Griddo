//! The contract between Griddo and an iPhone.
//!
//! `crates/device` implements it over the USB cable and `crates/simulator` in memory. Both
//! only carry data: every rule about what may be written lives in the core.

use std::{collections::BTreeMap, fmt, sync::Arc, time::Duration};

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
    /// Name given by the owner. An iPhone that does not answer has none.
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
    /// Whether iOS took the app away to free space. Its icon and its data are still there.
    pub offloaded: bool,
    /// Size of the app itself, in bytes. Its data takes longer to measure and comes from
    /// [`DeviceSession::data_sizes`].
    pub app_bytes: Option<u64>,
    /// App Store genres by number, the main one first, such as 6015 for Finance.
    pub genres: Vec<u32>,
}

/// The only parts of `iTunesMetadata` that Griddo reads.
///
/// The rest of it says who bought the app and when. Listing the fields here means that serde
/// skips over the others without keeping them.
#[derive(Default, Deserialize)]
struct StoreMetadata {
    #[serde(rename = "genreId")]
    genre: Option<u32>,
    #[serde(rename = "secondaryGenreId")]
    secondary_genre: Option<u32>,
}

impl InstalledApp {
    /// What to ask `installation_proxy` for (`ReturnAttributes`), and nothing beyond it.
    pub const ATTRIBUTES: &[&str] = &[
        "ApplicationType",
        "CFBundleDisplayName",
        "CFBundleIdentifier",
        "CFBundleName",
        "CFBundleShortVersionString",
        "CFBundleVersion",
        "IsDemotedApp",
        "StaticDiskUsage",
        "iTunesMetadata",
    ];

    /// The same for [`InstalledApp::data_bytes_from`].
    pub const DATA_ATTRIBUTES: &[&str] = &["CFBundleIdentifier", "DynamicDiskUsage"];

    /// Reads one entry of the `installation_proxy` reply (`Lookup` or `Browse`).
    ///
    /// Offloaded apps only come in the reply when the request has `ShowPlaceholders`.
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
        let offloaded = attributes
            .get("IsDemotedApp")
            .and_then(Value::as_boolean)
            .unwrap_or(false);
        Some(Self {
            bundle_id,
            name,
            version,
            source,
            offloaded,
            app_bytes: bytes(attributes, "StaticDiskUsage"),
            genres: genres(attributes),
        })
    }

    /// Reads the size of the documents and data out of the same kind of entry, in bytes.
    pub fn data_bytes_from(attributes: &Dictionary) -> Option<u64> {
        bytes(attributes, "DynamicDiskUsage")
    }
}

/// `iTunesMetadata` comes as a property list inside another.
fn genres(attributes: &Dictionary) -> Vec<u32> {
    let metadata: StoreMetadata = attributes
        .get("iTunesMetadata")
        .and_then(Value::as_data)
        .and_then(|bytes| plist::from_bytes(bytes).ok())
        .unwrap_or_default();
    let genres = [metadata.genre, metadata.secondary_genre];
    genres.into_iter().flatten().collect()
}

fn bytes(attributes: &Dictionary, key: &str) -> Option<u64> {
    attributes.get(key).and_then(Value::as_unsigned_integer)
}

/// A photo, a video or what goes with one, as the iPhone keeps it.
#[derive(Clone, PartialEq, Eq)]
pub struct MediaFile {
    /// The folder and the name, such as `100APPLE/IMG_0001.HEIC`.
    pub path: String,
    pub size: u64,
    /// When it was changed, in nanoseconds since 1970. It only tells whether it is still the same.
    pub modified: Option<i64>,
}

/// The name of a photo is personal, so it does not show.
impl fmt::Debug for MediaFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut file = formatter.debug_struct("MediaFile");
        file.field("size", &self.size).finish_non_exhaustive()
    }
}

/// Bytes of documents and data by bundle id. They are erased when the app is removed.
pub type DataSizes = BTreeMap<String, u64>;

/// Battery and storage of an iPhone. What it does not tell stays `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Condition {
    /// From 0 to 100.
    pub battery_percent: Option<u8>,
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
}

/// What an iPhone may tell about itself besides its [`Condition`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Diagnostics {
    /// What the battery holds now, compared to a new one. It is not how charged it is.
    pub capacity_percent: Option<u8>,
    pub cycles: Option<u32>,
    /// Tenths of a degree Celsius.
    pub temperature_tenths: Option<i32>,
    pub is_charging: Option<bool>,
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
    /// iPhone ask anything. An iPhone that is reachable by cable and by Wi-Fi comes once, by
    /// cable.
    async fn devices(&self) -> Result<Vec<DetectedDevice>, DeviceError>;

    /// Connects to an iPhone, which asks "Trust This Computer?" the first time.
    ///
    /// Returns [`DeviceError::NeedsTrust`] while the question is unanswered. The interface
    /// calls again after the person answers.
    async fn connect(&self, id: &DeviceId) -> Result<Arc<dyn DeviceSession>, DeviceError>;
}

/// An iPhone that trusts this computer.
///
/// Implementations never repeat a write or a removal on their own: when the connection drops in
/// the middle, the core reads again and decides.
#[async_trait]
pub trait DeviceSession: fmt::Debug + Send + Sync {
    async fn info(&self) -> Result<DeviceInfo, DeviceError>;

    /// Limits of the home screen, from `getHomeScreenIconMetrics`.
    async fn grid(&self) -> Result<GridSpec, DeviceError>;

    /// Reads the dock and the screens.
    async fn read_icon_state(&self) -> Result<RawIconState, DeviceError>;

    /// Replaces the dock and the screens.
    ///
    /// Success only means that the request left and that no refusal came back: the cable may have
    /// come out right after, and the iPhone is known to ignore some requests in silence, such as
    /// when the screen is locked. The core reads again to compare.
    ///
    /// Returns [`DeviceError::Locked`] without sending anything when the screen is locked.
    async fn write_icon_state(&self, write: ApprovedWrite) -> Result<(), DeviceError>;

    /// Lists the apps that the person installed, including the offloaded ones.
    ///
    /// Apps of iOS may be missing: what is on the screens and not in this list is one of them.
    async fn apps(&self) -> Result<Vec<InstalledApp>, DeviceError>;

    /// Measures the documents and data of some apps.
    ///
    /// The iPhone takes long to measure, so the interface shows the apps first and asks for this
    /// in small groups. Apps without an answer are left out of the reply.
    async fn data_sizes(&self, bundle_ids: &[String]) -> Result<DataSizes, DeviceError>;

    /// Removes one app and all its data. There is no way back.
    async fn remove_app(&self, removal: ApprovedRemoval) -> Result<(), DeviceError>;

    /// Whether changes inside the widgets may be written here: new stacks, other members, copies.
    ///
    /// Nobody measured yet what a real iPhone does with the choices of the person in them, so only
    /// the simulated one says yes.
    fn takes_widget_changes(&self) -> bool {
        false
    }

    /// Icon of an app or web clip as PNG, by the `displayIdentifier` of the item.
    async fn icon_png(&self, display_identifier: &str) -> Result<Vec<u8>, DeviceError>;

    /// Battery and storage, only for the person to see.
    async fn condition(&self) -> Result<Condition, DeviceError> {
        Ok(Condition::default())
    }

    /// What only some iPhones tell, or `None` when nobody made sure yet of what the answer of this
    /// one means.
    async fn diagnostics(&self) -> Result<Option<Diagnostics>, DeviceError> {
        Ok(None)
    }

    /// The first screen as the iPhone draws it now, as PNG, when it can tell.
    ///
    /// It has names, badges and what the widgets say. It is only for the person to look at: never
    /// save it, log it or send it to an AI.
    async fn first_screen_png(&self) -> Result<Option<Vec<u8>>, DeviceError> {
        Ok(None)
    }

    /// Names of what may be a screenshot among the photos, from the oldest to the newest.
    ///
    /// It only looks at names. No photo is opened.
    async fn screenshots(&self) -> Result<Vec<String>, DeviceError> {
        Ok(Vec::new())
    }

    /// One of the [`DeviceSession::screenshots`], as PNG, or `None` while the iPhone is still
    /// saving it.
    ///
    /// It may show anything: never save it or log it, nor its name.
    async fn screenshot_png(&self, _name: &str) -> Result<Option<Vec<u8>>, DeviceError> {
        Ok(None)
    }

    /// Paths of the photos, the videos and what goes with them, by folder. It opens none.
    ///
    /// There is no way here to change or to remove any of them.
    async fn media(&self) -> Result<Vec<String>, DeviceError> {
        Err(no_photos())
    }

    /// The size and the date of one of the [`DeviceSession::media`]. A link is refused.
    async fn media_file(&self, _path: &str) -> Result<MediaFile, DeviceError> {
        Err(no_photos())
    }

    /// A piece of one of the [`DeviceSession::media`]. It is shorter than asked only at the end.
    async fn read_media(
        &self,
        _path: &str,
        _offset: u64,
        _length: u32,
    ) -> Result<Vec<u8>, DeviceError> {
        Err(no_photos())
    }
}

fn no_photos() -> DeviceError {
    DeviceError::Refused("the photos cannot be read".into())
}

use std::{fmt, sync::Arc};

use async_trait::async_trait;
use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    device::{
        Condition, DataSizes, DeviceError, DeviceInfo, DeviceSession, InstalledApp, MediaFile,
    },
    grid::GridSpec,
    raw::RawIconState,
};
use idevice::{
    IdeviceError, afc::AfcClient, installation_proxy::InstallationProxyClient,
    springboardservices::SpringBoardServicesClient,
};
use plist::{Dictionary, Value};
use tokio::{sync::Mutex, time::timeout};

use crate::{
    link::{Link, ask_number, ask_text, within},
    media, photos,
    service::{Service, ask},
};

/// The way of describing the screens that includes widgets, asked for when reading and writing.
const SCREENS_FORMAT: Option<&str> = Some("2");

/// The field where a widget tells what the person chose in it, such as a city, and the one where
/// the iPhone looks for that choice when it takes new screens.
const CHOICE_TOLD: &str = "userSelectedElementIdentifier";
const CHOICE_TAKEN: &str = "uniqueIdentifier";

/// Where the iPhone keeps what it tells about its battery and its storage.
const BATTERY: &str = "com.apple.mobile.battery";
const STORAGE: &str = "com.apple.disk_usage";

/// An iPhone that trusts this computer.
pub(crate) struct UsbSession {
    link: Link,
    screens: Service<SpringBoardServicesClient>,
    apps: Service<InstallationProxyClient>,
    files: Service<AfcClient>,
    /// Apart from the screenshots, which do not have to wait for a whole export.
    media: Service<AfcClient>,
    /// Held while something changes on the iPhone, so that it is one thing at a time. Every
    /// session of a gateway shares it.
    changing: Arc<Mutex<()>>,
}

impl fmt::Debug for UsbSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UsbSession")
            .field("link", &self.link)
            .finish_non_exhaustive()
    }
}

impl UsbSession {
    pub(crate) fn new(link: Link, changing: Arc<Mutex<()>>) -> Self {
        Self {
            link,
            screens: Service::new(),
            apps: Service::new(),
            files: Service::new(),
            media: Service::new(),
            changing,
        }
    }

    /// Lists apps with some of their attributes.
    ///
    /// Only the apps that the person installed: iOS has hundreds of its own, most of them
    /// without an icon, and none can be removed.
    async fn browse(
        &self,
        attributes: &[&str],
        bundle_ids: Option<&[String]>,
    ) -> Result<Vec<Dictionary>, DeviceError> {
        let mut options = Dictionary::new();
        options.insert("ApplicationType".into(), "User".into());
        options.insert("ReturnAttributes".into(), list(attributes));
        // Without it, the offloaded apps do not come.
        options.insert("ShowPlaceholders".into(), true.into());
        if let Some(bundle_ids) = bundle_ids {
            options.insert("BundleIDs".into(), list(bundle_ids));
        }
        let options = Value::Dictionary(options);
        let limit = self.link.config.apps_timeout;
        let apps = self
            .apps
            .read(&self.link, limit, |apps| {
                Box::pin(apps.browse(Some(options.clone())))
            })
            .await?;
        Ok(apps
            .into_iter()
            .filter_map(Value::into_dictionary)
            .collect())
    }
}

#[async_trait]
impl DeviceSession for UsbSession {
    async fn info(&self) -> Result<DeviceInfo, DeviceError> {
        let mut lockdown = self.link.lockdown().await?;
        within(self.link.config.request_timeout, async {
            Ok(DeviceInfo {
                id: self.link.id.clone(),
                connection: self.link.connection,
                name: ask_text(&mut lockdown, "DeviceName").await?,
                product_type: ask_text(&mut lockdown, "ProductType").await?,
                ios_version: ask_text(&mut lockdown, "ProductVersion").await?,
            })
        })
        .await
    }

    async fn grid(&self) -> Result<GridSpec, DeviceError> {
        let limit = self.link.config.request_timeout;
        let metrics = self
            .screens
            .read(&self.link, limit, |screens| {
                Box::pin(screens.get_homescreen_icon_metrics())
            })
            .await?;
        Ok(GridSpec::from_metrics(&metrics))
    }

    async fn read_icon_state(&self) -> Result<RawIconState, DeviceError> {
        let limit = self.link.config.request_timeout;
        let state = self
            .screens
            .read(&self.link, limit, |screens| {
                Box::pin(screens.get_icon_state(SCREENS_FORMAT))
            })
            .await?;
        RawIconState::from_value(state)
            .map_err(|error| DeviceError::UnexpectedReply(error.to_string()))
    }

    async fn write_icon_state(&self, write: ApprovedWrite) -> Result<(), DeviceError> {
        let config = &self.link.config;
        let _change = self.changing.lock().await;
        let _reads = self.screens.stop().await;
        let mut screens: SpringBoardServicesClient = self.link.open().await?;
        self.link.require_unlocked().await?;
        let mut state = write.into_state().to_value();
        repeat_widget_choices(&mut state);
        ask(
            config.request_timeout,
            screens.set_icon_state_with_version(state, SCREENS_FORMAT),
        )
        .await?;
        // The iPhone may say nothing, send an empty message or close the connection, and none
        // of them tells whether the screens changed. Only a refusal is worth anything.
        match timeout(config.write_reply_timeout, refusal(&mut screens)).await {
            Ok(Some(reason)) => Err(DeviceError::Refused(reason)),
            Ok(None) | Err(_) => Ok(()),
        }
    }

    async fn apps(&self) -> Result<Vec<InstalledApp>, DeviceError> {
        let apps = self.browse(InstalledApp::ATTRIBUTES, None).await?;
        Ok(apps
            .iter()
            .filter_map(InstalledApp::from_attributes)
            .collect())
    }

    async fn data_sizes(&self, bundle_ids: &[String]) -> Result<DataSizes, DeviceError> {
        // The iPhone takes no ids for all of them, and measuring every app takes long.
        if bundle_ids.is_empty() {
            return Ok(DataSizes::new());
        }
        let apps = self
            .browse(InstalledApp::DATA_ATTRIBUTES, Some(bundle_ids))
            .await?;
        let sizes = apps.iter().filter_map(|app| {
            let bundle_id = app.get("CFBundleIdentifier")?.as_string()?;
            Some((bundle_id.to_owned(), InstalledApp::data_bytes_from(app)?))
        });
        Ok(sizes.collect())
    }

    async fn remove_app(&self, removal: ApprovedRemoval) -> Result<(), DeviceError> {
        let _change = self.changing.lock().await;
        let _reads = self.apps.stop().await;
        let mut apps: InstallationProxyClient = self.link.open().await?;
        ask(
            self.link.config.removal_timeout,
            apps.uninstall(removal.bundle_id(), None),
        )
        .await
    }

    async fn icon_png(&self, display_identifier: &str) -> Result<Vec<u8>, DeviceError> {
        let limit = self.link.config.request_timeout;
        self.screens
            .read(&self.link, limit, |screens| {
                Box::pin(screens.get_icon_pngdata(display_identifier.to_owned()))
            })
            .await
    }

    async fn condition(&self) -> Result<Condition, DeviceError> {
        let mut lockdown = self.link.lockdown().await?;
        within(self.link.config.request_timeout, async {
            let battery = ask_number(&mut lockdown, BATTERY, "BatteryCurrentCapacity").await?;
            let battery = battery.and_then(|percent| u8::try_from(percent).ok());
            Ok(Condition {
                battery_percent: battery.filter(|percent| *percent <= 100),
                total_bytes: ask_number(&mut lockdown, STORAGE, "TotalDiskCapacity").await?,
                // `TotalDataAvailable` also counts what iOS could erase by itself.
                free_bytes: ask_number(&mut lockdown, STORAGE, "AmountDataAvailable").await?,
            })
        })
        .await
    }

    async fn first_screen_png(&self) -> Result<Option<Vec<u8>>, DeviceError> {
        let limit = self.link.config.request_timeout;
        self.screens
            .read(&self.link, limit, |screens| {
                Box::pin(async {
                    // The library takes it for the wallpaper, but it comes with the icons.
                    match screens.get_home_screen_wallpaper_preview_pngdata().await {
                        Ok(png) => Ok(Some(png)),
                        // An answer without a picture.
                        Err(IdeviceError::UnexpectedResponse(_)) => Ok(None),
                        Err(error) => Err(error),
                    }
                })
            })
            .await
    }

    async fn screenshots(&self) -> Result<Vec<String>, DeviceError> {
        let limit = self.link.config.request_timeout;
        self.files
            .read(&self.link, limit, |files| Box::pin(photos::names(files)))
            .await
    }

    async fn screenshot_png(&self, name: &str) -> Result<Option<Vec<u8>>, DeviceError> {
        let path = photos::path_of(name)?;
        let limit = self.link.config.request_timeout;
        let read = self.files.read(&self.link, limit, |files| {
            Box::pin(photos::read(files, path.clone()))
        });
        match read.await? {
            Some(png) if !photos::is_of_the_screen(&png) => {
                Err(DeviceError::Refused("this is another picture".into()))
            }
            png => Ok(png),
        }
    }

    async fn media(&self) -> Result<Vec<String>, DeviceError> {
        // There may be thousands of names, as with the apps.
        let limit = self.link.config.apps_timeout;
        self.media
            .read(&self.link, limit, |files| Box::pin(media::paths(files)))
            .await
    }

    async fn media_file(&self, path: &str) -> Result<MediaFile, DeviceError> {
        let whole = media::path_of(path)?;
        let limit = self.link.config.request_timeout;
        let about = self.media.read(&self.link, limit, |files| {
            Box::pin(files.get_file_info_raw(whole.clone()))
        });
        media::describe(path, &about.await?)
    }

    async fn read_media(
        &self,
        path: &str,
        offset: u64,
        length: u32,
    ) -> Result<Vec<u8>, DeviceError> {
        let path = media::path_of(path)?;
        let limit = self.link.config.request_timeout;
        self.media
            .read(&self.link, limit, |files| {
                Box::pin(media::read(files, path.clone(), offset, length))
            })
            .await
    }
}

/// Puts what the person chose in each widget where the iPhone will look for it. Without this, the
/// widget goes back to what it showed when it was new.
///
/// Stacks are left alone: there the same field tells which widget is on top, and each widget
/// inside already comes with its choice in the right place.
fn repeat_widget_choices(screens: &mut Value) {
    let lists = screens.as_array_mut().into_iter().flatten();
    let items = lists.filter_map(Value::as_array_mut).flatten();
    for item in items.filter_map(Value::as_dictionary_mut) {
        if item.contains_key("elements") || item.contains_key(CHOICE_TAKEN) {
            continue;
        }
        if let Some(choice) = item.get(CHOICE_TOLD).cloned() {
            item.insert(CHOICE_TAKEN.into(), choice);
        }
    }
}

/// Waits for the iPhone to say why it did not take the screens.
async fn refusal(screens: &mut SpringBoardServicesClient) -> Option<String> {
    let size = screens.idevice.read_raw(size_of::<u32>()).await.ok()?;
    let size = u32::from_be_bytes(size.try_into().ok()?);
    let body = screens.idevice.read_raw(size as usize).await.ok()?;
    let reply: Dictionary = plist::from_bytes(&body).ok()?;
    let reason = reply.get("Error").or_else(|| reply.get("error"))?;
    Some(reason.as_string().unwrap_or("no reason given").to_owned())
}

fn list(texts: &[impl AsRef<str>]) -> Value {
    Value::Array(texts.iter().map(|text| text.as_ref().into()).collect())
}

//! A connection that goes on after the cable goes out and comes back, or gets other settings.

use std::sync::{Arc, PoisonError, RwLock};

use async_trait::async_trait;
use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    device::{
        Condition, DataSizes, DeviceError, DeviceGateway, DeviceId, DeviceInfo, DeviceSession,
        Diagnostics, InstalledApp, MediaFile,
    },
    grid::GridSpec,
    raw::RawIconState,
};
use tokio::sync::Mutex;

/// The way to the iPhones. The settings of the cable may change it while an iPhone is open.
#[derive(Clone, Debug)]
pub(crate) struct Way(Arc<RwLock<Arc<dyn DeviceGateway>>>);

impl Way {
    pub(crate) fn new(gateway: Arc<dyn DeviceGateway>) -> Self {
        Self(Arc::new(RwLock::new(gateway)))
    }

    pub(crate) fn now(&self) -> Arc<dyn DeviceGateway> {
        let gateway = self.0.read();
        gateway.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn change(&self, gateway: Arc<dyn DeviceGateway>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = gateway;
    }
}

/// The same iPhone through as many connections as it takes, since each one ends for good when the
/// cable goes out, and keeps the settings that it started with.
///
/// Only what reads is asked again. A write or a removal may have arrived, so it is never repeated:
/// the core reads the iPhone and decides.
#[derive(Debug)]
pub(crate) struct Steady {
    id: DeviceId,
    way: Way,
    takes_widget_changes: bool,
    now: Mutex<Connection>,
}

#[derive(Debug)]
struct Connection {
    gateway: Arc<dyn DeviceGateway>,
    iphone: Arc<dyn DeviceSession>,
}

impl Connection {
    async fn open(way: &Way, id: &DeviceId) -> Result<Self, DeviceError> {
        let gateway = way.now();
        let iphone = gateway.connect(id).await?;
        Ok(Self { gateway, iphone })
    }
}

impl Steady {
    pub(crate) async fn connect(
        way: Way,
        id: DeviceId,
    ) -> Result<Arc<dyn DeviceSession>, DeviceError> {
        let now = Connection::open(&way, &id).await?;
        Ok(Arc::new(Self {
            id,
            way,
            takes_widget_changes: now.iphone.takes_widget_changes(),
            now: Mutex::new(now),
        }))
    }

    async fn now(&self) -> Result<Arc<dyn DeviceSession>, DeviceError> {
        let mut now = self.now.lock().await;
        if !Arc::ptr_eq(&now.gateway, &self.way.now()) {
            *now = Connection::open(&self.way, &self.id).await?;
        }
        Ok(now.iphone.clone())
    }

    /// Opens another connection, once for all the requests that were using the one that ended.
    async fn instead_of(
        &self,
        ended: &Arc<dyn DeviceSession>,
    ) -> Result<Arc<dyn DeviceSession>, DeviceError> {
        let mut now = self.now.lock().await;
        if Arc::ptr_eq(&now.iphone, ended) {
            *now = Connection::open(&self.way, &self.id).await?;
        }
        Ok(now.iphone.clone())
    }

    async fn read<T, F>(
        &self,
        ask: impl Fn(Arc<dyn DeviceSession>) -> F + Send + Sync,
    ) -> Result<T, DeviceError>
    where
        T: Send,
        F: Future<Output = Result<T, DeviceError>> + Send,
    {
        let iphone = self.now().await?;
        match ask(iphone.clone()).await {
            Err(DeviceError::Disconnected) => ask(self.instead_of(&iphone).await?).await,
            answer => answer,
        }
    }
}

#[async_trait]
impl DeviceSession for Steady {
    async fn info(&self) -> Result<DeviceInfo, DeviceError> {
        self.read(|iphone| async move { iphone.info().await }).await
    }

    async fn grid(&self) -> Result<GridSpec, DeviceError> {
        self.read(|iphone| async move { iphone.grid().await }).await
    }

    async fn read_icon_state(&self) -> Result<RawIconState, DeviceError> {
        self.read(|iphone| async move { iphone.read_icon_state().await })
            .await
    }

    async fn write_icon_state(&self, write: ApprovedWrite) -> Result<(), DeviceError> {
        self.now().await?.write_icon_state(write).await
    }

    async fn apps(&self) -> Result<Vec<InstalledApp>, DeviceError> {
        self.read(|iphone| async move { iphone.apps().await }).await
    }

    async fn data_sizes(&self, bundle_ids: &[String]) -> Result<DataSizes, DeviceError> {
        self.read(|iphone| async move { iphone.data_sizes(bundle_ids).await })
            .await
    }

    async fn remove_app(&self, removal: ApprovedRemoval) -> Result<(), DeviceError> {
        self.now().await?.remove_app(removal).await
    }

    /// Only a gateway in memory has an iPhone that takes them, and that one says so by itself.
    fn takes_widget_changes(&self) -> bool {
        self.takes_widget_changes
    }

    async fn icon_png(&self, display_identifier: &str) -> Result<Vec<u8>, DeviceError> {
        self.read(|iphone| async move { iphone.icon_png(display_identifier).await })
            .await
    }

    async fn condition(&self) -> Result<Condition, DeviceError> {
        self.read(|iphone| async move { iphone.condition().await })
            .await
    }

    async fn diagnostics(&self) -> Result<Option<Diagnostics>, DeviceError> {
        self.read(|iphone| async move { iphone.diagnostics().await })
            .await
    }

    async fn first_screen_png(&self) -> Result<Option<Vec<u8>>, DeviceError> {
        self.read(|iphone| async move { iphone.first_screen_png().await })
            .await
    }

    async fn screenshots(&self) -> Result<Vec<String>, DeviceError> {
        self.read(|iphone| async move { iphone.screenshots().await })
            .await
    }

    async fn screenshot_png(&self, name: &str) -> Result<Option<Vec<u8>>, DeviceError> {
        self.read(|iphone| async move { iphone.screenshot_png(name).await })
            .await
    }

    async fn media(&self) -> Result<Vec<String>, DeviceError> {
        self.read(|iphone| async move { iphone.media().await })
            .await
    }

    async fn media_file(&self, path: &str) -> Result<MediaFile, DeviceError> {
        self.read(|iphone| async move { iphone.media_file(path).await })
            .await
    }

    async fn read_media(
        &self,
        path: &str,
        offset: u64,
        length: u32,
    ) -> Result<Vec<u8>, DeviceError> {
        self.read(|iphone| async move { iphone.read_media(path, offset, length).await })
            .await
    }
}

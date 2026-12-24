//! A connection that goes on after the cable goes out and comes back.

use std::sync::Arc;

use async_trait::async_trait;
use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    device::{
        Condition, DataSizes, DeviceError, DeviceGateway, DeviceId, DeviceInfo, DeviceSession,
        InstalledApp,
    },
    grid::GridSpec,
    raw::RawIconState,
};
use tokio::sync::Mutex;

/// The same iPhone through as many connections as it takes, since each one ends for good when the
/// cable goes out.
///
/// Only what reads is asked again. A write or a removal may have arrived, so it is never repeated:
/// the core reads the iPhone and decides.
#[derive(Debug)]
pub(crate) struct Steady {
    id: DeviceId,
    gateway: Arc<dyn DeviceGateway>,
    now: Mutex<Arc<dyn DeviceSession>>,
}

impl Steady {
    pub(crate) async fn connect(
        gateway: Arc<dyn DeviceGateway>,
        id: DeviceId,
    ) -> Result<Arc<dyn DeviceSession>, DeviceError> {
        let now = Mutex::new(gateway.connect(&id).await?);
        Ok(Arc::new(Self { id, gateway, now }))
    }

    async fn now(&self) -> Arc<dyn DeviceSession> {
        self.now.lock().await.clone()
    }

    /// Opens another connection, once for all the requests that were using the one that ended.
    async fn instead_of(
        &self,
        ended: &Arc<dyn DeviceSession>,
    ) -> Result<Arc<dyn DeviceSession>, DeviceError> {
        let mut now = self.now.lock().await;
        if Arc::ptr_eq(&now, ended) {
            *now = self.gateway.connect(&self.id).await?;
        }
        Ok(now.clone())
    }

    async fn read<T, F>(
        &self,
        ask: impl Fn(Arc<dyn DeviceSession>) -> F + Send + Sync,
    ) -> Result<T, DeviceError>
    where
        T: Send,
        F: Future<Output = Result<T, DeviceError>> + Send,
    {
        let iphone = self.now().await;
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
        self.now().await.write_icon_state(write).await
    }

    async fn apps(&self) -> Result<Vec<InstalledApp>, DeviceError> {
        self.read(|iphone| async move { iphone.apps().await }).await
    }

    async fn data_sizes(&self, bundle_ids: &[String]) -> Result<DataSizes, DeviceError> {
        self.read(|iphone| async move { iphone.data_sizes(bundle_ids).await })
            .await
    }

    async fn remove_app(&self, removal: ApprovedRemoval) -> Result<(), DeviceError> {
        self.now().await.remove_app(removal).await
    }

    async fn icon_png(&self, display_identifier: &str) -> Result<Vec<u8>, DeviceError> {
        self.read(|iphone| async move { iphone.icon_png(display_identifier).await })
            .await
    }

    async fn condition(&self) -> Result<Condition, DeviceError> {
        self.read(|iphone| async move { iphone.condition().await })
            .await
    }

    async fn first_screen_png(&self) -> Result<Option<Vec<u8>>, DeviceError> {
        self.read(|iphone| async move { iphone.first_screen_png().await })
            .await
    }
}

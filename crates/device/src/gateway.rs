use std::sync::Arc;

use async_trait::async_trait;
use futures_util::future::join_all;
use griddo_core::device::{DetectedDevice, DeviceError, DeviceGateway, DeviceId, DeviceSession};

use crate::{config::UsbConfig, link::Link, session::UsbSession};

/// Finds the iPhones that the USB service of the system can see.
#[derive(Debug)]
pub struct UsbGateway {
    config: UsbConfig,
}

impl UsbGateway {
    pub fn new(config: UsbConfig) -> Self {
        Self { config }
    }
}

#[async_trait]
impl DeviceGateway for UsbGateway {
    async fn devices(&self) -> Result<Vec<DetectedDevice>, DeviceError> {
        let links = Link::all(&self.config).await?;
        let detected = join_all(links.iter().map(Link::detect)).await;
        Ok(detected.into_iter().flatten().collect())
    }

    async fn connect(&self, id: &DeviceId) -> Result<Arc<dyn DeviceSession>, DeviceError> {
        let links = Link::all(&self.config).await?;
        let link = links
            .into_iter()
            .find(|link| link.id == *id)
            .ok_or(DeviceError::Disconnected)?;
        match link.lockdown().await {
            Ok(_) => {}
            Err(DeviceError::NeedsTrust) => link.pair().await?,
            Err(error) => return Err(error),
        }
        Ok(Arc::new(UsbSession::new(link)))
    }
}

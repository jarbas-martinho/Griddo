//! The cable, with made-up iPhones at the other end.

use std::sync::Arc;

use async_trait::async_trait;
use griddo_core::device::{
    DetectedDevice, DeviceError, DeviceGateway, DeviceId, DeviceSession, Readiness,
};

use crate::iphone::SimulatedIphone;

/// Finds the simulated iPhones it was given.
#[derive(Clone, Debug, Default)]
pub struct SimulatedGateway {
    iphones: Vec<Arc<SimulatedIphone>>,
}

impl SimulatedGateway {
    pub fn new(iphones: impl IntoIterator<Item = Arc<SimulatedIphone>>) -> Self {
        Self {
            iphones: iphones.into_iter().collect(),
        }
    }
}

#[async_trait]
impl DeviceGateway for SimulatedGateway {
    async fn devices(&self) -> Result<Vec<DetectedDevice>, DeviceError> {
        let connected = self.iphones.iter().filter(|iphone| iphone.is_connected());
        Ok(connected
            .map(|iphone| DetectedDevice {
                id: iphone.info().id.clone(),
                connection: iphone.info().connection,
                readiness: iphone.readiness(),
                name: Some(iphone.info().name.clone()),
            })
            .collect())
    }

    async fn connect(&self, id: &DeviceId) -> Result<Arc<dyn DeviceSession>, DeviceError> {
        let mut iphones = self.iphones.iter();
        let iphone = iphones
            .find(|iphone| iphone.info().id == *id && iphone.is_connected())
            .ok_or(DeviceError::Disconnected)?;
        match iphone.readiness() {
            Readiness::Ready => Ok(Arc::new(iphone.open())),
            Readiness::Locked => Err(DeviceError::Locked),
            Readiness::NeedsTrust => Err(DeviceError::NeedsTrust),
        }
    }
}

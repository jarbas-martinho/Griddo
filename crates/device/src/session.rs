use async_trait::async_trait;
use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    device::{DataSizes, DeviceError, DeviceInfo, DeviceSession, InstalledApp},
    grid::GridSpec,
    raw::RawIconState,
};

use crate::link::{Link, ask_text, within};

/// An iPhone that trusts this computer.
#[derive(Debug)]
pub(crate) struct UsbSession {
    link: Link,
}

impl UsbSession {
    pub(crate) fn new(link: Link) -> Self {
        Self { link }
    }
}

fn not_written_yet<T>() -> Result<T, DeviceError> {
    Err(DeviceError::UnexpectedReply("not written yet".into()))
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
        not_written_yet()
    }

    async fn read_icon_state(&self) -> Result<RawIconState, DeviceError> {
        not_written_yet()
    }

    async fn write_icon_state(&self, _write: ApprovedWrite) -> Result<(), DeviceError> {
        not_written_yet()
    }

    async fn apps(&self) -> Result<Vec<InstalledApp>, DeviceError> {
        not_written_yet()
    }

    async fn data_sizes(&self, _bundle_ids: &[String]) -> Result<DataSizes, DeviceError> {
        not_written_yet()
    }

    async fn remove_app(&self, _removal: ApprovedRemoval) -> Result<(), DeviceError> {
        not_written_yet()
    }

    async fn icon_png(&self, _display_identifier: &str) -> Result<Vec<u8>, DeviceError> {
        not_written_yet()
    }
}

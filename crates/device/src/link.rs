//! The way to one iPhone. Opens the conversations with it and puts a limit on every wait, which
//! the library does not do.

use std::{fmt, time::Duration};

use griddo_core::device::{Connection, DetectedDevice, DeviceError, DeviceId, Readiness};
use idevice::{
    IdeviceError, IdeviceService,
    lockdown::LockdownClient,
    pairing_file::PairingFile,
    provider::{IdeviceProvider, UsbmuxdProvider},
    usbmuxd::{Connection as SeenBy, UsbmuxdAddr, UsbmuxdConnection, UsbmuxdDevice},
};
use plist::Value;
use tokio::time::timeout;
use uuid::Uuid;

use crate::{config::UsbConfig, error::translate};

/// Number that comes back with each answer of the USB service. Each connection asks one thing
/// at a time, so it never changes.
const TAG: u32 = 1;

/// Encryption from before iOS 5, which this build does not have.
const LEGACY: bool = false;

pub(crate) struct Link {
    pub(crate) id: DeviceId,
    pub(crate) connection: Connection,
    pub(crate) config: UsbConfig,
    provider: UsbmuxdProvider,
}

/// Shows neither the address of the iPhone nor its whole identifier.
impl fmt::Debug for Link {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Link")
            .field("id", &self.id)
            .field("connection", &self.connection)
            .finish_non_exhaustive()
    }
}

impl Link {
    /// Every iPhone that the USB service sees now, each one once.
    pub(crate) async fn all(config: &UsbConfig) -> Result<Vec<Self>, DeviceError> {
        let address = address(config)?;
        let limit = config.request_timeout;
        let mut usb = open_usb(&address, limit).await?;
        let seen = async { usb.get_devices().await.map_err(translate) };
        let seen = within(limit, seen).await?;
        let links = prefer_the_cable(seen).into_iter().map(|device| Self {
            id: DeviceId::new(device.udid.as_str()),
            connection: match device.connection_type {
                SeenBy::Usb => Connection::Usb,
                SeenBy::Network(_) | SeenBy::Unknown(_) => Connection::Network,
            },
            config: config.clone(),
            provider: device.to_provider(address.clone(), config.label.clone()),
        });
        Ok(links.collect())
    }

    /// Finds out whether the iPhone can be used, without making it ask anything.
    ///
    /// Returns `None` when it was unplugged in the meantime.
    pub(crate) async fn detect(&self) -> Option<DetectedDevice> {
        let mut name = None;
        let readiness = match timeout(self.config.detection_timeout, self.look(&mut name)).await {
            Ok(Ok(())) => Readiness::Ready,
            Ok(Err(DeviceError::NeedsTrust)) => Readiness::NeedsTrust,
            Ok(Err(DeviceError::Disconnected)) => return None,
            // An iPhone that does not answer usually wakes up when it is unlocked.
            Ok(Err(DeviceError::Locked)) | Err(_) => Readiness::Locked,
            // Connecting fails for the same reason, and then the person gets to see it.
            Ok(Err(_)) => Readiness::Ready,
        };
        Some(DetectedDevice {
            id: self.id.clone(),
            connection: self.connection,
            readiness,
            name,
        })
    }

    /// Goes as far as it can. The name comes first because it needs no trust.
    async fn look(&self, name: &mut Option<String>) -> Result<(), DeviceError> {
        let mut lockdown = self.call().await?;
        *name = Some(ask_text(&mut lockdown, "DeviceName").await?);
        self.enter(&mut lockdown, &self.keys().await?).await?;
        check_unlocked(&mut lockdown).await
    }

    /// Starts a conversation with an iPhone that trusts this computer.
    pub(crate) async fn lockdown(&self) -> Result<LockdownClient, DeviceError> {
        within(self.config.request_timeout, async {
            let mut lockdown = self.call().await?;
            self.enter(&mut lockdown, &self.keys().await?).await?;
            Ok(lockdown)
        })
        .await
    }

    /// Fails with [`DeviceError::Locked`] when the screen is locked.
    pub(crate) async fn require_unlocked(&self) -> Result<(), DeviceError> {
        let mut lockdown = self.lockdown().await?;
        within(self.config.request_timeout, check_unlocked(&mut lockdown)).await
    }

    /// Makes the iPhone ask "Trust This Computer?" and keeps the keys once the answer is yes.
    pub(crate) async fn pair(&self) -> Result<(), DeviceError> {
        within(self.config.pairing_timeout, async {
            let mut usb = open_usb(&self.provider.addr, self.config.request_timeout).await?;
            let computer = usb.get_buid().await.map_err(translate)?;
            let host = Uuid::new_v4().to_string().to_uppercase();
            let mut lockdown = self.call().await?;
            let keys = lockdown
                .pair_once(host, computer, Some(&self.config.label))
                .await
                .map_err(translate)?;
            // The app of Apple uses the same keys, so new ones only take their place after
            // they have opened a conversation.
            self.enter(&mut self.call().await?, &keys).await?;
            let record = keys.serialize().map_err(translate)?;
            usb.save_pair_record(self.id.as_str(), record)
                .await
                .map_err(translate)
        })
        .await
    }

    /// Opens one of the services of the iPhone.
    ///
    /// The library has its own way to do this, without making sure of which iPhone answers.
    pub(crate) async fn open<S: IdeviceService>(&self) -> Result<S, DeviceError> {
        within(self.config.request_timeout, async {
            let keys = self.keys().await?;
            let mut lockdown = self.call().await?;
            self.enter(&mut lockdown, &keys).await?;
            let service = lockdown.start_service(S::service_name()).await;
            let (port, is_secure) = service.map_err(translate)?;
            let mut stream = self.provider.connect(port).await.map_err(translate)?;
            if is_secure {
                let secured = stream.start_session(&keys, LEGACY).await;
                secured.map_err(translate)?;
            }
            S::from_stream(stream).await.map_err(translate)
        })
        .await
    }

    async fn call(&self) -> Result<LockdownClient, DeviceError> {
        LockdownClient::connect(&self.provider)
            .await
            .map_err(translate)
    }

    /// The keys that prove to the iPhone that it trusts this computer.
    async fn keys(&self) -> Result<PairingFile, DeviceError> {
        match self.provider.get_pairing_file().await {
            Ok(keys) => Ok(keys),
            Err(error @ IdeviceError::Socket(_)) => Err(translate(error)),
            // There are none, or they cannot be read. Trusting again solves both.
            Err(_) => Err(DeviceError::NeedsTrust),
        }
    }

    /// Shows the keys and makes sure that the chosen iPhone is the one that took them.
    ///
    /// The way to an iPhone is a number that the USB service gave it. When the service starts
    /// again it counts from one, and the same number may lead to another iPhone.
    async fn enter(
        &self,
        lockdown: &mut LockdownClient,
        keys: &PairingFile,
    ) -> Result<(), DeviceError> {
        lockdown.start_session(keys).await.map_err(translate)?;
        let id = ask_text(lockdown, "UniqueDeviceID").await?;
        if is_the_same(&id, self.id.as_str()) {
            Ok(())
        } else {
            Err(DeviceError::Disconnected)
        }
    }
}

/// Compares two identifiers of an iPhone. Not every USB service writes the hyphen.
fn is_the_same(one: &str, other: &str) -> bool {
    let plain = |id: &str| id.replace('-', "");
    plain(one).eq_ignore_ascii_case(&plain(other))
}

/// Reads one of the texts that describe the iPhone.
pub(crate) async fn ask_text(
    lockdown: &mut LockdownClient,
    key: &str,
) -> Result<String, DeviceError> {
    let value = lockdown.get_value(Some(key), None).await;
    match value.map_err(translate)? {
        Value::String(text) => Ok(text),
        _ => Err(DeviceError::UnexpectedReply(format!("{key} is not a text"))),
    }
}

/// Reads one of the numbers that the iPhone tells about itself, or `None` when it does not.
pub(crate) async fn ask_number(
    lockdown: &mut LockdownClient,
    domain: &str,
    key: &str,
) -> Result<Option<u64>, DeviceError> {
    let value = lockdown.get_value(Some(key), Some(domain)).await;
    match value.map_err(translate) {
        Ok(value) => Ok(value.as_unsigned_integer()),
        Err(DeviceError::Refused(_) | DeviceError::UnexpectedReply(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

async fn check_unlocked(lockdown: &mut LockdownClient) -> Result<(), DeviceError> {
    let key = "PasswordProtected";
    let value = lockdown.get_value(Some(key), None).await;
    match value.map_err(translate)? {
        Value::Boolean(false) => Ok(()),
        Value::Boolean(true) => Err(DeviceError::Locked),
        _ => Err(DeviceError::UnexpectedReply(format!(
            "{key} is neither yes nor no"
        ))),
    }
}

/// Gives up on some work after a while.
pub(crate) async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, DeviceError>>,
) -> Result<T, DeviceError> {
    match timeout(limit, work).await {
        Ok(result) => result,
        Err(_) => Err(DeviceError::TimedOut(limit)),
    }
}

fn address(config: &UsbConfig) -> Result<UsbmuxdAddr, DeviceError> {
    match config.address {
        Some(address) => Ok(UsbmuxdAddr::TcpSocket(address)),
        None => UsbmuxdAddr::from_env_var()
            .map_err(|error| DeviceError::ServiceUnavailable(error.to_string())),
    }
}

async fn open_usb(
    address: &UsbmuxdAddr,
    limit: Duration,
) -> Result<UsbmuxdConnection, DeviceError> {
    let reason = match timeout(limit, address.connect(TAG)).await {
        Ok(Ok(connection)) => return Ok(connection),
        Ok(Err(IdeviceError::Socket(error))) => error.to_string(),
        Ok(Err(other)) => other.to_string(),
        // Windows insists for two seconds before it says that nobody listens.
        Err(_) => "nobody answers".to_owned(),
    };
    Err(DeviceError::ServiceUnavailable(reason))
}

/// The service lists an iPhone twice when it is on the cable and on the same Wi-Fi.
fn prefer_the_cable(seen: Vec<UsbmuxdDevice>) -> Vec<UsbmuxdDevice> {
    let mut chosen: Vec<UsbmuxdDevice> = Vec::new();
    for device in seen {
        match chosen.iter_mut().find(|known| known.udid == device.udid) {
            Some(known) if device.connection_type == SeenBy::Usb => *known = device,
            Some(_) => {}
            None => chosen.push(device),
        }
    }
    chosen
}

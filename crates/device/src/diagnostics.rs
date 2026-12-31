//! A first look at what an iPhone tells about its battery, apart from everything that the interface
//! shows.
//!
//! Nobody compared these values with a real iPhone yet, so they are for a person to look at in
//! `tests/real_iphone.rs`, and [`DeviceSession::diagnostics`] stays without an answer until then.
//! Of all that the service can do, only this question is asked: it can also turn the iPhone off.
//!
//! [`DeviceSession::diagnostics`]: griddo_core::device::DeviceSession::diagnostics

use griddo_core::device::{DeviceError, DeviceGateway, DeviceId};
use idevice::{IdeviceError, diagnostics_relay::DiagnosticsRelayClient};
use plist::Dictionary;

use crate::{gateway::UsbGateway, link::Link, service::ask};

/// The part of iOS that knows the battery.
const BATTERY: &str = "IOPMPowerSource";

/// A battery of an iPhone never held less nor more than this, in milliampere-hours. A number out of
/// it is of another kind, such as a percentage.
const CAPACITIES: std::ops::RangeInclusive<u64> = 500..=20_000;
const MOST_CYCLES: u64 = 20_000;
/// Hundredths of a degree Celsius.
const TEMPERATURES: std::ops::RangeInclusive<i64> = -4_000..=10_000;

/// What the iPhone said, with the units that it seems to use. What makes no sense in them is left
/// out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatteryProbe {
    pub cycles: Option<u32>,
    /// What it held when new, in milliampere-hours.
    pub design_capacity: Option<u32>,
    /// What it holds now when full, in milliampere-hours. It is not the percentage that the Settings
    /// of iOS show, and nobody made sure yet of how to get from one to the other.
    pub full_capacity: Option<u32>,
    /// Hundredths of a degree Celsius.
    pub temperature: Option<i32>,
    pub is_charging: Option<bool>,
}

impl BatteryProbe {
    fn from_fields(fields: &Dictionary) -> Self {
        let number = |key: &str| fields.get(key)?.as_unsigned_integer();
        let small = |number: u64| u32::try_from(number).ok();
        let capacity = |key: &str| {
            let capacity = number(key).filter(|capacity| CAPACITIES.contains(capacity));
            capacity.and_then(small)
        };
        let temperature = fields.get("Temperature");
        let temperature = temperature.and_then(|value| value.as_signed_integer());
        let temperature = temperature.filter(|value| TEMPERATURES.contains(value));
        Self {
            cycles: number("CycleCount")
                .filter(|cycles| *cycles <= MOST_CYCLES)
                .and_then(small),
            design_capacity: capacity("DesignCapacity"),
            full_capacity: capacity("NominalChargeCapacity")
                .or_else(|| capacity("AppleRawMaxCapacity")),
            temperature: temperature.and_then(|value| i32::try_from(value).ok()),
            is_charging: fields
                .get("IsCharging")
                .and_then(|value| value.as_boolean()),
        }
    }
}

impl UsbGateway {
    /// Asks an iPhone about its battery. The answer has more than that, such as serial numbers, and
    /// is thrown away here.
    pub async fn probe_battery(&self, id: &DeviceId) -> Result<BatteryProbe, DeviceError> {
        // It asks to trust this computer when it has to.
        self.connect(id).await?;
        let links = Link::all(self.config()).await?;
        let link = links.into_iter().find(|link| link.id == *id);
        let link = link.ok_or(DeviceError::Disconnected)?;
        let mut service: DiagnosticsRelayClient = link.open().await?;
        let limit = self.config().request_timeout;
        let answer = ask(limit, async {
            match service.ioregistry(None, None, Some(BATTERY)).await {
                // It answered, and does not tell.
                Err(IdeviceError::UnexpectedResponse(_)) => Ok(None),
                answer => answer,
            }
        });
        let fields = answer.await?.unwrap_or_default();
        Ok(BatteryProbe::from_fields(&fields))
    }
}

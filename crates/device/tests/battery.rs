//! The first look at the battery, which the interface does not use yet.

#![allow(clippy::unwrap_used)]

mod common;

use common::{FakeUsb, dict, phone_id, text, whole};
use griddo_core::device::{DeviceError, DeviceGateway};
use griddo_device::BatteryProbe;
use plist::Value;
use pretty_assertions::assert_eq;

#[tokio::test]
async fn it_takes_only_what_makes_sense_in_its_unit() {
    let usb = FakeUsb::with(|phone| {
        phone.battery = Some(dict([
            ("CycleCount", whole(412)),
            ("DesignCapacity", whole(3_582)),
            // A percentage where a capacity should be.
            ("NominalChargeCapacity", whole(100)),
            ("AppleRawMaxCapacity", whole(3_260)),
            ("Temperature", whole(3_180)),
            ("IsCharging", Value::Boolean(true)),
            ("Serial", text("NOT-FOR-ANYBODY")),
        ]));
    })
    .await;
    let probe = usb.gateway().probe_battery(&phone_id()).await.unwrap();
    let expected = BatteryProbe {
        cycles: Some(412),
        design_capacity: Some(3_582),
        full_capacity: Some(3_260),
        temperature: Some(3_180),
        is_charging: Some(true),
    };
    assert_eq!(probe, expected);
    assert_eq!(usb.count("IORegistry"), 1);
}

#[tokio::test]
async fn an_iphone_that_does_not_tell_says_nothing() {
    let usb = FakeUsb::start().await;
    let probe = usb.gateway().probe_battery(&phone_id()).await.unwrap();
    assert_eq!(probe, BatteryProbe::default());
}

#[tokio::test]
async fn silence_does_not_last_forever_and_leaves_the_rest_alone() {
    let usb = FakeUsb::with(|phone| phone.ignores = vec!["IORegistry"]).await;
    let gateway = usb.gateway();
    let probe = gateway.probe_battery(&phone_id()).await;
    assert!(matches!(probe, Err(DeviceError::TimedOut(_))));
    let session = gateway.connect(&phone_id()).await.unwrap();
    assert_eq!(session.condition().await.unwrap().battery_percent, Some(82));
    // Nobody made sure yet of what the numbers mean, so the interface gets none.
    assert_eq!(session.diagnostics().await.unwrap(), None);
}

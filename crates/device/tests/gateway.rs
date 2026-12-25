//! Finding an iPhone and earning its trust.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::{ANOTHER_UDID, FakeUsb, TrustAnswer, UDID, phone_id, quick_config};
use griddo_core::device::{
    Connection, DetectedDevice, DeviceError, DeviceGateway, DeviceId, Readiness,
};
use griddo_device::{UsbConfig, UsbGateway};
use pretty_assertions::assert_eq;

fn found(connection: Connection, readiness: Readiness) -> DetectedDevice {
    DetectedDevice {
        id: phone_id(),
        connection,
        readiness,
        name: Some("iPhone de Teste".into()),
    }
}

#[tokio::test]
async fn says_when_the_usb_service_is_missing() {
    // Nothing listens here once the listener is gone.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let gateway = UsbGateway::new(UsbConfig {
        address: Some(address),
        ..quick_config()
    });

    let error = gateway.devices().await.unwrap_err();

    assert_eq!(error.code(), "device.serviceUnavailable");
}

#[tokio::test]
async fn finds_nothing_when_no_iphone_is_connected() {
    let usb = FakeUsb::with(|phone| phone.connections.clear()).await;

    assert_eq!(usb.gateway().devices().await, Ok(vec![]));
}

#[tokio::test]
async fn finds_a_trusted_iphone_ready_to_use() {
    let usb = FakeUsb::start().await;

    let devices = usb.gateway().devices().await.unwrap();

    assert_eq!(devices, [found(Connection::Usb, Readiness::Ready)]);
}

#[tokio::test]
async fn shows_once_an_iphone_seen_by_wifi_and_by_cable() {
    let usb = FakeUsb::with(|phone| phone.connections = vec!["Network", "USB"]).await;

    let devices = usb.gateway().devices().await.unwrap();

    assert_eq!(devices, [found(Connection::Usb, Readiness::Ready)]);
}

#[tokio::test]
async fn finds_an_iphone_that_is_only_on_wifi() {
    let usb = FakeUsb::with(|phone| phone.connections = vec!["Network"]).await;

    let devices = usb.gateway().devices().await.unwrap();

    assert_eq!(devices, [found(Connection::Network, Readiness::Ready)]);
}

#[tokio::test]
async fn says_when_the_iphone_is_locked() {
    let usb = FakeUsb::with(|phone| phone.locked = true).await;

    let devices = usb.gateway().devices().await.unwrap();

    assert_eq!(devices, [found(Connection::Usb, Readiness::Locked)]);
}

#[tokio::test]
async fn listing_never_makes_the_iphone_ask_for_trust() {
    let usb = FakeUsb::with(|phone| phone.has_record = false).await;

    let devices = usb.gateway().devices().await.unwrap();

    assert_eq!(devices, [found(Connection::Usb, Readiness::NeedsTrust)]);
    assert_eq!(usb.count("Pair"), 0);
}

#[tokio::test]
async fn needs_trust_again_when_the_iphone_forgot_this_computer() {
    let usb = FakeUsb::with(|phone| phone.trusted_hosts.clear()).await;

    let devices = usb.gateway().devices().await.unwrap();

    assert_eq!(devices, [found(Connection::Usb, Readiness::NeedsTrust)]);
    assert_eq!(usb.count("Pair"), 0);
}

#[tokio::test]
async fn an_iphone_that_does_not_answer_still_shows_up_soon() {
    let usb = FakeUsb::with(|phone| phone.ignores = vec!["GetValue"]).await;
    let start = Instant::now();

    let devices = usb.gateway().devices().await.unwrap();

    // Unlocking is what wakes up an iPhone that does not answer.
    assert_eq!(devices[0].readiness, Readiness::Locked);
    assert_eq!(devices[0].name, None);
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[tokio::test]
async fn an_iphone_that_stops_answering_keeps_its_name() {
    let usb = FakeUsb::with(|phone| phone.ignores = vec!["StartSession"]).await;

    let devices = usb.gateway().devices().await.unwrap();

    assert_eq!(devices, [found(Connection::Usb, Readiness::Locked)]);
}

#[tokio::test]
async fn leaves_out_an_iphone_unplugged_while_it_was_answering() {
    let usb = FakeUsb::with(|phone| phone.hangs_up_on = vec!["GetValue"]).await;

    assert_eq!(usb.gateway().devices().await, Ok(vec![]));
}

#[tokio::test]
async fn connecting_tells_the_reason_that_listing_cannot_show() {
    let usb = FakeUsb::with(|phone| phone.refuses_session = Some("SessionRefusedByTest")).await;
    let gateway = usb.gateway();

    let devices = gateway.devices().await.unwrap();
    let error = gateway.connect(&phone_id()).await.unwrap_err();

    assert_eq!(devices, [found(Connection::Usb, Readiness::Ready)]);
    assert_eq!(error, DeviceError::Refused("SessionRefusedByTest".into()));
}

#[tokio::test]
async fn connects_to_an_iphone_that_trusts_this_computer() {
    let usb = FakeUsb::start().await;

    let session = usb.gateway().connect(&phone_id()).await.unwrap();

    assert_eq!(session.info().await.unwrap().name, "iPhone de Teste");
    assert_eq!(usb.count("Pair"), 0);
}

#[tokio::test]
async fn connects_when_the_usb_service_leaves_out_the_hyphen_of_the_identifier() {
    let listed_as = UDID.replace('-', "");
    let usb = FakeUsb::with(|phone| phone.listed_as = listed_as.clone()).await;

    let session = usb.gateway().connect(&DeviceId::new(listed_as)).await;

    let info = session.unwrap().info().await.unwrap();
    assert_eq!(info.name, "iPhone de Teste");
}

#[tokio::test]
async fn connecting_makes_the_iphone_ask_for_trust() {
    let usb = FakeUsb::with(|phone| phone.has_record = false).await;

    let error = usb.gateway().connect(&phone_id()).await.unwrap_err();

    assert_eq!(error, DeviceError::NeedsTrust);
    assert_eq!(usb.count("Pair"), 1);
    assert_eq!(usb.count("SavePairRecord"), 0);
}

#[tokio::test]
async fn connects_after_the_person_taps_trust() {
    let usb = FakeUsb::with(|phone| phone.has_record = false).await;
    let gateway = usb.gateway();
    gateway.connect(&phone_id()).await.unwrap_err();
    usb.phone().trust_answer = TrustAnswer::Accepted;

    let session = gateway.connect(&phone_id()).await.unwrap();

    assert_eq!(session.info().await.unwrap().name, "iPhone de Teste");
    assert_eq!(usb.count("SavePairRecord"), 1);
}

#[tokio::test]
async fn asks_for_trust_again_when_the_iphone_forgot_this_computer() {
    let usb = FakeUsb::with(|phone| phone.trusted_hosts.clear()).await;

    let error = usb.gateway().connect(&phone_id()).await.unwrap_err();

    assert_eq!(error, DeviceError::NeedsTrust);
    assert_eq!(usb.count("Pair"), 1);
}

#[tokio::test]
async fn replaces_the_keys_that_the_iphone_forgot() {
    let usb = FakeUsb::with(|phone| {
        phone.trusted_hosts.clear();
        phone.trust_answer = TrustAnswer::Accepted;
    })
    .await;
    let gateway = usb.gateway();

    gateway.connect(&phone_id()).await.unwrap();
    gateway.connect(&phone_id()).await.unwrap();

    assert_eq!((usb.count("Pair"), usb.count("SavePairRecord")), (1, 1));
}

#[tokio::test]
async fn keeps_the_old_keys_when_the_new_ones_do_not_work() {
    let usb = FakeUsb::with(|phone| {
        phone.trusted_hosts.clear();
        phone.trust_answer = TrustAnswer::Accepted;
        phone.forgets_new_keys = true;
    })
    .await;

    let result = usb.gateway().connect(&phone_id()).await;

    assert!(result.is_err());
    assert_eq!((usb.count("Pair"), usb.count("SavePairRecord")), (1, 0));
}

#[tokio::test]
async fn never_keeps_the_keys_of_one_iphone_as_if_they_were_of_another() {
    let usb = FakeUsb::with(|phone| {
        phone.udid = ANOTHER_UDID.into();
        phone.has_record = false;
        phone.trust_answer = TrustAnswer::Accepted;
    })
    .await;

    let error = usb.gateway().connect(&phone_id()).await.unwrap_err();

    assert_eq!(error, DeviceError::Disconnected);
    assert_eq!(usb.count("SavePairRecord"), 0);
}

#[tokio::test]
async fn says_when_the_person_refuses_to_trust() {
    let usb = FakeUsb::with(|phone| {
        phone.has_record = false;
        phone.trust_answer = TrustAnswer::Refused;
    })
    .await;

    let error = usb.gateway().connect(&phone_id()).await.unwrap_err();

    assert_eq!(error, DeviceError::TrustDenied);
}

#[tokio::test]
async fn says_when_the_question_waits_for_the_screen_to_unlock() {
    let usb = FakeUsb::with(|phone| {
        phone.has_record = false;
        phone.trust_answer = TrustAnswer::Locked;
    })
    .await;

    let error = usb.gateway().connect(&phone_id()).await.unwrap_err();

    assert_eq!(error, DeviceError::Locked);
}

#[tokio::test]
async fn says_when_the_chosen_iphone_is_gone() {
    let usb = FakeUsb::start().await;

    let error = usb
        .gateway()
        .connect(&DeviceId::new("00000000-0000000000000000"))
        .await
        .unwrap_err();

    assert_eq!(error, DeviceError::Disconnected);
}

#[tokio::test]
async fn a_log_never_shows_the_whole_identifier_of_the_iphone() {
    let usb = FakeUsb::start().await;
    let gateway = usb.gateway();
    let session = gateway.connect(&phone_id()).await.unwrap();

    let logged = format!("{gateway:?} {session:?}");

    assert!(!logged.contains(UDID), "{logged}");
}

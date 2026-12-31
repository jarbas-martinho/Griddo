//! How the open iPhone is, as the interface asks for it.

#![allow(clippy::unwrap_used)]

mod common;

use std::{sync::Arc, time::Duration};

use common::Desk;
use griddo_core::{
    device::{Condition, DeviceId},
    health::{AppChange, AppPresence},
};
use griddo_service::{DataReading, Event, HealthView, Service, Told};
use griddo_simulator::{Fault, SimulatedIphone};
use pretty_assertions::assert_eq;

const CHAT: &str = "net.whatsapp.WhatsApp";
const MUSIC: &str = "com.spotify.client";
const MEGABYTE: u64 = 1_000_000;

fn two_iphones() -> [Arc<SimulatedIphone>; 2] {
    ["FIRST", "SECOND"].map(|id| {
        let iphone = SimulatedIphone::demo(Duration::ZERO);
        iphone.on_a_cable(id, "iPhone de teste").into_shared()
    })
}

async fn connect(service: &Service, id: &str) {
    service.connect(DeviceId::new(id)).await.unwrap();
}

async fn keep_history(service: &Service, keep: bool) {
    let mut settings = service.settings().await.unwrap();
    settings.health.keep_history = keep;
    service.save_settings(settings).await.unwrap();
}

fn change<'a>(view: &'a HealthView, bundle_id: &str) -> &'a AppChange {
    let mut apps = view.growth.as_ref().unwrap().apps.iter();
    apps.find(|app| app.bundle_id == bundle_id).unwrap()
}

fn reading(view: &HealthView, bundle_id: &str) -> DataReading {
    let mut apps = view.apps.iter();
    apps.find(|app| app.bundle_id == bundle_id).unwrap().reading
}

#[tokio::test]
async fn what_grew_is_compared_with_the_last_time_on_the_same_iphone() {
    let iphones = two_iphones();
    let desk = Desk::with(iphones.clone());
    let service = &desk.service;
    connect(service, "FIRST").await;
    let first = service.measure_health().await.unwrap();
    assert!(first.complete && first.growth.is_none());

    iphones[0].set_sizes(CHAT, Some(132 * MEGABYTE), Some(8_040 * MEGABYTE));
    let second = service.measure_health().await.unwrap();
    let chat = change(&second, CHAT);
    assert_eq!(chat.data, Some(1_200_000_000));
    assert_eq!(chat.app, Some(-80_000_000));
    assert_eq!(change(&second, MUSIC).data, Some(0));

    // The other one has the same apps and was never measured.
    connect(service, "SECOND").await;
    assert_eq!(service.health().await.unwrap(), None);
    assert!(service.measure_health().await.unwrap().growth.is_none());
    connect(service, "FIRST").await;
    let third = service.measure_health().await.unwrap();
    assert_eq!(change(&third, CHAT).data, Some(0));
}

#[tokio::test]
async fn a_part_of_a_measurement_is_no_base_for_the_next() {
    let [iphone, _] = two_iphones();
    let desk = Desk::with([iphone.clone()]);
    let service = &desk.service;
    connect(service, "FIRST").await;
    service.measure_health().await.unwrap();

    iphone.add_fault(Fault::MeasuresLate(CHAT.into()));
    iphone.set_sizes(MUSIC, Some(197 * MEGABYTE), Some(4_110 * MEGABYTE));
    let part = service.measure_health().await.unwrap();
    assert!(!part.complete);
    assert_eq!(part.stopped_by, None);
    assert_eq!(reading(&part, CHAT), DataReading::Failed);
    assert_eq!(change(&part, CHAT).data, None);

    iphone.clear_faults();
    iphone.set_sizes(CHAT, Some(212 * MEGABYTE), None);
    let whole = service.measure_health().await.unwrap();
    assert!(whole.complete);
    // Still a whole gigabyte, since the last time does not count.
    assert_eq!(change(&whole, MUSIC).data, Some(1_000_000_000));
    assert_eq!(reading(&whole, CHAT), DataReading::NotTold);
    assert_eq!(change(&whole, CHAT).data, None);
}

#[tokio::test]
async fn silence_and_failure_are_not_the_same() {
    let [iphone, _] = two_iphones();
    let desk = Desk::with([iphone.clone()]);
    let service = &desk.service;
    connect(service, "FIRST").await;
    let all = service.measure_health().await.unwrap();
    let Told::Answer { value } = all.diagnostics else {
        panic!("the simulated one tells everything");
    };
    assert_eq!(
        (value.capacity_percent, value.cycles),
        (Some(91), Some(412))
    );

    iphone.set_diagnostics(None);
    let condition = Condition {
        battery_percent: Some(50),
        total_bytes: None,
        free_bytes: Some(7),
    };
    iphone.set_condition(condition);
    let some = service.measure_health().await.unwrap();
    assert_eq!(some.diagnostics, Told::NotValidated);
    assert_eq!(some.condition, Told::Answer { value: condition });

    iphone.add_fault(Fault::HidesCondition);
    let none = service.measure_health().await.unwrap();
    let code = "device.timedOut".to_owned();
    assert_eq!(none.condition, Told::Failed { code });
    assert!(!none.complete && !none.apps.is_empty());
}

#[tokio::test]
async fn without_a_yes_nothing_stays_on_the_computer() {
    let desk = Desk::with(two_iphones());
    connect(&desk.service, "FIRST").await;
    desk.service.measure_health().await.unwrap();
    assert!(!desk.folder.path().join("health").exists());
    let restarted = desk.restarted();
    connect(&restarted, "FIRST").await;
    assert!(restarted.measure_health().await.unwrap().growth.is_none());
}

#[tokio::test]
async fn with_a_yes_it_stays_until_it_is_erased() {
    let desk = Desk::with(two_iphones());
    connect(&desk.service, "FIRST").await;
    desk.service.measure_health().await.unwrap();
    // What was already measured is kept from the moment of the yes.
    keep_history(&desk.service, true).await;
    let service = desk.restarted();
    connect(&service, "FIRST").await;
    let view = service.measure_health().await.unwrap();
    assert_eq!(change(&view, CHAT).presence, AppPresence::Stayed);
    let history = service.health_history().await.unwrap();
    assert_eq!((history.space.len(), history.kept.len()), (2, 1));

    let this = history.this.unwrap();
    let after = service.forget_health(this.clone()).await.unwrap();
    assert_eq!((after.space.len(), after.kept.len()), (0, 0));
    let again = service.forget_health(this).await;
    assert_eq!(again.unwrap_err().code, "health.unknown");
    assert!(service.measure_health().await.unwrap().growth.is_none());
}

#[tokio::test]
async fn it_tells_what_it_has_while_it_goes_and_stops_when_asked() {
    let desk = Desk::with(two_iphones());
    connect(&desk.service, "FIRST").await;
    desk.iphone.set_delay(Duration::from_millis(30));
    let mut events = desk.service.events();
    let service = Arc::clone(&desk.service);
    let measuring = tokio::spawn(async move { service.measure_health().await });
    let first = loop {
        if let Event::Health { view } = events.recv().await.unwrap() {
            break view;
        }
    };
    assert_eq!(first.measured, 0);
    assert!(
        first
            .apps
            .iter()
            .all(|app| app.reading == DataReading::Waiting)
    );
    desk.service.stop_health().await.unwrap();
    let view = measuring.await.unwrap().unwrap();
    assert_eq!(view.stopped_by.as_deref(), Some("health.stopped"));
    assert!(!view.complete && view.measured < view.apps.len());
}

#[tokio::test]
async fn the_demonstration_has_other_days_to_compare() {
    let desk = Desk::new();
    desk.service.start_demo().await.unwrap();
    let view = desk.service.measure_health().await.unwrap();
    let growth = view.growth.unwrap();
    assert_eq!(growth.apps[0].bundle_id, CHAT);
    assert_eq!(growth.apps[0].data, Some(1_200_000_000));
    assert!(desk.service.health_history().await.unwrap().space.len() > 5);
    keep_history(&desk.service, true).await;
    let history = desk.service.health_history().await.unwrap();
    assert_eq!(history.kept, []);
}

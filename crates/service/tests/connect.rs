//! Finding, opening and reading an iPhone.

#![allow(clippy::unwrap_used)]

mod common;

use common::{Desk, app, demo_id, move_to_last_screen, screens_of, without};
use griddo_core::{
    backup::BackupReason,
    device::{Connection, DeviceId, Readiness},
    item::ItemKind,
};
use griddo_simulator::SimulatedIphone;
use pretty_assertions::assert_eq;

const CHESS: &str = "com.example.xadrezmestre";
const FLASHLIGHT: &str = "com.example.lanternapro";
const WAZE: &str = "com.waze.iphone";

#[tokio::test]
async fn lists_the_iphones_on_the_cable() {
    let desk = Desk::new();

    let devices = desk.service.devices().await.unwrap();

    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].id, demo_id());
    assert_eq!(devices[0].readiness, Readiness::Ready);
}

#[tokio::test]
async fn opening_an_iphone_shows_its_screens() {
    let desk = Desk::new();

    let home = desk.connect().await;

    assert_eq!(home.device.name, "iPhone de demonstração");
    assert_eq!(home.draft.layout.pages.len(), 5);
    assert!(!home.draft.changed && !home.draft.can_undo && !home.draft.can_redo);
    assert_eq!(home.draft.problems, []);
    let item = |id| home.items.iter().find(|item| item.id == id).unwrap();
    let farm = item(app("com.example.fazendafeliz"));
    assert_eq!(farm.name, "Fazenda Feliz");
    assert!(farm.kind == ItemKind::App && farm.offloaded);
    assert_eq!(farm.icon.as_deref(), Some("com.example.fazendafeliz"));
    let mut widgets = home.items.iter().filter(|item| item.kind.is_widget());
    let weather = widgets.find(|item| item.name == "Tempo").unwrap();
    assert_eq!(weather.icon, None);
}

#[tokio::test]
async fn opening_an_iphone_makes_a_copy_of_the_screens_once() {
    let desk = Desk::new();

    let first = desk.connect().await.copy.unwrap();
    let second = desk.connect().await.copy.unwrap();

    assert_eq!(first.reason, BackupReason::Opened);
    assert_eq!(second.id, first.id);
    assert_eq!(desk.service.backups().await.unwrap().backups, [first]);
}

#[tokio::test]
async fn an_iphone_that_is_not_ready_says_what_to_do() {
    let desk = Desk::new();
    desk.iphone.set_readiness(Readiness::NeedsTrust);

    let failure = desk.service.connect(demo_id()).await.unwrap_err();

    assert_eq!(failure.code, "device.needsTrust");
}

#[tokio::test]
async fn nothing_can_be_done_before_an_iphone_is_open() {
    let desk = Desk::new();

    let before = desk.service.undo().await.unwrap_err();
    desk.connect().await;
    desk.service.disconnect().await.unwrap();
    let after = desk.service.undo().await.unwrap_err();

    assert_eq!(before.code, "service.noIphone");
    assert_eq!(after, before);
}

#[tokio::test]
async fn reading_again_keeps_the_draft_and_brings_what_changed() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    desk.service.edit(edit).await.unwrap();
    desk.iphone.set_screens(without(&desk.iphone, FLASHLIGHT));

    let home = desk.service.refresh().await.unwrap();

    assert!(home.draft.changed);
    assert_eq!(screens_of(&home.draft.layout, WAZE), [4]);
    assert!(home.items.iter().all(|item| item.id != app(FLASHLIGHT)));
    let draft = desk.service.undo().await.unwrap();
    assert_eq!(screens_of(&draft.layout, WAZE), [0]);
    assert!(!draft.changed);
}

#[tokio::test]
async fn a_draft_survives_a_pulled_cable() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    let draft = desk.service.edit(edit).await.unwrap();

    desk.iphone.set_connected(false);
    let failure = desk.service.refresh().await.unwrap_err();
    assert_eq!(failure.code, "device.disconnected");
    desk.iphone.set_connected(true);
    let home = desk.connect().await;

    assert_eq!(home.draft.layout, draft.layout);
    assert!(home.draft.changed);
}

#[tokio::test]
async fn another_iphone_starts_with_its_own_screens() {
    let demo = SimulatedIphone::demo(std::time::Duration::ZERO).into_shared();
    let other = SimulatedIphone::with_screens(without(&demo, CHESS)).into_shared();
    let desk = Desk::with([demo, other]);
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    desk.service.edit(edit).await.unwrap();

    let other = desk.service.connect(DeviceId::new("SIMULATED-0000")).await;

    assert!(!other.unwrap().draft.changed);
}

#[tokio::test(start_paused = true)]
async fn the_demonstration_needs_no_cable() {
    let desk = Desk::new();
    desk.iphone.set_connected(false);

    let home = desk.service.start_demo().await.unwrap();

    assert_eq!(home.device.connection, Connection::Simulated);
    let apps = desk.service.cleanup().await.unwrap();
    assert!(apps.iter().any(|app| app.last_use.is_some()));
}

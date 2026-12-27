//! Finding, opening and reading an iPhone.

#![allow(clippy::unwrap_used)]

mod common;

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use common::{Desk, app, demo_id, move_to_last_screen, screens_of, without};
use griddo_core::{
    backup::BackupReason,
    device::{
        Connection, DetectedDevice, DeviceError, DeviceGateway, DeviceId, DeviceSession, Readiness,
    },
    item::ItemKind,
};
use griddo_service::{Computer, ICloud, MemoryVault, Service, Settings, Theme};
use griddo_simulator::{SimulatedGateway, SimulatedIphone};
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

/// One way to the iPhones takes care of one change at a time, so there cannot be two of them.
#[tokio::test]
async fn keeps_one_way_to_the_iphones_while_its_settings_are_the_same() {
    let folder = tempfile::tempdir().unwrap();
    let iphone = SimulatedIphone::demo(Duration::ZERO).into_shared();
    let gateway = Arc::new(SimulatedGateway::new([iphone]));
    let made = Arc::new(Mutex::new(Vec::new()));
    let seen = made.clone();
    let service = Service::new(Computer {
        folder: folder.path().to_owned(),
        cable: Box::new(move |settings| {
            seen.lock().unwrap().push(settings.address.clone());
            gateway.clone()
        }),
        vault: Arc::new(MemoryVault::default()),
        address_books: Arc::new(ICloud),
    });

    service.devices().await.unwrap();
    service.connect(demo_id()).await.unwrap();
    let mut settings = Settings {
        theme: Theme::Dark,
        ..Settings::default()
    };
    service.save_settings(settings.clone()).await.unwrap();
    service.devices().await.unwrap();
    assert_eq!(*made.lock().unwrap(), [""]);

    settings.cable.address = "127.0.0.1:27015".into();
    service.save_settings(settings).await.unwrap();
    service.devices().await.unwrap();
    service.connect(demo_id()).await.unwrap();
    assert_eq!(*made.lock().unwrap(), ["", "127.0.0.1:27015"]);
}

#[tokio::test]
async fn opening_an_iphone_shows_its_screens() {
    let desk = Desk::new();

    let home = desk.connect().await;

    assert_eq!(home.device.name, "iPhone Demo");
    assert_eq!(home.draft.layout.pages.len(), 5);
    assert!(!home.draft.changed && !home.draft.can_undo && !home.draft.can_redo);
    assert_eq!(home.now.layout, home.draft.layout);
    assert_eq!(home.now.cells, home.draft.cells);
    let mut library: Vec<&str> = home.library.iter().map(|app| app.name.as_str()).collect();
    library.sort_unstable();
    let expected = ["Clube de Vinhos", "Loja de Sapatos", "Quiz da Firma"];
    assert_eq!(library, expected);
    let item = |id| home.items.iter().find(|item| item.id == id).unwrap();
    let farm = item(app("com.example.fazendafeliz"));
    assert_eq!(farm.name, "Fazenda Feliz");
    assert!(farm.kind == ItemKind::App && farm.offloaded);
    assert_eq!(farm.icon.as_deref(), Some("com.example.fazendafeliz"));
    let mut widgets = home.items.iter().filter(|item| item.kind.is_widget());
    let weather = widgets.find(|item| item.name == "Tempo").unwrap();
    assert_eq!(weather.icon.as_deref(), Some("com.apple.weather"));
}

#[tokio::test]
async fn tells_the_battery_and_the_storage_of_the_open_iphone() {
    let desk = Desk::new();

    let before = desk.service.condition().await.unwrap_err();
    desk.connect().await;
    let condition = desk.service.condition().await.unwrap();

    assert_eq!(before.code, "service.noIphone");
    assert_eq!(condition, desk.iphone.condition().await.unwrap());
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
    desk.service.edit(edit, false).await.unwrap();
    desk.iphone.set_screens(without(&desk.iphone, FLASHLIGHT));

    let home = desk.service.refresh().await.unwrap();

    assert!(home.draft.changed);
    assert_eq!(screens_of(&home.draft.layout, WAZE), [4]);
    assert_eq!(screens_of(&home.now.layout, WAZE), [0]);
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
    let draft = desk.service.edit(edit, false).await.unwrap();

    desk.iphone.set_connected(false);
    let failure = desk.service.refresh().await.unwrap_err();
    assert_eq!(failure.code, "device.disconnected");
    desk.iphone.set_connected(true);
    let home = desk.connect().await;

    assert_eq!(home.draft.layout, draft.layout);
    assert!(home.draft.changed);
}

#[tokio::test]
async fn the_connection_goes_on_after_the_cable_goes_out_and_comes_back() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    let draft = desk.service.edit(edit, false).await.unwrap();

    desk.plug_again();
    let icon = desk.service.icon(WAZE.into()).await;
    desk.plug_again();
    let battery = desk.service.condition().await;
    desk.plug_again();
    let home = desk.service.refresh().await.unwrap();

    assert!(icon.is_ok() && battery.is_ok());
    assert_eq!(home.draft.layout, draft.layout);
}

/// Counts the connections that it opens.
#[derive(Debug)]
struct Counting {
    cable: SimulatedGateway,
    opened: AtomicU32,
}

#[async_trait]
impl DeviceGateway for Counting {
    async fn devices(&self) -> Result<Vec<DetectedDevice>, DeviceError> {
        self.cable.devices().await
    }

    async fn connect(&self, id: &DeviceId) -> Result<Arc<dyn DeviceSession>, DeviceError> {
        self.opened.fetch_add(1, Ordering::Relaxed);
        self.cable.connect(id).await
    }
}

#[tokio::test(start_paused = true)]
async fn one_new_connection_is_enough_for_all_that_were_waiting() {
    let iphone = SimulatedIphone::demo(Duration::from_millis(60)).into_shared();
    let gateway = Arc::new(Counting {
        cable: SimulatedGateway::new([iphone.clone()]),
        opened: AtomicU32::new(0),
    });
    let folder = tempfile::tempdir().unwrap();
    let cable = gateway.clone();
    let service = Service::new(Computer {
        folder: folder.path().to_owned(),
        cable: Box::new(move |_| cable.clone()),
        vault: Arc::new(MemoryVault::default()),
        address_books: Arc::new(ICloud),
    });
    service.connect(demo_id()).await.unwrap();
    iphone.set_connected(false);
    iphone.set_connected(true);

    let icon = || service.icon(WAZE.into());
    let icons = tokio::join!(icon(), icon(), icon());

    assert!(icons.0.is_ok() && icons.1.is_ok() && icons.2.is_ok());
    assert_eq!(gateway.opened.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn the_open_iphone_follows_the_new_settings_of_the_cable() {
    let iphone = SimulatedIphone::demo(Duration::ZERO).into_shared();
    let made = Arc::new(Mutex::new(Vec::new()));
    let folder = tempfile::tempdir().unwrap();
    let service = Service::new(Computer {
        folder: folder.path().to_owned(),
        cable: Box::new({
            let made = made.clone();
            move |_| {
                let gateway = Arc::new(Counting {
                    cable: SimulatedGateway::new([iphone.clone()]),
                    opened: AtomicU32::new(0),
                });
                made.lock().unwrap().push(gateway.clone());
                gateway
            }
        }),
        vault: Arc::new(MemoryVault::default()),
        address_books: Arc::new(ICloud),
    });
    let home = service.connect(demo_id()).await.unwrap();
    let edit = move_to_last_screen(&home, WAZE);
    let draft = service.edit(edit, false).await.unwrap();

    let mut settings = Settings::default();
    settings.cable.request_seconds += 1;
    service.save_settings(settings).await.unwrap();
    service.condition().await.unwrap();
    let home = service.refresh().await.unwrap();

    assert_eq!(home.draft.layout, draft.layout);
    let made = made.lock().unwrap();
    let opened = made.iter().map(|way| way.opened.load(Ordering::Relaxed));
    assert_eq!(opened.collect::<Vec<_>>(), [1, 1]);
}

#[tokio::test]
async fn another_iphone_starts_with_its_own_screens() {
    let demo = SimulatedIphone::demo(Duration::ZERO).into_shared();
    let other = SimulatedIphone::with_screens(without(&demo, CHESS)).into_shared();
    let desk = Desk::with([demo, other]);
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    desk.service.edit(edit, false).await.unwrap();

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

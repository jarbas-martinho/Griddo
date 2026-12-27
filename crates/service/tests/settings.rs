//! What the person chose, from one day to the next.

#![allow(clippy::unwrap_used)]

mod common;

use std::{
    fs,
    sync::{Arc, Mutex},
    time::Duration,
};

use common::{Desk, demo_id, move_to_last_screen};
use griddo_core::{cleanup::CleanupPolicy, topics::Language, write::Patience};
use griddo_device::UsbConfig;
use griddo_service::{
    CableSettings, Computer, ICloud, MemoryVault, PictureSettings, Service, Settings, Theme,
};
use griddo_simulator::{SimulatedGateway, SimulatedIphone};
use pretty_assertions::assert_eq;

#[tokio::test]
async fn settings_are_still_there_when_the_app_opens_again() {
    let desk = Desk::new();
    let settings = Settings {
        language: Some(Language::PtBr),
        theme: Theme::Dark,
        reduce_motion: true,
        cleanup: CleanupPolicy {
            unused_days: 60,
            offloaded: false,
        },
        ..Settings::default()
    };

    let saved = desk.service.save_settings(settings.clone()).await.unwrap();

    assert_eq!(saved, settings);
    assert_eq!(desk.restarted().settings().await.unwrap(), settings);
}

#[tokio::test]
async fn a_damaged_file_gives_the_usual_settings_and_is_kept_aside() {
    let desk = Desk::new();
    let file = desk.folder.path().join("settings.json");
    fs::write(&file, "{ \"theme\": ").unwrap();

    let service = desk.restarted();

    assert_eq!(service.settings().await.unwrap(), Settings::default());
    let kept = fs::read_to_string(desk.folder.path().join("settings.damaged.json"));
    assert_eq!(kept.unwrap(), "{ \"theme\": ");
}

/// A computer where the file with a word that protects could not be read when the app opened, and can
/// be read again after that.
async fn after_an_unread_file() -> (Desk, Service, String) {
    let desk = Desk::new();
    let mut settings = Settings::default();
    settings.protections.words.push("wine".into());
    desk.service.save_settings(settings).await.unwrap();
    let (service, content) = restarted_without_reading(&desk);
    (desk, service, content)
}

/// The app opened again while its file could not be read, and what the file had.
fn restarted_without_reading(desk: &Desk) -> (Service, String) {
    let file = desk.folder.path().join("settings.json");
    let content = fs::read_to_string(&file).unwrap();
    // A folder with that name is there and cannot be read, whoever runs the test.
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    let service = desk.restarted();
    fs::remove_dir(&file).unwrap();
    fs::write(&file, &content).unwrap();
    (service, content)
}

#[tokio::test]
async fn a_file_that_could_not_be_read_is_kept_aside_before_the_first_save() {
    let (desk, service, content) = after_an_unread_file().await;
    let kept = || fs::read_to_string(desk.folder.path().join("settings.unread.json"));

    assert_eq!(service.settings().await.unwrap(), Settings::default());
    for theme in [Theme::Dark, Theme::Light] {
        let settings = Settings {
            theme,
            ..Settings::default()
        };
        service.save_settings(settings.clone()).await.unwrap();

        assert_eq!(kept().unwrap(), content);
        assert_eq!(desk.restarted().settings().await.unwrap(), settings);
    }
}

#[tokio::test]
async fn a_file_that_was_kept_aside_stays_when_it_happens_again() {
    let (desk, service, first) = after_an_unread_file().await;
    let kept = |name| fs::read_to_string(desk.folder.path().join(name)).unwrap();
    service.save_settings(Settings::default()).await.unwrap();
    let (service, second) = restarted_without_reading(&desk);

    service.save_settings(Settings::default()).await.unwrap();

    assert_eq!(kept("settings.unread.json"), first);
    assert_eq!(kept("settings.unread-2.json"), second);

    for content in ["{", "[", "("] {
        fs::write(desk.folder.path().join("settings.json"), content).unwrap();
        desk.restarted();
    }
    assert_eq!(kept("settings.damaged.json"), "{");
    assert_eq!(kept("settings.damaged-2.json"), "[");
    assert_eq!(kept("settings.damaged-3.json"), "(");
}

#[tokio::test]
async fn nothing_takes_the_place_of_a_file_that_was_not_read_and_cannot_be_kept() {
    let (desk, service, content) = after_an_unread_file().await;
    let in_the_way = desk.folder.path().join("settings.unread.json/something");
    fs::create_dir_all(in_the_way).unwrap();

    let failure = service.save_settings(Settings::default()).await;

    assert_eq!(failure.unwrap_err().code, "settings.notSaved");
    let file = desk.folder.path().join("settings.json");
    assert_eq!(fs::read_to_string(file).unwrap(), content);
}

#[tokio::test]
async fn tells_when_the_file_could_not_be_used() {
    let lost = async |service: &Service| service.about().await.unwrap().settings_lost;
    let desk = Desk::new();
    assert!(!lost(&desk.service).await);
    let settings = Settings::default();
    desk.service.save_settings(settings).await.unwrap();
    assert!(!lost(&desk.restarted()).await);

    fs::write(desk.folder.path().join("settings.json"), "{").unwrap();
    assert!(lost(&desk.restarted()).await);

    let (_desk, service, _) = after_an_unread_file().await;
    assert!(lost(&service).await);
}

#[cfg(unix)]
#[tokio::test]
async fn only_the_owner_can_read_the_settings() {
    use std::os::unix::fs::PermissionsExt;

    let desk = Desk::new();
    let folder = desk.folder.path().join("griddo");
    let iphone = [desk.iphone.clone()];
    let service = common::service(&folder, desk.vault.clone(), iphone);
    let mode = |path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    service.save_settings(Settings::default()).await.unwrap();

    assert_eq!(mode(folder.join("settings.json")), 0o600);
    assert_eq!(mode(folder), 0o700);
}

#[tokio::test]
async fn a_file_of_an_older_version_keeps_what_it_has() {
    let desk = Desk::new();
    let file = desk.folder.path().join("settings.json");
    let older = r#"{ "theme": "dark", "cleanup": { "unusedDays": 7 }, "gone": 1 }"#;
    fs::write(&file, older).unwrap();

    let settings = desk.restarted().settings().await.unwrap();

    assert_eq!(settings.theme, Theme::Dark);
    assert_eq!(settings.cleanup.unused_days, 7);
    assert!(settings.cleanup.offloaded);
}

#[tokio::test]
async fn values_that_would_hang_the_app_are_brought_back() {
    let desk = Desk::new();
    let settings = Settings {
        patience: Patience {
            reads: 0,
            wait_ms: u64::MAX,
        },
        pictures: PictureSettings {
            look_seconds: 0,
            ..PictureSettings::default()
        },
        ..Settings::default()
    };

    let saved = desk.service.save_settings(settings).await.unwrap();

    assert_eq!(saved.patience.reads, 2);
    assert_eq!(saved.patience.wait_ms, 10_000);
    assert_eq!(saved.pictures.look_seconds, 1);
}

#[tokio::test]
async fn refuses_an_address_that_is_not_one() {
    let desk = Desk::new();
    let mut settings = Settings::default();
    settings.cable.address = "at home".into();

    let failure = desk.service.save_settings(settings).await.unwrap_err();

    assert_eq!(failure.code, "settings.badCableAddress");
    assert_eq!(desk.service.settings().await.unwrap(), Settings::default());
}

#[test]
fn the_cable_follows_the_settings() {
    let usual = CableSettings::default();
    assert_eq!(UsbConfig::from(&usual), UsbConfig::default());

    let own = CableSettings {
        address: " 127.0.0.1:27015 ".into(),
        removal_seconds: 7,
        ..usual
    };
    let expected = UsbConfig {
        address: Some("127.0.0.1:27015".parse().unwrap()),
        removal_timeout: Duration::from_secs(7),
        ..UsbConfig::default()
    };
    assert_eq!(UsbConfig::from(&own), expected);
}

#[tokio::test(start_paused = true)]
async fn a_new_cable_waits_for_the_change_going_on() {
    let iphone = SimulatedIphone::demo(Duration::from_millis(50)).into_shared();
    let gateway = Arc::new(SimulatedGateway::new([iphone.clone()]));
    let writes_so_far = Arc::new(Mutex::new(Vec::new()));
    let folder = tempfile::tempdir().unwrap();
    let service = Service::new(Computer {
        folder: folder.path().to_owned(),
        cable: Box::new({
            let writes_so_far = writes_so_far.clone();
            move |_| {
                writes_so_far.lock().unwrap().push(iphone.writes());
                gateway.clone()
            }
        }),
        vault: Arc::new(MemoryVault::default()),
        address_books: Arc::new(ICloud),
    });
    let home = service.connect(demo_id()).await.unwrap();
    let edit = move_to_last_screen(&home, "com.waze.iphone");
    service.edit(edit, false).await.unwrap();
    let proposal = service.propose().await.unwrap();
    let mut settings = Settings::default();
    settings.cable.removal_seconds = 7;

    let (written, saved) = tokio::join!(
        service.write(proposal.fingerprint),
        service.save_settings(settings),
    );

    written.unwrap();
    saved.unwrap();
    assert_eq!(*writes_so_far.lock().unwrap(), [0, 1]);
}

#[tokio::test]
async fn a_new_policy_changes_the_suggestions_at_once() {
    let desk = Desk::new();
    desk.connect().await;
    let suggested = async || {
        let apps = desk.service.cleanup().await.unwrap();
        apps.iter().filter(|app| app.suggestion.is_some()).count()
    };
    assert_ne!(suggested().await, 0);

    let mut settings = Settings::default();
    settings.cleanup.offloaded = false;
    desk.service.save_settings(settings).await.unwrap();

    assert_eq!(suggested().await, 0);
}

//! What changed in an iPhone from one time to another.

use std::fs;

use griddo_core::{
    device::DeviceId,
    health::{AppPresence, AppSize, History, HistoryStore, Measurement, growth},
};
use pretty_assertions::assert_eq;
use tempfile::TempDir;
use time::{Duration, OffsetDateTime, macros::datetime};

const NOW: OffsetDateTime = datetime!(2026-12-31 12:00 UTC);
const MEGABYTE: u64 = 1_000_000;

fn size(app: u64, data: impl Into<Option<u64>>) -> AppSize {
    AppSize {
        app: Some(app * MEGABYTE),
        data: data.into().map(|data| data * MEGABYTE),
        offloaded: false,
    }
}

fn measurement(days_ago: i64, free: u64, apps: &[(&str, AppSize)]) -> Measurement {
    Measurement {
        at: NOW - Duration::days(days_ago),
        total: Some(128_000 * MEGABYTE),
        free: Some(free * MEGABYTE),
        apps: apps
            .iter()
            .map(|(id, size)| ((*id).to_owned(), *size))
            .collect(),
    }
}

#[test]
fn the_app_and_its_data_change_apart() {
    let before = measurement(7, 10_000, &[("chat", size(300, 5_000))]);
    let now = measurement(0, 8_880, &[("chat", size(220, 6_200))]);
    let growth = growth(&before, &now);
    let chat = &growth.apps[0];
    assert_eq!(chat.data, Some(1_200_000_000));
    assert_eq!(chat.app, Some(-80_000_000));
    assert_eq!(growth.free, Some(-1_120_000_000));
    assert_eq!(growth.since, before.at);
}

#[test]
fn new_gone_offloaded_and_not_measured_are_not_the_same() {
    let before = measurement(
        7,
        0,
        &[
            ("gone", size(1, 1)),
            ("left", size(90, 5)),
            ("quiet", size(10, 5)),
        ],
    );
    let left = AppSize {
        offloaded: true,
        ..size(0, 5)
    };
    let now = measurement(
        0,
        0,
        &[
            ("left", left),
            ("new", size(500, 500)),
            ("quiet", size(12, None)),
        ],
    );
    let apps = growth(&before, &now).apps;
    let seen: Vec<_> = apps
        .iter()
        .map(|app| (app.bundle_id.as_str(), app.presence, app.data, app.app))
        .collect();
    let two = Some(2_000_000);
    assert_eq!(
        seen,
        [
            ("quiet", AppPresence::Stayed, None, two),
            ("new", AppPresence::New, None, None),
            ("gone", AppPresence::Removed, None, None),
            ("left", AppPresence::Offloaded, Some(0), Some(-90_000_000)),
        ]
    );
}

#[test]
fn what_is_not_told_is_not_zero() {
    let mut before = measurement(7, 0, &[]);
    before.free = None;
    assert_eq!(growth(&before, &measurement(0, 5, &[])).free, None);
}

#[test]
fn each_iphone_has_a_file_that_does_not_name_it() {
    let folder = TempDir::new().unwrap();
    let store = HistoryStore::new(folder.path());
    let (one, other) = (DeviceId::new("IPHONE-ONE"), DeviceId::new("IPHONE-TWO"));
    let mut history = History::default();
    history.add(measurement(1, 100, &[("chat", size(1, 1))]));
    store.save(&one, &history, 365, NOW).unwrap();
    assert!(store.read(&other).is_empty());

    history.add(measurement(0, 90, &[("chat", size(1, 2))]));
    store.save(&other, &history, 365, NOW).unwrap();
    let kept = store.list();
    let counts: Vec<_> = kept.iter().map(|kept| kept.count).collect();
    assert_eq!(counts, [2, 1]);
    for file in fs::read_dir(folder.path()).unwrap() {
        let file = file.unwrap();
        let content = fs::read_to_string(file.path()).unwrap();
        assert!(!content.contains("IPHONE"));
        assert!(!file.file_name().to_string_lossy().contains("IPHONE"));
    }

    store.forget(&HistoryStore::key_of(&other)).unwrap();
    assert!(store.read(&other).is_empty());
    assert_eq!(store.read(&one).space().len(), 1);
}

#[test]
fn only_a_history_can_be_erased() {
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("settings.json"), "of the person").unwrap();
    let store = HistoryStore::new(folder.path().join("health"));
    assert!(store.forget("../settings").is_err());
    assert!(folder.path().join("settings.json").is_file());
}

#[test]
fn what_is_too_old_goes_away() {
    let folder = TempDir::new().unwrap();
    let store = HistoryStore::new(folder.path());
    let device = DeviceId::new("IPHONE-ONE");
    let mut history = History::default();
    for days in [40, 20, 1] {
        history.add(measurement(days, 100, &[]));
    }
    store.save(&device, &history, 30, NOW).unwrap();
    assert_eq!(store.read(&device).space().len(), 2);
    assert_eq!(store.read(&device).last(), history.last());
    // Saving the same again does not repeat it.
    store.save(&device, &history, 30, NOW).unwrap();
    assert_eq!(store.read(&device).space().len(), 2);
}

#[test]
fn a_damaged_file_counts_as_none() {
    let folder = TempDir::new().unwrap();
    let store = HistoryStore::new(folder.path());
    let device = DeviceId::new("IPHONE-ONE");
    let key = HistoryStore::key_of(&device);
    fs::write(folder.path().join(format!("{key}.json")), "{ half").unwrap();
    assert!(store.read(&device).is_empty());
    assert_eq!(store.list()[0].count, 0);
    store.forget(&key).unwrap();
}

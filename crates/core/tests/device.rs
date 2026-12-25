//! The data carried by the device contract.

#![allow(clippy::unwrap_used)]

mod common;

use common::{dict, text};
use griddo_core::device::{AppSource, DeviceError, DeviceId, InstalledApp};
use plist::Value;
use pretty_assertions::assert_eq;

fn read(attributes: Value) -> Option<InstalledApp> {
    InstalledApp::from_attributes(attributes.as_dictionary().unwrap())
}

#[test]
fn reads_an_app_from_the_installation_list() {
    let app = read(dict([
        ("ApplicationType", text("User")),
        ("CFBundleDisplayName", text("Notas")),
        ("CFBundleIdentifier", text("com.example.notes")),
        ("CFBundleShortVersionString", text("4.2")),
        ("CFBundleVersion", text("4200")),
        ("StaticDiskUsage", Value::Integer(50_000.into())),
    ]))
    .unwrap();

    assert_eq!(
        app,
        InstalledApp {
            bundle_id: "com.example.notes".into(),
            name: "Notas".into(),
            version: Some("4.2".into()),
            source: AppSource::User,
            offloaded: false,
            app_bytes: Some(50_000),
            genres: vec![],
        }
    );
}

#[test]
fn knows_the_apps_that_ios_took_away_to_free_space() {
    let app = read(dict([
        ("ApplicationType", text("User")),
        ("CFBundleIdentifier", text("com.example.notes")),
        ("IsDemotedApp", Value::Boolean(true)),
    ]))
    .unwrap();

    assert!(app.offloaded);
}

#[test]
fn reads_only_the_genres_out_of_the_store_metadata() {
    let app = |metadata: Value| {
        let mut bytes = Vec::new();
        metadata.to_writer_binary(&mut bytes).unwrap();
        let app = read(dict([
            ("CFBundleIdentifier", text("com.example.bank")),
            ("iTunesMetadata", Value::Data(bytes)),
        ]));
        app.unwrap()
    };
    let number = |number: u32| Value::Integer(number.into());
    let bought = app(dict([
        (
            "com.apple.iTunesStore.downloadInfo",
            dict([("accountInfo", dict([("AppleID", text("ana@example.com"))]))]),
        ),
        ("genre", text("Finan\u{ad}ças")),
        ("genreId", number(6015)),
        ("secondaryGenreId", number(6000)),
        ("subgenres", Value::Array(vec![])),
    ]));

    assert_eq!(bought.genres, [6015, 6000]);
    assert!(!format!("{bought:?}").contains("ana@example.com"));
    assert_eq!(app(dict([("genreId", number(6002))])).genres, [6002]);
    assert!(app(dict([])).genres.is_empty());
    assert!(app(dict([("genreId", text("6002"))])).genres.is_empty());
}

#[test]
fn listing_the_apps_does_not_wait_for_the_size_of_the_data() {
    assert!(!InstalledApp::ATTRIBUTES.contains(&"DynamicDiskUsage"));
    assert!(InstalledApp::DATA_ATTRIBUTES.contains(&"DynamicDiskUsage"));
}

#[test]
fn an_app_with_little_information_still_shows_up() {
    let app = read(dict([("CFBundleIdentifier", text("com.example.bare"))])).unwrap();

    assert_eq!(app.name, "com.example.bare");
    assert_eq!(app.app_bytes, None);
    // Without a type, treat it as part of iOS: that is the choice that cannot remove it.
    assert_eq!(app.source, AppSource::System);
}

#[test]
fn an_app_that_the_iphone_could_not_measure_has_no_data_size() {
    let measured = |entry: Value| InstalledApp::data_bytes_from(entry.as_dictionary().unwrap());

    let size = Value::Integer(2_000.into());
    assert_eq!(measured(dict([("DynamicDiskUsage", size)])), Some(2_000));
    assert_eq!(measured(dict([])), None);
}

#[test]
fn an_entry_without_a_bundle_id_is_skipped() {
    assert_eq!(read(dict([("CFBundleDisplayName", text("Notas"))])), None);
}

#[test]
fn a_log_never_shows_the_whole_identifier_of_the_iphone() {
    let id = DeviceId::new("00008140-001A2B3C4D5E6F70");

    let logged = format!("{id:?}");

    assert_eq!(logged, "DeviceId(…6F70)");
}

#[test]
fn every_error_has_a_code_for_the_interface() {
    assert_eq!(DeviceError::Locked.code(), "device.locked");
    assert_eq!(DeviceError::NeedsTrust.code(), "device.needsTrust");
}

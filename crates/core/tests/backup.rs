//! Copies of the home screen on the disk.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;

use common::{app, sample, state};
use griddo_core::{
    backup::{BackupError, BackupId, BackupReason, BackupStore, Contents},
    device::{Connection, DeviceId, DeviceInfo},
    raw::RawIconState,
};
use pretty_assertions::assert_eq;
use tempfile::TempDir;
use time::{OffsetDateTime, macros::datetime};

const NOW: OffsetDateTime = datetime!(2026-12-24 14:30:05 -3);

fn store() -> (TempDir, BackupStore) {
    let folder = tempfile::tempdir().unwrap();
    let store = BackupStore::new(folder.path().join("copies"));
    (folder, store)
}

fn iphone(id: &str) -> DeviceInfo {
    DeviceInfo {
        id: DeviceId::new(id),
        connection: Connection::Simulated,
        name: "iPhone de teste".into(),
        product_type: "iPhone17,1".into(),
        ios_version: "27.3".into(),
    }
}

#[test]
fn a_saved_copy_comes_back_the_same() {
    let (_folder, store) = store();
    let iphone = iphone("UDID-1");

    let saved = store
        .save(&iphone, &sample(), BackupReason::Asked, NOW)
        .unwrap();

    assert_eq!(saved.id.as_str(), "2026-12-24T17-30-05Z");
    assert_eq!(
        saved.contents,
        Contents {
            screens: 3,
            folders: 2,
            apps: 20,
            web_clips: 1,
            widgets: 2,
        }
    );
    assert_eq!(store.read(&iphone.id, &saved.id).unwrap(), sample());
    let list = store.list(&iphone.id).unwrap();
    assert_eq!(list.backups, [saved]);
    assert!(list.unreadable.is_empty());
}

#[test]
fn the_identifier_of_the_iphone_is_not_on_the_disk() {
    let (folder, store) = store();
    let iphone = iphone("00008140-001A2B3C4D5E6F70");
    let saved = store
        .save(&iphone, &sample(), BackupReason::Asked, NOW)
        .unwrap();

    let path = store.file_of(&iphone.id, &saved.id);
    let details = fs::read_to_string(path.with_extension("json")).unwrap();

    assert!(path.starts_with(folder.path()));
    assert!(!path.to_string_lossy().contains("001A2B3C"));
    assert!(!details.contains("001A2B3C"));
}

#[test]
fn a_copy_never_replaces_another() {
    let (_folder, store) = store();
    let iphone = iphone("UDID-1");
    let other = state(vec![vec![], vec![app("a", "A")]]);

    let first = store
        .save(&iphone, &sample(), BackupReason::Asked, NOW)
        .unwrap();
    let second = store
        .save(&iphone, &other, BackupReason::Asked, NOW)
        .unwrap();

    assert_eq!(second.id.as_str(), "2026-12-24T17-30-05Z-2");
    assert_eq!(store.read(&iphone.id, &first.id).unwrap(), sample());
    assert_eq!(store.read(&iphone.id, &second.id).unwrap(), other);
    let list = store.list(&iphone.id).unwrap();
    assert_eq!(list.backups, [second, first]);
}

#[test]
fn an_automatic_copy_is_not_repeated_while_nothing_changes() {
    let (_folder, store) = store();
    let iphone = iphone("UDID-1");
    let save = |screens: &RawIconState, minutes| {
        let now = NOW + time::Duration::minutes(minutes);
        store
            .save_if_new(&iphone, screens, BackupReason::BeforeWrite, now)
            .unwrap()
    };
    let other = state(vec![vec![], vec![app("a", "A")]]);

    let first = save(&sample(), 0);

    assert_eq!(save(&sample(), 1), first);
    assert_ne!(save(&other, 2), first);
    // The same as the first, but not as the newest.
    assert_ne!(save(&sample(), 3), first);
    assert_eq!(store.list(&iphone.id).unwrap().backups.len(), 3);
}

#[test]
fn each_iphone_has_its_own_copies() {
    let (_folder, store) = store();
    let (one, two) = (iphone("UDID-1"), iphone("UDID-2"));
    let saved = store
        .save(&one, &sample(), BackupReason::Asked, NOW)
        .unwrap();

    assert!(store.list(&two.id).unwrap().backups.is_empty());
    assert!(matches!(
        store.read(&two.id, &saved.id),
        Err(BackupError::NotFound)
    ));
}

#[test]
fn imports_the_file_of_the_original_script() {
    let (_folder, store) = store();
    let iphone = iphone("UDID-1");
    let file = sample().to_plist_bytes().unwrap();

    let imported = store.import(&iphone, &file, NOW).unwrap();

    assert_eq!(imported.reason, BackupReason::Imported);
    assert_eq!(store.read(&iphone.id, &imported.id).unwrap(), sample());
    assert_eq!(
        store.import(&iphone, b"text", NOW).unwrap_err().code(),
        "core.invalidPlist"
    );
}

#[test]
fn a_file_with_nothing_on_the_screens_is_not_a_copy() {
    let (_folder, store) = store();
    let iphone = iphone("UDID-1");

    for lists in [vec![vec![]], vec![vec![], vec![]]] {
        let file = state(lists).to_plist_bytes().unwrap();
        let error = store.import(&iphone, &file, NOW).unwrap_err();
        assert_eq!(error.code(), "core.invalidPlist");
    }
    assert!(store.list(&iphone.id).unwrap().backups.is_empty());
}

#[test]
fn refuses_files_that_could_fill_the_memory() {
    let (_folder, store) = store();
    let iphone = iphone("UDID-1");
    let mut binary = Vec::new();
    let screens = sample().to_value();
    screens.to_writer_binary(&mut binary).unwrap();
    // Spaces between two parts are harmless, so only the size makes this file different.
    let mut large = sample().to_plist_bytes().unwrap();
    large.resize(4 * 1024 * 1024 + 1, b' ');

    for file in [binary, large.clone()] {
        let error = store.import(&iphone, &file, NOW).unwrap_err();
        assert_eq!(error.code(), "core.invalidPlist");
    }
    assert!(store.list(&iphone.id).unwrap().backups.is_empty());
    large.pop();
    assert!(store.import(&iphone, &large, NOW).is_ok());
}

#[test]
fn notices_a_copy_that_was_changed_or_damaged() {
    let (_folder, store) = store();
    let iphone = iphone("UDID-1");
    let saved = store
        .save(&iphone, &sample(), BackupReason::Asked, NOW)
        .unwrap();
    let path = store.file_of(&iphone.id, &saved.id);
    let other = state(vec![vec![], vec![app("a", "A")]]);
    fs::write(&path, other.to_plist_bytes().unwrap()).unwrap();
    fs::write(path.with_file_name("other.json"), "{}").unwrap();

    assert!(matches!(
        store.read(&iphone.id, &saved.id),
        Err(BackupError::Damaged(id)) if id == saved.id
    ));
    assert_eq!(store.list(&iphone.id).unwrap().unreadable.len(), 1);
}

#[test]
fn an_id_cannot_lead_to_another_folder() {
    for id in ["", "..", "../other", "a/b", "a\\b", "C:", "a.plist"] {
        assert!(BackupId::try_from(id.to_owned()).is_err(), "{id:?}");
    }
    assert!(serde_json::from_str::<BackupId>("\"../other\"").is_err());
    assert!(BackupId::try_from("2026-12-24T17-30-05Z-2".to_owned()).is_ok());
}

#[cfg(unix)]
#[test]
fn only_the_owner_can_read_the_copies() {
    use std::os::unix::fs::PermissionsExt;

    let (_folder, store) = store();
    let iphone = iphone("UDID-1");
    let saved = store
        .save(&iphone, &sample(), BackupReason::Asked, NOW)
        .unwrap();
    let mode = |path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    assert_eq!(mode(store.file_of(&iphone.id, &saved.id)), 0o600);
    assert_eq!(mode(store.folder_of(&iphone.id)), 0o700);
}

#[cfg(unix)]
#[test]
fn the_folder_is_only_for_the_owner_before_the_first_copy_too() {
    use std::os::unix::fs::PermissionsExt;

    let folder = tempfile::tempdir().unwrap();
    let store = BackupStore::new(folder.path().join("griddo").join("backups"));

    let root = store.ready_root().unwrap();

    let mode = fs::metadata(root).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
}

//! Using an iPhone that trusts this computer.

#![allow(clippy::unwrap_used)]

mod common;

use std::{sync::Arc, time::Duration};

use common::{
    FakeUsb, PRODUCTIVITY, WriteReply, app_icon, offloaded_icon, phone_id, quick_config,
    sample_screens, screens,
};
use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    device::{Connection, DataSizes, DeviceError, DeviceInfo, DeviceSession, InstalledApp},
    raw::RawIconState,
};
use plist::Value;
use pretty_assertions::assert_eq;
use tokio::time::timeout;

async fn session(usb: &FakeUsb) -> Arc<dyn DeviceSession> {
    use griddo_core::device::DeviceGateway;
    usb.gateway().connect(&phone_id()).await.unwrap()
}

/// The sample screens in another order.
fn rearranged() -> Value {
    let day = "2026-11-02T10:20:30Z";
    screens(vec![
        vec![app_icon("com.example.notes", "Notas", day)],
        vec![offloaded_icon("com.example.old", "Antigo")],
        vec![app_icon("com.apple.mobilephone", "Telefone", day)],
    ])
}

fn approved(value: Value) -> ApprovedWrite {
    ApprovedWrite::for_tests(RawIconState::from_value(value).unwrap())
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

// ---------------------------------------------------------------- reading

#[tokio::test]
async fn describes_the_iphone() {
    let usb = FakeUsb::start().await;

    let info = session(&usb).await.info().await;

    let expected = DeviceInfo {
        id: phone_id(),
        connection: Connection::Usb,
        name: "iPhone de Teste".into(),
        product_type: "iPhone17,1".into(),
        ios_version: "27.3".into(),
    };
    assert_eq!(info, Ok(expected));
}

#[tokio::test]
async fn reads_the_limits_of_the_home_screen() {
    let usb = FakeUsb::start().await;

    let grid = session(&usb).await.grid().await.unwrap();

    assert_eq!((grid.columns, grid.rows), (5, 7));
    assert_eq!((grid.dock_capacity, grid.max_pages), (6, 11));
    assert_eq!(grid.folder_max_pages, 12);
}

#[tokio::test]
async fn reads_the_screens_exactly_as_they_are() {
    let usb = FakeUsb::start().await;

    let state = session(&usb).await.read_icon_state().await.unwrap();

    assert_eq!(state.to_value(), sample_screens());
}

#[tokio::test]
async fn does_not_accept_screens_in_an_unknown_format() {
    let usb = FakeUsb::with(|phone| phone.screens = common::text("surprise")).await;

    let error = session(&usb).await.read_icon_state().await.unwrap_err();

    assert_eq!(error.code(), "device.unexpectedReply");
}

#[tokio::test]
async fn reads_the_icon_of_an_app() {
    let usb = FakeUsb::start().await;

    let icon = session(&usb).await.icon_png("com.example.notes").await;

    assert_eq!(icon, Ok(b"png of notes".to_vec()));
}

#[tokio::test]
async fn says_when_an_app_has_no_icon() {
    let usb = FakeUsb::start().await;

    let error = session(&usb).await.icon_png("com.example.none").await;

    assert_eq!(error.unwrap_err().code(), "device.unexpectedReply");
}

#[tokio::test]
async fn reads_the_wallpaper() {
    let usb = FakeUsb::start().await;

    let wallpaper = session(&usb).await.wallpaper_png().await;

    assert_eq!(wallpaper, Ok(Some(b"png of wallpaper".to_vec())));
}

#[tokio::test]
async fn goes_without_a_wallpaper_that_the_iphone_does_not_offer() {
    let usb = FakeUsb::with(|phone| phone.wallpaper = None).await;

    assert_eq!(session(&usb).await.wallpaper_png().await, Ok(None));
}

// ---------------------------------------------------------------- the connection

#[tokio::test]
async fn keeps_the_connection_from_one_request_to_the_next() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;

    for _ in 0..3 {
        session.icon_png("com.example.notes").await.unwrap();
    }

    assert_eq!(usb.count("StartService"), 1);
}

#[tokio::test]
async fn answers_requests_made_at_the_same_time() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;

    let (state, grid, icon, apps) = tokio::join!(
        session.read_icon_state(),
        session.grid(),
        session.icon_png("com.example.notes"),
        session.apps(),
    );

    assert_eq!(state.unwrap().to_value(), sample_screens());
    assert_eq!(grid.unwrap().columns, 5);
    assert_eq!(icon.unwrap(), b"png of notes");
    assert_eq!(apps.unwrap().len(), 3);
}

#[tokio::test]
async fn reads_again_when_the_iphone_had_closed_the_connection() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    session.grid().await.unwrap();
    usb.phone().hangs_up_on = vec!["getIconState"];

    let state = session.read_icon_state().await.unwrap();

    assert_eq!(state.to_value(), sample_screens());
    assert_eq!(usb.count("getIconState"), 2);
}

#[tokio::test]
async fn does_not_insist_when_a_new_connection_also_drops() {
    let usb = FakeUsb::with(|phone| phone.hangs_up_on = vec!["getIconState"]).await;

    let error = session(&usb).await.read_icon_state().await.unwrap_err();

    assert_eq!(error, DeviceError::Disconnected);
    assert_eq!(usb.count("getIconState"), 1);
}

#[tokio::test]
async fn says_when_the_cable_was_unplugged() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    usb.phone().connections.clear();

    let error = session.read_icon_state().await.unwrap_err();

    assert_eq!(error, DeviceError::Disconnected);
}

#[tokio::test]
async fn gives_up_on_a_silent_iphone_and_works_when_it_is_back() {
    let usb = FakeUsb::with(|phone| phone.ignores = vec!["getIconState"]).await;
    let session = session(&usb).await;

    let error = session.read_icon_state().await.unwrap_err();
    usb.phone().ignores.clear();
    let state = session.read_icon_state().await.unwrap();

    assert_eq!(error, DeviceError::TimedOut(quick_config().request_timeout));
    assert_eq!(state.to_value(), sample_screens());
}

// ---------------------------------------------------------------- writing

#[tokio::test]
async fn writes_the_screens_whatever_the_iphone_says_back() {
    for reply in [WriteReply::Silence, WriteReply::Empty, WriteReply::HangUp] {
        let usb = FakeUsb::with(|phone| phone.write_reply = reply).await;
        let session = session(&usb).await;

        let result = session.write_icon_state(approved(rearranged())).await;

        assert_eq!(result, Ok(()), "{reply:?}");
        let state = session.read_icon_state().await.unwrap();
        assert_eq!(state.to_value(), rearranged(), "{reply:?}");
        assert_eq!(usb.count("setIconState"), 1, "{reply:?}");
    }
}

#[tokio::test]
async fn tells_why_the_iphone_did_not_take_the_screens() {
    let usb = FakeUsb::with(|phone| phone.write_reply = WriteReply::Refusal("NotNow")).await;
    let session = session(&usb).await;

    let result = session.write_icon_state(approved(rearranged())).await;

    assert_eq!(result, Err(DeviceError::Refused("NotNow".into())));
}

#[tokio::test]
async fn sends_nothing_to_a_locked_iphone() {
    let usb = FakeUsb::with(|phone| phone.locked = true).await;
    let session = session(&usb).await;

    let result = session.write_icon_state(approved(rearranged())).await;

    assert_eq!(result, Err(DeviceError::Locked));
    assert_eq!(usb.count("setIconState"), 0);
}

#[tokio::test]
async fn never_writes_twice_on_its_own() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    session.read_icon_state().await.unwrap();
    // The first one drops the connection before the iPhone looks at the screens.
    usb.phone().hangs_up_on = vec!["setIconState"];

    let _ = session.write_icon_state(approved(rearranged())).await;

    assert_eq!(usb.count("setIconState"), 1);
    let state = session.read_icon_state().await.unwrap();
    assert_eq!(state.to_value(), sample_screens());
}

// ---------------------------------------------------------------- apps

#[tokio::test]
async fn lists_the_apps_of_the_person_even_the_offloaded_ones() {
    let usb = FakeUsb::start().await;

    let apps = session(&usb).await.apps().await.unwrap();

    let seen: Vec<_> = apps
        .iter()
        .map(|app| (app.name.as_str(), app.offloaded, app.app_bytes))
        .collect();
    assert_eq!(
        seen,
        [
            ("Notas", false, Some(50_000)),
            ("Jogo", false, Some(900_000)),
            ("Antigo", true, Some(0)),
        ]
    );
    assert_eq!(apps[0].genres, [PRODUCTIVITY]);
}

#[tokio::test]
async fn puts_together_a_list_that_comes_in_pieces() {
    let usb = FakeUsb::with(|phone| {
        phone.apps = (0..25)
            .map(|number| common::installed(&format!("com.example.app{number}"), "App", 1, 1))
            .collect();
    })
    .await;

    assert_eq!(session(&usb).await.apps().await.unwrap().len(), 25);
}

#[tokio::test]
async fn asks_only_for_what_griddo_reads_about_each_app() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;

    session.apps().await.unwrap();
    session
        .data_sizes(&ids(&["com.example.notes"]))
        .await
        .unwrap();

    let asked: Vec<_> = usb
        .phone()
        .app_queries
        .iter()
        .map(|options| options["ReturnAttributes"].clone())
        .collect();
    let names = |names: &[&str]| Value::Array(names.iter().map(|name| (*name).into()).collect());
    assert_eq!(
        asked,
        [
            names(InstalledApp::ATTRIBUTES),
            names(InstalledApp::DATA_ATTRIBUTES)
        ]
    );
}

#[tokio::test]
async fn measures_the_data_of_the_chosen_apps() {
    let usb = FakeUsb::start().await;

    let sizes = session(&usb)
        .await
        .data_sizes(&ids(&["com.example.notes", "com.example.old"]))
        .await;

    let expected = DataSizes::from([
        ("com.example.notes".into(), 2_000),
        ("com.example.old".into(), 30_000),
    ]);
    assert_eq!(sizes, Ok(expected));
}

#[tokio::test]
async fn leaves_out_the_apps_that_the_iphone_could_not_measure() {
    let usb = FakeUsb::start().await;
    usb.phone().apps[0].remove("DynamicDiskUsage");

    let sizes = session(&usb)
        .await
        .data_sizes(&ids(&[
            "com.example.notes",
            "com.example.game",
            "com.example.gone",
        ]))
        .await;

    assert_eq!(
        sizes,
        Ok(DataSizes::from([("com.example.game".into(), 70_000)]))
    );
}

#[tokio::test]
async fn measuring_no_apps_does_not_measure_all_of_them() {
    let usb = FakeUsb::start().await;

    let sizes = session(&usb).await.data_sizes(&[]).await;

    assert_eq!(sizes, Ok(DataSizes::new()));
    assert_eq!(usb.count("Browse"), 0);
}

// ---------------------------------------------------------------- removing

#[tokio::test]
async fn removes_only_the_approved_app() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;

    let result = session
        .remove_app(ApprovedRemoval::for_tests("com.example.game"))
        .await;

    assert_eq!(result, Ok(()));
    let left = session.apps().await.unwrap();
    let left: Vec<_> = left.iter().map(|app| app.bundle_id.as_str()).collect();
    assert_eq!(left, ["com.example.notes", "com.example.old"]);
    assert_eq!(usb.count("Uninstall"), 1);
}

#[tokio::test]
async fn tells_why_the_iphone_did_not_remove_an_app() {
    let usb = FakeUsb::with(|phone| phone.refuses_removal = Some("NotAllowed")).await;

    let result = session(&usb)
        .await
        .remove_app(ApprovedRemoval::for_tests("com.example.game"))
        .await;

    let reason = "NotAllowed (made-up reason)";
    assert_eq!(result, Err(DeviceError::Refused(reason.into())));
}

#[tokio::test]
async fn never_removes_twice_on_its_own() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    session.apps().await.unwrap();
    usb.phone().hangs_up_on = vec!["Uninstall"];

    let result = session
        .remove_app(ApprovedRemoval::for_tests("com.example.game"))
        .await;

    assert_eq!(result, Err(DeviceError::Disconnected));
    assert_eq!(usb.count("Uninstall"), 1);
}

#[tokio::test]
async fn makes_one_change_at_a_time() {
    let usb = FakeUsb::with(|phone| phone.ignores = vec!["Uninstall"]).await;
    let session = session(&usb).await;
    let removing = Arc::clone(&session);
    let removal = tokio::spawn(async move {
        removing
            .remove_app(ApprovedRemoval::for_tests("com.example.game"))
            .await
    });
    let started = async {
        while usb.count("Uninstall") == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    timeout(Duration::from_secs(3), started).await.unwrap();

    let write = session.write_icon_state(approved(rearranged()));
    let finished = timeout(Duration::from_secs(1), write).await;

    assert!(finished.is_err(), "the write did not wait for the removal");
    assert_eq!(usb.count("setIconState"), 0);
    removal.abort();
}

//! Using an iPhone that trusts this computer.

#![allow(clippy::unwrap_used)]

mod common;

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use common::{
    ANOTHER_UDID, BATTERY, FakeUsb, PRODUCTIVITY, TOTAL_SPACE, WriteReply, app_icon, chosen,
    offloaded_icon, phone_id, quick_config, sample_screens, screens, text, whole, widget,
    widget_stack,
};
use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    device::{
        Condition, Connection, DataSizes, DeviceError, DeviceGateway, DeviceInfo, DeviceSession,
        InstalledApp,
    },
    raw::RawIconState,
};
use griddo_device::{UsbConfig, UsbGateway};
use plist::Value;
use pretty_assertions::assert_eq;
use tokio::{task::JoinHandle, time::timeout};

async fn session(usb: &FakeUsb) -> Arc<dyn DeviceSession> {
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
async fn tells_the_battery_and_the_storage() {
    let usb = FakeUsb::start().await;

    let condition = session(&usb).await.condition().await;

    let expected = Condition {
        battery_percent: Some(82),
        total_bytes: Some(128_000_000_000),
        free_bytes: Some(10_700_000_000),
    };
    assert_eq!(condition, Ok(expected));
}

#[tokio::test]
async fn leaves_out_what_the_iphone_does_not_tell_about_itself() {
    let usb = FakeUsb::with(|phone| {
        phone.domains.insert(BATTERY, whole(250));
        phone.domains.remove(&TOTAL_SPACE);
    })
    .await;

    let condition = session(&usb).await.condition().await;

    let expected = Condition {
        battery_percent: None,
        total_bytes: None,
        free_bytes: Some(10_700_000_000),
    };
    assert_eq!(condition, Ok(expected));
}

#[tokio::test]
async fn does_not_take_a_lost_connection_for_something_the_iphone_does_not_tell() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    usb.phone().hangs_up_on = vec!["TotalDiskCapacity"];

    let condition = session.condition().await;

    assert_eq!(condition, Err(DeviceError::Disconnected));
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
    let usb = FakeUsb::with(|phone| phone.screens = text("surprise")).await;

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
async fn takes_a_picture_of_the_first_screen() {
    let usb = FakeUsb::start().await;

    let picture = session(&usb).await.first_screen_png().await;

    assert_eq!(picture, Ok(Some(b"png of the first screen".to_vec())));
}

#[tokio::test]
async fn goes_without_a_picture_that_the_iphone_does_not_give() {
    let usb = FakeUsb::with(|phone| phone.first_screen = None).await;

    assert_eq!(session(&usb).await.first_screen_png().await, Ok(None));
}

// ---------------------------------------------------------------- the pictures of its screen

/// What Griddo takes for a whole picture: how a PNG starts, what it says about itself, what it shows
/// and how it ends.
fn picture(about: &[u8], content: &[u8]) -> Vec<u8> {
    let (start, end) = (b"\x89PNG\r\n\x1a\n", b"\0\0\0\0IEND\xaeB`\x82");
    [start, about, b"IDAT", content, end].concat()
}

/// A picture as the iPhone saves it when it is of its screen.
fn png(content: &[u8]) -> Vec<u8> {
    picture(b"eXIfASCII\0\0\0Screenshot", content)
}

/// An iPhone with these files in a folder of its photos.
async fn with_photos(photos: BTreeMap<&'static str, Vec<u8>>) -> FakeUsb {
    FakeUsb::with(|phone| {
        phone.photos.insert("100APPLE", photos);
    })
    .await
}

#[tokio::test]
async fn names_the_screenshots_and_no_other_photo() {
    let usb = FakeUsb::with(|phone| {
        let old = [("IMG_9998.PNG", png(b"1")), ("IMG_9999.HEIC", vec![1])];
        let new = [
            ("._IMG_0001.PNG", vec![1]),
            ("IMG_0001.PNG", png(b"2")),
            ("IMG_0002.JPG", vec![1]),
            ("IMG_0003.MOV", vec![1]),
            ("IMG_0004.png", png(b"3")),
        ];
        phone.photos.insert("100APPLE", old.into());
        phone.photos.insert("101APPLE", new.into());
        phone.photos.insert(".MISC", [("Info.PNG", vec![1])].into());
    })
    .await;

    let names = session(&usb).await.screenshots().await.unwrap();

    let expected = [
        "100APPLE/IMG_9998.PNG",
        "101APPLE/IMG_0001.PNG",
        "101APPLE/IMG_0004.png",
    ];
    assert_eq!(names, expected);
    assert_eq!(usb.phone().opened, [""; 0]);
}

#[tokio::test]
async fn reads_a_screenshot_of_any_size() {
    let large = png(&vec![7; 2_500_000]);
    let small = png(b"small");
    let photos = [("IMG_0001.PNG", large.clone()), ("IMG_0002.PNG", small)];
    let usb = with_photos(photos.into()).await;
    let session = session(&usb).await;

    let one = session.screenshot_png("100APPLE/IMG_0001.PNG").await;
    let other = session.screenshot_png("100APPLE/IMG_0002.PNG").await;

    assert_eq!(one.unwrap().map(|png| png == large), Some(true));
    assert_eq!(other, Ok(Some(png(b"small"))));
    assert_eq!(usb.count("FileOpen"), 2);
    assert_eq!(usb.count("FileClose"), 2);
}

#[tokio::test]
async fn waits_for_a_screenshot_that_is_still_being_saved() {
    let whole = png(b"a picture");
    let half = whole[..whole.len() - 4].to_vec();
    let photos = [("IMG_0001.PNG", half), ("IMG_0002.PNG", vec![])];
    let usb = with_photos(photos.into()).await;
    let session = session(&usb).await;

    let partial = session.screenshot_png("100APPLE/IMG_0001.PNG").await;
    let empty = session.screenshot_png("100APPLE/IMG_0002.PNG").await;
    let photos = [("IMG_0001.PNG", whole.clone())];
    usb.phone().photos.insert("100APPLE", photos.into());
    let ready = session.screenshot_png("100APPLE/IMG_0001.PNG").await;

    assert_eq!(partial, Ok(None));
    assert_eq!(empty, Ok(None));
    assert_eq!(ready, Ok(Some(whole)));
}

#[tokio::test]
async fn opens_nothing_but_a_screenshot() {
    let usb = with_photos([("IMG_0001.HEIC", vec![1])].into()).await;
    let session = session(&usb).await;

    for name in [
        "100APPLE/IMG_0001.HEIC",
        "../Downloads/IMG_0001.PNG",
        "100APPLE/../IMG_0001.PNG",
        "/100APPLE/IMG_0001.PNG",
        ".MISC/IMG_0001.PNG",
        "IMG_0001.PNG",
        "",
    ] {
        let error = session.screenshot_png(name).await.unwrap_err();
        assert_eq!(error.code(), "device.refused", "{name}");
    }
    assert_eq!(usb.phone().opened, [""; 0]);
}

/// Other apps save pictures too, and what one of them shows may well be a word.
#[tokio::test]
async fn does_not_take_a_saved_picture_for_a_screenshot() {
    let saved = picture(b"eXIf", b"Screenshot");
    let usb = with_photos([("IMG_0001.PNG", saved)].into()).await;

    let session = session(&usb).await;

    let read = session.screenshot_png("100APPLE/IMG_0001.PNG").await;

    assert_eq!(read.unwrap_err().code(), "device.refused");
}

#[tokio::test]
async fn says_when_the_photos_are_out_of_reach_or_a_screenshot_is_gone() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;

    let gone = session.screenshot_png("100APPLE/IMG_0001.PNG").await;
    usb.phone().refuses_photos = Some(10);
    let closed = session.screenshots().await;

    let refusal = |reason: &str| DeviceError::Refused(reason.into());
    assert_eq!(gone, Err(refusal("Object not found")));
    assert_eq!(closed, Err(refusal("Permission denied")));
}

#[tokio::test]
async fn a_screenshot_that_takes_too_long_leaves_the_next_one_alone() {
    let usb = with_photos([("IMG_0001.PNG", png(b"1"))].into()).await;
    usb.phone().slow_to = Some(("FileRead", Duration::from_secs(5)));
    let session = session(&usb).await;

    let late = session.screenshot_png("100APPLE/IMG_0001.PNG").await;
    usb.phone().slow_to = None;
    let next = session.screenshot_png("100APPLE/IMG_0001.PNG").await;

    assert_eq!(late.unwrap_err().code(), "device.timedOut");
    assert_eq!(next, Ok(Some(png(b"1"))));
}

// ---------------------------------------------------------------- the photos

#[tokio::test]
async fn lists_every_photo_and_reads_any_part_of_one() {
    let video: Vec<u8> = (0..2_600_000_u32).map(|byte| (byte % 251) as u8).collect();
    let photos = [
        ("._IMG_0001.HEIC", vec![1]),
        ("IMG_0001.HEIC", vec![1, 2, 3]),
        ("IMG_0002.MOV", video.clone()),
    ];
    let usb = with_photos(photos.into()).await;
    usb.phone()
        .photos
        .insert(".MISC", [("Info.plist", vec![1])].into());
    let session = session(&usb).await;

    let paths = session.media().await.unwrap();
    let file = session.media_file(&paths[1]).await.unwrap();
    let start = session.read_media(&paths[1], 0, 2_100_000).await.unwrap();
    let end = session
        .read_media(&paths[1], 2_100_000, 2_100_000)
        .await
        .unwrap();

    assert_eq!(paths, ["100APPLE/IMG_0001.HEIC", "100APPLE/IMG_0002.MOV"]);
    assert_eq!(file.size, 2_600_000);
    assert_eq!(file.modified, Some(1_790_000_000_000_000_000));
    assert!([start, end].concat() == video);
    assert_eq!(usb.count("FileOpen"), usb.count("FileClose"));
}

#[tokio::test]
async fn refuses_a_way_out_of_the_photos_and_a_link() {
    let usb = with_photos([("IMG_0001.HEIC", vec![1])].into()).await;
    usb.phone()
        .links
        .push("/DCIM/100APPLE/IMG_0001.HEIC".into());
    let session = session(&usb).await;

    for path in [
        "../IMG_0001.HEIC",
        "100APPLE/../a.b",
        "/etc/a.b",
        "a",
        "",
        ".MISC/a.b",
    ] {
        let read = session.read_media(path, 0, 1).await;
        let about = session.media_file(path).await;
        assert_eq!(read.unwrap_err().code(), "device.refused", "{path}");
        assert_eq!(about.unwrap_err().code(), "device.refused", "{path}");
    }
    let link = session.media_file("100APPLE/IMG_0001.HEIC").await;
    assert_eq!(link.unwrap_err().code(), "device.refused");
    assert_eq!(usb.phone().opened, [""; 0]);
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

#[tokio::test]
async fn an_answer_that_nobody_waits_for_is_not_taken_for_the_next_one() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    session.read_icon_state().await.unwrap();
    usb.phone().slow_to = Some(("getIconPNGData", Duration::from_millis(100)));

    tokio::select! {
        _ = session.icon_png("com.example.notes") => panic!("the icon came too soon"),
        () = usb.saw("getIconPNGData") => {}
    }
    let grid = session.grid().await.unwrap();

    assert_eq!((grid.columns, grid.rows), (5, 7));
}

// ---------------------------------------------------------------- another iphone in its place

#[tokio::test]
async fn never_takes_another_iphone_for_the_chosen_one() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    session.read_icon_state().await.unwrap();
    {
        let mut phone = usb.phone();
        phone.udid = ANOTHER_UDID.into();
        // The connections to the first one ended with it.
        phone.hangs_up_on = vec!["getIconState"];
    }

    let state = session.read_icon_state().await;

    assert_eq!(state.unwrap_err(), DeviceError::Disconnected);
    assert_eq!(session.apps().await, Err(DeviceError::Disconnected));
    assert_eq!(session.info().await, Err(DeviceError::Disconnected));
}

#[tokio::test]
async fn changes_nothing_on_an_iphone_that_took_the_place_of_the_chosen_one() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    usb.phone().udid = ANOTHER_UDID.into();

    let write = session.write_icon_state(approved(rearranged())).await;
    let removal = session
        .remove_app(ApprovedRemoval::for_tests("com.example.game"))
        .await;

    assert_eq!(write, Err(DeviceError::Disconnected));
    assert_eq!(removal, Err(DeviceError::Disconnected));
    assert_eq!((usb.count("setIconState"), usb.count("Uninstall")), (0, 0));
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
async fn keeps_what_the_person_chose_in_a_widget() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    let screens = session.read_icon_state().await.unwrap();

    let result = session.write_icon_state(ApprovedWrite::for_tests(screens));

    assert_eq!(result.await, Ok(()));
    let state = session.read_icon_state().await.unwrap();
    assert_eq!(state.to_value(), sample_screens());
}

#[tokio::test]
async fn keeps_a_choice_that_already_is_where_the_iphone_looks_for_it() {
    let widget = || widget("com.example.notes", "Latest", "small", "WIDGET-1");
    let mut both = chosen(widget(), "CHOICE-1");
    let fields = both.as_dictionary_mut().unwrap();
    fields.insert("uniqueIdentifier".into(), text("CHOICE-2"));
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;

    let result = session.write_icon_state(approved(screens(vec![vec![], vec![both]])));

    assert_eq!(result.await, Ok(()));
    let state = session.read_icon_state().await.unwrap();
    let expected = screens(vec![vec![], vec![chosen(widget(), "CHOICE-2")]]);
    assert_eq!(state.to_value(), expected);
}

#[tokio::test]
async fn does_not_take_the_widget_on_top_of_a_stack_for_a_choice() {
    let stack = widget_stack(
        &["com.example.notes", "com.example.game"],
        "medium",
        "STACK-1",
    );
    let before = screens(vec![vec![], vec![chosen(stack, "STACK-1-1")]]);
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;

    let result = session.write_icon_state(approved(before.clone())).await;

    assert_eq!(result, Ok(()));
    let state = session.read_icon_state().await.unwrap();
    assert_eq!(state.to_value(), before);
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

// ---------------------------------------------------------------- one change at a time

/// Starts a removal that the iPhone never finishes.
async fn endless_removal(
    usb: &FakeUsb,
    session: Arc<dyn DeviceSession>,
) -> JoinHandle<Result<(), DeviceError>> {
    usb.phone().ignores = vec!["Uninstall"];
    let removal = tokio::spawn(async move {
        let app = ApprovedRemoval::for_tests("com.example.game");
        session.remove_app(app).await
    });
    usb.saw("Uninstall").await;
    removal
}

#[tokio::test]
async fn a_write_waits_for_a_removal() {
    let usb = FakeUsb::start().await;
    let session = session(&usb).await;
    let removal = endless_removal(&usb, Arc::clone(&session)).await;

    let write = session.write_icon_state(approved(rearranged()));
    let finished = timeout(Duration::from_secs(1), write).await;

    assert!(finished.is_err(), "the write did not wait");
    assert_eq!(usb.count("setIconState"), 0);
    removal.abort();
}

#[tokio::test]
async fn a_removal_waits_for_a_write() {
    let usb = FakeUsb::start().await;
    let gateway = UsbGateway::new(UsbConfig {
        write_reply_timeout: Duration::from_secs(5),
        ..usb.config()
    });
    let session = gateway.connect(&phone_id()).await.unwrap();
    let writing = Arc::clone(&session);
    let write = tokio::spawn(async move { writing.write_icon_state(approved(rearranged())).await });
    usb.saw("setIconState").await;

    let removal = session.remove_app(ApprovedRemoval::for_tests("com.example.game"));
    let finished = timeout(Duration::from_secs(1), removal).await;

    assert!(finished.is_err(), "the removal did not wait");
    assert_eq!(usb.count("Uninstall"), 0);
    write.abort();
}

#[tokio::test]
async fn connecting_twice_does_not_allow_two_changes_at_a_time() {
    let usb = FakeUsb::start().await;
    let gateway = usb.gateway();
    let first = gateway.connect(&phone_id()).await.unwrap();
    let second = gateway.connect(&phone_id()).await.unwrap();
    let removal = endless_removal(&usb, first).await;

    let write = second.write_icon_state(approved(rearranged()));
    let finished = timeout(Duration::from_secs(1), write).await;

    assert!(finished.is_err(), "the write did not wait");
    assert_eq!(usb.count("setIconState"), 0);
    removal.abort();
}

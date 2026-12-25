//! The screenshots that come by themselves from the iPhone.

#![allow(clippy::unwrap_used)]

mod common;

use common::Desk;
use griddo_simulator::Fault;
use pretty_assertions::assert_eq;

/// The name of the next screenshot, without the ones that the interface has.
async fn next(desk: &Desk, have: &[&str]) -> Option<String> {
    let have = have.iter().map(|name| (*name).to_owned()).collect();
    let picture = desk.service.new_picture(Some(have)).await.unwrap()?;
    assert!(picture.source.starts_with("data:image/png;base64,"));
    Some(picture.name)
}

async fn start(desk: &Desk) {
    assert!(desk.service.new_picture(None).await.unwrap().is_none());
}

const OLD: &str = "100APPLE/IMG_0001.PNG";
const FIRST: &str = "100APPLE/IMG_0002.PNG";
const SECOND: &str = "100APPLE/IMG_0003.PNG";

#[tokio::test]
async fn only_what_comes_after_the_start_is_new() {
    let desk = Desk::new();
    desk.connect().await;
    desk.iphone.take_screenshot();
    start(&desk).await;
    assert_eq!(next(&desk, &[]).await, None);

    desk.iphone.take_screenshot();
    desk.iphone.take_screenshot();

    assert_eq!(next(&desk, &[]).await.as_deref(), Some(FIRST));
    // The answer may get lost on its way, so only the interface knows what it has.
    assert_eq!(next(&desk, &[]).await.as_deref(), Some(FIRST));
    assert_eq!(next(&desk, &[FIRST]).await.as_deref(), Some(SECOND));
    assert_eq!(next(&desk, &[FIRST, SECOND]).await, None);
    assert_eq!(next(&desk, &[SECOND, OLD]).await.as_deref(), Some(FIRST));

    start(&desk).await;
    assert_eq!(next(&desk, &[]).await, None);
}

/// Another iPhone may have taken the place of the one where the interface started to look.
#[tokio::test]
async fn without_a_start_everything_is_old() {
    let desk = Desk::new();
    desk.connect().await;
    desk.iphone.take_screenshot();

    assert_eq!(next(&desk, &[]).await, None);
    desk.iphone.take_screenshot();
    assert_eq!(next(&desk, &[]).await.as_deref(), Some(FIRST));
}

#[tokio::test]
async fn a_picture_that_is_not_of_the_screen_does_not_stop_the_others() {
    let desk = Desk::new();
    desk.connect().await;
    start(&desk).await;
    desk.iphone.save_picture();
    desk.iphone.take_screenshot();

    assert_eq!(next(&desk, &[]).await.as_deref(), Some(FIRST));
    assert_eq!(next(&desk, &[FIRST]).await, None);
}

/// Who holds the iPhone to take a screenshot may take it off the cable.
#[tokio::test]
async fn what_was_taken_without_the_cable_is_new_too() {
    let desk = Desk::new();
    desk.connect().await;
    desk.iphone.take_screenshot();
    start(&desk).await;

    desk.iphone.set_connected(false);
    let away = desk.service.new_picture(Some(Vec::new())).await;
    desk.iphone.take_screenshot();
    desk.iphone.set_connected(true);

    assert_eq!(away.unwrap_err().code, "device.disconnected");
    assert_eq!(next(&desk, &[]).await.as_deref(), Some(FIRST));
    desk.connect().await;
    assert_eq!(next(&desk, &[]).await.as_deref(), Some(FIRST));
    desk.service.refresh().await.unwrap();
    assert_eq!(next(&desk, &[]).await.as_deref(), Some(FIRST));
}

#[tokio::test]
async fn a_screenshot_that_is_not_all_there_waits_for_the_next_look() {
    let desk = Desk::new();
    desk.connect().await;
    start(&desk).await;
    desk.iphone.add_fault(Fault::SavesScreenshotsLate);
    desk.iphone.take_screenshot();

    assert_eq!(next(&desk, &[]).await, None);
    assert_eq!(next(&desk, &[]).await.as_deref(), Some(OLD));
}

/// Without knowing what was there, everything would look new.
#[tokio::test]
async fn photos_out_of_reach_do_not_count_as_a_start() {
    let desk = Desk::new();
    desk.connect().await;
    desk.iphone.take_screenshot();
    desk.iphone.add_fault(Fault::HidesPhotos);
    let hidden = desk.service.new_picture(None).await.unwrap_err();
    desk.iphone.clear_faults();

    assert_eq!(hidden.code, "device.refused");
    assert_eq!(next(&desk, &[]).await, None);
}

#[tokio::test]
async fn needs_an_iphone() {
    let error = Desk::new().service.new_picture(None).await;

    assert_eq!(error.unwrap_err().code, "service.noIphone");
}

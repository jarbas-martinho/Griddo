//! Reads a real iPhone, without changing anything on it.
//!
//! It needs an iPhone on the cable, unlocked and trusting this computer, so it only runs when
//! asked for:
//!
//! ```text
//! cargo test -p griddo-device --test real_iphone -- --ignored --nocapture reads_everything
//! ```
//!
//! It prints times and counts, never names: what someone keeps on an iPhone is personal.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::{Duration, Instant};

use griddo_core::device::{DeviceGateway, Readiness};
use griddo_device::{UsbConfig, UsbGateway};
use plist::Value;

/// Enough apps to see how long it takes to measure them.
const MEASURED_APPS: usize = 10;
const PNG_SIGNATURE: &[u8] = b"\x89PNG";

/// Waits for an answer and says how long it took.
async fn timed<T>(what: &str, answer: impl Future<Output = T>) -> T {
    let start = Instant::now();
    let answer = answer.await;
    println!("{what}: {} ms", start.elapsed().as_millis());
    answer
}

/// Ids of the icons on the screens and inside the folders.
fn icon_ids(items: &[Value], found: &mut Vec<String>) {
    for item in items {
        match item {
            Value::Array(items) => icon_ids(items, found),
            Value::Dictionary(fields) => match fields.get("iconLists") {
                Some(Value::Array(pages)) => icon_ids(pages, found),
                _ => found.extend(
                    fields
                        .get("displayIdentifier")
                        .and_then(Value::as_string)
                        .map(str::to_owned),
                ),
            },
            _ => {}
        }
    }
}

/// For a person to compare with what the iPhone shows in Settings, Battery. Write down the model,
/// the version of iOS and any difference of unit or meaning, and nothing that names the iPhone.
#[tokio::test]
#[ignore = "needs an iPhone on the cable"]
async fn tells_about_its_battery() {
    let gateway = UsbGateway::new(UsbConfig::default());
    let devices = gateway.devices().await.unwrap();
    let mut ready = devices.iter();
    let device = ready
        .find(|device| device.readiness == Readiness::Ready)
        .expect("an unlocked iPhone that trusts this computer");
    let probe = timed("battery", gateway.probe_battery(&device.id)).await;
    println!("{:?}", probe.unwrap());
}

#[tokio::test]
#[ignore = "needs an iPhone on the cable"]
async fn reads_everything_that_griddo_uses() {
    let gateway = UsbGateway::new(UsbConfig::default());
    let devices = timed("find", gateway.devices()).await.unwrap();
    let device = devices
        .iter()
        .find(|device| device.readiness == Readiness::Ready)
        .expect("an unlocked iPhone that trusts this computer");
    let session = timed("connect", gateway.connect(&device.id)).await.unwrap();

    let info = timed("info", session.info()).await.unwrap();
    println!("iOS {} on {}", info.ios_version, info.product_type);

    let condition = timed("condition", session.condition()).await.unwrap();
    println!("{condition:?}");

    let grid = timed("grid", session.grid()).await.unwrap();
    println!("{} columns by {} rows", grid.columns, grid.rows);

    let state = timed("screens", session.read_icon_state()).await.unwrap();
    assert_eq!(
        timed("screens again", session.read_icon_state())
            .await
            .unwrap(),
        state,
        "nothing changed between two readings"
    );
    println!("{} screens", state.pages().len());

    let apps = timed("apps", session.apps()).await.unwrap();
    let offloaded = apps.iter().filter(|app| app.offloaded).count();
    let with_genre = apps.iter().filter(|app| !app.genres.is_empty()).count();
    println!(
        "{} apps, {offloaded} offloaded, {with_genre} with a genre",
        apps.len()
    );
    assert!(apps.len() > offloaded);

    let chosen: Vec<_> = apps
        .iter()
        .filter(|app| !app.offloaded)
        .take(MEASURED_APPS)
        .map(|app| app.bundle_id.clone())
        .collect();
    let sizes = timed("data sizes", session.data_sizes(&chosen))
        .await
        .unwrap();
    println!("{} of {} measured", sizes.len(), chosen.len());
    assert!(sizes.keys().all(|id| chosen.contains(id)));

    let mut ids = Vec::new();
    icon_ids(state.dock(), &mut ids);
    for page in state.pages() {
        icon_ids(page, &mut ids);
    }
    let icons = timed("icons", async {
        let mut icons = Vec::new();
        for id in &ids {
            icons.extend(session.icon_png(id).await);
        }
        icons
    })
    .await;
    println!("{} icons out of {}", icons.len(), ids.len());
    assert!(icons.iter().all(|png| png.starts_with(PNG_SIGNATURE)));

    let picture = timed("first screen", session.first_screen_png());
    let picture = picture.await.unwrap();
    println!("a picture of the first screen: {}", picture.is_some());
    assert!(picture.is_none_or(|png| png.starts_with(PNG_SIGNATURE)));

    let names = timed("list of screenshots", session.screenshots());
    println!("{} of them", names.await.unwrap().len());
}

/// How long the person has to take a screenshot, and how often to look for it.
const PATIENCE: Duration = Duration::from_secs(90);
const PAUSE: Duration = Duration::from_millis(250);

#[tokio::test]
#[ignore = "needs an iPhone on the cable, and somebody to take a screenshot"]
async fn a_new_screenshot_arrives_by_itself() {
    let gateway = UsbGateway::new(UsbConfig::default());
    let devices = gateway.devices().await.unwrap();
    let device = devices
        .iter()
        .find(|device| device.readiness == Readiness::Ready)
        .expect("an unlocked iPhone that trusts this computer");
    let session = gateway.connect(&device.id).await.unwrap();
    let old = session.screenshots().await.unwrap();
    println!("take a screenshot now");

    let start = Instant::now();
    let name = loop {
        let names = session.screenshots().await.unwrap();
        if let Some(name) = names.into_iter().find(|name| !old.contains(name)) {
            break name;
        }
        assert!(start.elapsed() < PATIENCE, "no screenshot arrived");
        tokio::time::sleep(PAUSE).await;
    };
    let png = loop {
        if let Some(png) = timed("read", session.screenshot_png(&name)).await.unwrap() {
            break png;
        }
        println!("still being saved");
        assert!(start.elapsed() < PATIENCE, "it never became whole");
        tokio::time::sleep(PAUSE).await;
    };

    println!("{} KB", png.len() / 1024);
    assert!(png.starts_with(PNG_SIGNATURE));
}

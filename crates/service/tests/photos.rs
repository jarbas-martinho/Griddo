//! The photos of the open iPhone, as the interface asks for them.

#![allow(clippy::unwrap_used)]

mod common;

use std::{path::Path, sync::Arc, time::Duration};

use common::Desk;
use griddo_core::device::DeviceId;
use griddo_media::{AnalysisStep, MediaId};
use griddo_service::{Event, PhotosStep, PhotosView};
use griddo_simulator::{Fault, SimulatedIphone};
use pretty_assertions::assert_eq;
use tempfile::TempDir;

fn id_of(view: &PhotosView, name: &str) -> MediaId {
    let mut files = view.files.iter();
    files.find(|file| file.name == name).unwrap().id.clone()
}

fn is_there(folder: &Path, file: &str) -> bool {
    folder.join(file).is_file()
}

#[tokio::test]
async fn nothing_is_read_until_the_person_asks() {
    let desk = Desk::new();
    desk.connect().await;
    assert_eq!(desk.service.photos().await.unwrap(), None);
    assert_eq!(desk.iphone.media_reads(), 0);
    let mut events = desk.service.events();
    let view = desk.service.analyze_photos().await.unwrap();
    assert!(view.files.len() > 10 && view.repeated.is_none());
    let step = PhotosStep::Analyzing {
        step: AnalysisStep::Listing,
    };
    assert_eq!(events.try_recv().unwrap(), Event::Photos { step });
    assert_eq!(desk.service.photos().await.unwrap(), Some(view));
}

#[tokio::test]
async fn it_copies_only_to_the_folder_that_was_chosen() {
    let desk = Desk::new();
    desk.connect().await;
    let view = desk.service.analyze_photos().await.unwrap();
    let live = vec![id_of(&view, "IMG_1001.HEIC")];
    let export = desk.service.export_photos(live.clone(), true, false).await;
    assert_eq!(export.unwrap_err().code, "photos.noFolder");

    let folder = TempDir::new().unwrap();
    desk.service.set_export_folder(folder.path().to_owned());
    let report = desk.service.export_photos(live, true, false).await.unwrap();
    assert_eq!(report.exported.len(), 2);
    assert!(is_there(folder.path(), "2025/2025-12/IMG_1001.HEIC"));
    assert!(is_there(folder.path(), "2025/2025-12/IMG_1001.MOV"));
}

#[tokio::test]
async fn repeated_files_and_previews_come_when_asked() {
    let desk = Desk::new();
    desk.connect().await;
    let view = desk.service.analyze_photos().await.unwrap();
    let view = desk.service.find_repeated().await.unwrap_or(view);
    assert_eq!(view.repeated.as_ref().unwrap()[0].members.len(), 3);
    let photo = id_of(&view, "IMG_1002.JPG");
    let shown = desk.service.photo_preview(photo).await.unwrap().unwrap();
    assert!(shown.starts_with("data:image/jpeg;base64,"));
    let heic = id_of(&view, "IMG_1001.HEIC");
    assert_eq!(desk.service.photo_preview(heic).await.unwrap(), None);
}

#[tokio::test]
async fn another_iphone_gets_nothing_of_the_last_one() {
    let two = ["FIRST", "SECOND"].map(|id| {
        let iphone = SimulatedIphone::demo(Duration::ZERO);
        iphone.on_a_cable(id, "iPhone de teste").into_shared()
    });
    let desk = Desk::with(two.clone());
    let connect = async |id: &str| desk.service.connect(DeviceId::new(id)).await.unwrap();
    connect("FIRST").await;
    let view = desk.service.analyze_photos().await.unwrap();
    // The same one again changes nothing.
    connect("FIRST").await;
    assert!(desk.service.photos().await.unwrap().is_some());
    connect("SECOND").await;
    assert_eq!(desk.service.photos().await.unwrap(), None);
    let old = desk.service.photo_preview(id_of(&view, "IMG_1002.JPG"));
    assert_eq!(old.await.unwrap_err().code, "photos.noAnalysis");

    // An analysis that is going on when the iPhone changes leaves nothing behind.
    two[1].set_delay(Duration::from_millis(20));
    let service = Arc::clone(&desk.service);
    let analysis = tokio::spawn(async move { service.analyze_photos().await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    connect("FIRST").await;
    assert_eq!(analysis.await.unwrap().unwrap_err().code, "photos.stopped");
    assert_eq!(desk.service.photos().await.unwrap(), None);
    desk.service.analyze_photos().await.unwrap();
}

#[tokio::test]
async fn the_screens_go_on_during_an_analysis_that_can_be_stopped() {
    let desk = Desk::new();
    desk.connect().await;
    desk.iphone.set_delay(Duration::from_millis(20));
    let service = Arc::clone(&desk.service);
    let analysis = tokio::spawn(async move { service.analyze_photos().await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let again = desk.service.analyze_photos().await;
    assert_eq!(again.unwrap_err().code, "service.busy");
    desk.service.undo().await.unwrap();
    desk.service.stop_photos().await.unwrap();
    let view = analysis.await.unwrap().unwrap();
    assert_eq!(view.stopped_by.as_deref(), Some("photos.stopped"));
}

#[tokio::test]
async fn a_cable_that_comes_back_lets_the_export_go_on() {
    let desk = Desk::new();
    desk.connect().await;
    let view = desk.service.analyze_photos().await.unwrap();
    let ids = ["IMG_1002.JPG", "IMG_1003.JPG"].map(|name| id_of(&view, name));
    let folder = TempDir::new().unwrap();
    desk.service.set_export_folder(folder.path().to_owned());
    let reads = desk.iphone.media_reads();
    desk.iphone.add_fault(Fault::DropsAfterMedia(reads + 3));
    let export = desk.service.export_photos(ids.to_vec(), true, true).await;
    let report = export.unwrap();
    assert_eq!(report.stopped_by.as_deref(), Some("device.disconnected"));
    assert_eq!((report.exported.len(), report.left.len()), (1, 1));

    desk.iphone.clear_faults();
    desk.iphone.set_connected(true);
    let export = desk.service.export_photos(ids.to_vec(), true, true).await;
    let report = export.unwrap();
    assert_eq!((report.exported.len(), report.there.len()), (1, 1));
    assert_eq!(report.stopped_by, None);
}

//! What Griddo finds among the photos.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::{LIMITS, analyze, connect, find, iphone, live, shot, try_analyze};
use griddo_core::device::DeviceError;
use griddo_media::{AnalysisStep, Format, GroupKind, Kind, Library, MediaError, Stop};
use griddo_simulator::{Fault, SimulatedIphone, SimulatedMedia};
use pretty_assertions::assert_eq;

const PHOTO: &str = "100APPLE/IMG_0001.JPG";
const VIDEO: &str = "100APPLE/IMG_0002.MOV";

fn photo() -> SimulatedMedia {
    SimulatedMedia::jpeg(&shot("2026:10:05 14:03:11"))
}

#[tokio::test]
async fn each_format_is_told_by_what_is_in_the_file() {
    let taken = shot("2026:10:05 14:03:11");
    let iphone = iphone(&[
        ("100APPLE/IMG_0001.HEIC", photo()),
        ("100APPLE/IMG_0002.JPG", SimulatedMedia::heic(&taken)),
        ("100APPLE/IMG_0003.JPG", SimulatedMedia::mov(&taken)),
        ("100APPLE/IMG_0004.MOV", SimulatedMedia::mp4(&taken)),
        (
            "100APPLE/IMG_0005.JPG",
            SimulatedMedia::screenshot(&taken).unwrap(),
        ),
        ("100APPLE/IMG_0006.AAE", SimulatedMedia::adjustments()),
        ("100APPLE/IMG_0007.JPG", SimulatedMedia::of(b"not a photo")),
        ("100APPLE/IMG_0008.JPG", SimulatedMedia::of(b"")),
    ]);
    let library = analyze(&*connect(&iphone).await).await;
    let formats: Vec<_> = library.files().iter().map(|media| media.format).collect();
    assert_eq!(
        formats,
        [
            Format::Jpeg,
            Format::Heic,
            Format::Mov,
            Format::Mp4,
            Format::Png,
            Format::Adjustments,
            Format::Other,
            Format::Other,
        ]
    );
    for media in &library.files()[..5] {
        let taken = media.taken.unwrap().to_string();
        assert!(taken.starts_with("2026-10-05 14:03:11"), "{taken}");
        assert!(media.is_whole, "{:?}", media.format);
    }
    let screenshots: Vec<_> = library
        .files()
        .iter()
        .filter(|media| media.is_screenshot)
        .map(|media| media.format)
        .collect();
    assert_eq!(screenshots, [Format::Png]);
    assert_eq!(library.files()[6].format.kind(), Kind::Unknown);
    assert!(library.files()[7].taken.is_none());
}

#[tokio::test]
async fn a_live_photo_is_told_by_its_content_and_never_by_its_name() {
    let iphone = iphone(&[
        ("100APPLE/IMG_0001.HEIC", SimulatedMedia::heic(&live("ONE"))),
        ("100APPLE/IMG_0001.MOV", SimulatedMedia::mov(&live("ONE"))),
        // The same name in another folder, and a video that is only a neighbour.
        ("101APPLE/IMG_0001.HEIC", SimulatedMedia::heic(&live("TWO"))),
        ("101APPLE/IMG_0001.MOV", SimulatedMedia::mov(&shot(""))),
        ("101APPLE/IMG_0002.MOV", SimulatedMedia::mov(&live("TWO"))),
    ]);
    let library = analyze(&*connect(&iphone).await).await;
    let groups: Vec<(GroupKind, bool, Vec<&str>)> = library
        .groups()
        .iter()
        .map(|group| {
            let files = library.files().iter();
            let members = files.filter(|media| group.members.contains(&media.id));
            let members = members.map(|media| media.path()).collect();
            (group.kind, group.incomplete, members)
        })
        .collect();
    assert_eq!(
        groups,
        [
            (
                GroupKind::LivePhoto,
                false,
                vec!["100APPLE/IMG_0001.HEIC", "100APPLE/IMG_0001.MOV"]
            ),
            (
                GroupKind::LivePhoto,
                false,
                vec!["101APPLE/IMG_0001.HEIC", "101APPLE/IMG_0002.MOV"]
            ),
        ]
    );
    let alone = &find(&library, "101APPLE/IMG_0001.MOV").id;
    assert!(library.group_of(alone).is_none());
}

#[tokio::test]
async fn half_of_a_live_photo_and_changes_without_a_photo_are_incomplete() {
    let iphone = iphone(&[
        ("100APPLE/IMG_0001.HEIC", SimulatedMedia::heic(&live("ONE"))),
        ("100APPLE/IMG_0002.JPG", photo()),
        ("100APPLE/IMG_0002.AAE", SimulatedMedia::adjustments()),
        ("100APPLE/IMG_E0002.JPG", photo()),
        ("100APPLE/IMG_0003.AAE", SimulatedMedia::adjustments()),
    ]);
    let library = analyze(&*connect(&iphone).await).await;
    let groups = library.groups().iter();
    let groups: Vec<_> = groups
        .map(|group| (group.kind, group.members.len(), group.incomplete))
        .collect();
    assert_eq!(
        groups,
        [
            (GroupKind::LivePhoto, 1, true),
            (GroupKind::Edited, 3, false),
            (GroupKind::Edited, 1, true),
        ]
    );
}

#[tokio::test]
async fn a_file_that_did_not_finish_arriving_is_not_whole() {
    let taken = shot("2026:10:05 14:03:11");
    let iphone = iphone(&[
        ("100APPLE/IMG_0001.MOV", SimulatedMedia::mov(&taken)),
        (
            "100APPLE/IMG_0002.MOV",
            SimulatedMedia::mov(&taken).without_its_end(),
        ),
        (
            "100APPLE/IMG_0003.PNG",
            SimulatedMedia::screenshot(&taken)
                .unwrap()
                .without_its_end(),
        ),
        (
            "100APPLE/IMG_0004.HEIC",
            SimulatedMedia::heic(&taken).without_its_end(),
        ),
    ]);
    let library = analyze(&*connect(&iphone).await).await;
    let whole: Vec<_> = library.files().iter().map(|media| media.is_whole).collect();
    assert_eq!(whole, [true, false, false, false]);
}

#[tokio::test]
async fn only_the_same_content_is_repeated() {
    let other = SimulatedMedia::jpeg(&shot("2026:10:05 14:03:12"));
    let iphone = iphone(&[
        (PHOTO, photo().with_size(50_000)),
        ("100APPLE/IMG_0002.JPG", photo().with_size(50_000)),
        // The same size, and one other second.
        ("100APPLE/IMG_0003.JPG", other.with_size(50_000)),
        // The same name, and another content.
        ("101APPLE/IMG_0001.JPG", photo().with_size(50_001)),
    ]);
    let session = connect(&iphone).await;
    let mut library = analyze(&*session).await;
    assert_eq!(library.repeated(), None);
    let stop = Stop::default();
    let looking = library.find_repeated(&*session, LIMITS, &stop, &|_| ());
    looking.await.unwrap();
    let repeated = library.repeated().unwrap();
    assert_eq!(repeated.len(), 1);
    assert_eq!(repeated[0].extra_bytes(), 50_000);
    let expected = [PHOTO, "100APPLE/IMG_0002.JPG"].map(|path| find(&library, path).id.clone());
    assert_eq!(repeated[0].members, expected);
}

#[tokio::test]
async fn a_file_that_changes_while_it_is_compared_is_not_repeated() {
    let iphone = iphone(&[(PHOTO, photo()), ("100APPLE/IMG_0002.JPG", photo())]);
    let session = connect(&iphone).await;
    let mut library = analyze(&*session).await;
    iphone.add_fault(Fault::ChangesMedia(PHOTO.into()));
    let stop = Stop::default();
    let looking = library.find_repeated(&*session, LIMITS, &stop, &|_| ());
    looking.await.unwrap();
    assert_eq!(library.repeated().unwrap(), []);
}

#[tokio::test]
async fn a_large_video_is_not_read_to_know_what_it_is() {
    let video = SimulatedMedia::mov(&live("ONE")).with_size(6_000_000_000);
    let iphone = iphone(&[(VIDEO, video)]);
    let library = analyze(&*connect(&iphone).await).await;
    let video = &library.files()[0];
    assert_eq!(video.bytes(), 6_000_000_000);
    assert!(video.is_whole && video.taken.is_some());
    assert_eq!(video.seconds, Some(3));
    assert!(!video.has_preview(LIMITS));
    assert!(iphone.media_reads() < 12);
}

#[tokio::test]
async fn one_file_that_cannot_be_read_does_not_stop_the_others() {
    let iphone = iphone(&[(PHOTO, photo()), (VIDEO, SimulatedMedia::mov(&shot("")))]);
    iphone.add_fault(Fault::RefusesMedia(PHOTO.into()));
    let analysis = try_analyze(&*connect(&iphone).await).await.unwrap();
    assert_eq!(analysis.unreadable, 1);
    assert_eq!(analysis.library.files().len(), 1);
}

#[tokio::test]
async fn what_was_seen_before_the_cable_went_out_stays() {
    let files: Vec<_> = (1..=5)
        .map(|number| (format!("100APPLE/IMG_000{number}.JPG"), photo()))
        .collect();
    let files: Vec<_> = files
        .iter()
        .map(|(path, media)| (path.as_str(), media.clone()))
        .collect();
    for reads in 0..5 {
        let iphone = iphone(&files);
        iphone.add_fault(Fault::DropsAfterMedia(reads));
        let analysis = try_analyze(&*connect(&iphone).await).await.unwrap();
        assert!(analysis.library.files().len() <= reads as usize);
        assert!(matches!(
            analysis.stopped_by,
            Some(MediaError::Device(DeviceError::Disconnected))
        ));
    }
}

#[tokio::test]
async fn it_stops_when_asked_even_in_the_middle_of_a_slow_answer() {
    let iphone = SimulatedIphone::demo(Duration::from_secs(60));
    let stop = Stop::default();
    let session = connect(&iphone).await;
    let looking = Library::analyze(&*session, "a", &stop, &|_| ());
    let (ended, ()) = tokio::join!(looking, async {
        tokio::task::yield_now().await;
        stop.ask();
    });
    assert!(matches!(ended, Err(MediaError::Stopped)));
}

#[tokio::test]
async fn an_analysis_that_was_stopped_keeps_what_it_saw() {
    let iphone = iphone(&[(PHOTO, photo()), (VIDEO, SimulatedMedia::mov(&shot("")))]);
    let session = connect(&iphone).await;
    let stop = Stop::default();
    let progress = |step| {
        if matches!(step, AnalysisStep::Looking { number: 1, .. }) {
            stop.ask();
        }
    };
    let analysis = Library::analyze(&*session, "a", &stop, &progress);
    let analysis = analysis.await.unwrap();
    assert_eq!(analysis.library.files().len(), 1);
    assert!(matches!(analysis.stopped_by, Some(MediaError::Stopped)));
}

#[tokio::test]
async fn a_photo_shows_the_small_picture_inside_it() {
    let iphone = iphone(&[
        (PHOTO, photo().with_size(5_000_000)),
        (
            "100APPLE/IMG_0002.PNG",
            SimulatedMedia::screenshot(&shot("")).unwrap(),
        ),
        ("100APPLE/IMG_0003.HEIC", SimulatedMedia::heic(&shot(""))),
    ]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let show = async |path| {
        let id = &find(&library, path).id;
        library.preview(&*session, id, LIMITS).await.unwrap()
    };
    let (format, picture) = show(PHOTO).await.unwrap();
    assert_eq!(format, "image/jpeg");
    assert!(picture.starts_with(b"\xff\xd8") && picture.len() < 10_000);
    assert_eq!(show("100APPLE/IMG_0002.PNG").await.unwrap().0, "image/png");
    assert_eq!(show("100APPLE/IMG_0003.HEIC").await, None);
}

#[tokio::test]
async fn the_ids_of_one_analysis_are_no_good_in_another() {
    let iphone = iphone(&[(PHOTO, photo())]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let stop = Stop::default();
    let other = Library::analyze(&*session, "b", &stop, &|_| ());
    let id = other.await.unwrap().library.files()[0].id.clone();
    let shown = library.preview(&*session, &id, LIMITS).await;
    assert!(matches!(shown, Err(MediaError::UnknownMedia)));
}

#[tokio::test]
async fn the_demonstration_has_something_of_each_kind() {
    let iphone = SimulatedIphone::demo(Duration::ZERO);
    let session = connect(&iphone).await;
    let mut library = analyze(&*session).await;
    let has = |format| library.files().iter().any(|media| media.format == format);
    for format in [
        Format::Jpeg,
        Format::Png,
        Format::Heic,
        Format::Mov,
        Format::Mp4,
        Format::Adjustments,
    ] {
        assert!(has(format), "{format:?}");
    }
    assert!(library.files().iter().all(|media| media.is_whole));
    assert!(library.files().iter().any(|media| media.taken.is_none()));
    assert!(library.groups().iter().any(|group| group.incomplete));
    let stop = Stop::default();
    let looking = library.find_repeated(&*session, LIMITS, &stop, &|_| ());
    looking.await.unwrap();
    assert_eq!(library.repeated().unwrap()[0].members.len(), 3);
}

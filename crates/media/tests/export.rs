//! Copies of the photos on the computer.

#![allow(clippy::unwrap_used)]

mod common;

use std::{
    fs, io,
    io::Write,
    path::Path,
    sync::{
        LazyLock,
        atomic::{AtomicU64, Ordering},
    },
};

use common::{LIMITS, analyze, connect, files_in, find, iphone, live, shot};
use griddo_core::device::{DeviceId, DeviceSession};
use griddo_media::{
    Drive, ExportOptions, ExportReport, Library, MediaId, Output, OwnDrive, Stop, export,
};
use griddo_simulator::{Fault, SimulatedMedia};
use pretty_assertions::assert_eq;
use tempfile::TempDir;

const ONE: &str = "100APPLE/IMG_0001.JPG";
const TWO: &str = "100APPLE/IMG_0002.JPG";
const LIST: &str = ".griddo-export.json";

fn photo(second: u32) -> SimulatedMedia {
    SimulatedMedia::jpeg(&shot(&format!("2026:10:05 14:03:{second:02}"))).with_size(30_000)
}

fn this_iphone() -> &'static DeviceId {
    static ID: LazyLock<DeviceId> = LazyLock::new(common::id);
    &ID
}

fn options(folder: &Path) -> ExportOptions<'_> {
    ExportOptions {
        device: this_iphone(),
        drive: &OwnDrive,
        folder,
        no_date: "Sem data",
        with_the_rest: true,
        keep_list: false,
        limits: LIMITS,
    }
}

async fn copy(
    session: &dyn DeviceSession,
    library: &Library,
    paths: &[&str],
    options: ExportOptions<'_>,
) -> ExportReport {
    let ids: Vec<MediaId> = paths
        .iter()
        .map(|path| find(library, path).id.clone())
        .collect();
    let stop = Stop::default();
    let copying = export(session, library, &ids, options, &stop, &|_| ());
    copying.await.unwrap()
}

/// The content of a file of the iPhone.
async fn original(session: &dyn DeviceSession, path: &str) -> Vec<u8> {
    let size = session.media_file(path).await.unwrap().size;
    let size = u32::try_from(size).unwrap();
    session.read_media(path, 0, size).await.unwrap()
}

#[tokio::test]
async fn copies_go_by_year_and_month_and_are_the_same_as_the_originals() {
    let iphone = iphone(&[
        (ONE, photo(1)),
        (TWO, SimulatedMedia::jpeg(&shot(""))),
        ("101APPLE/IMG_0001.JPG", photo(2)),
    ]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let folder = TempDir::new().unwrap();
    let all = [ONE, TWO, "101APPLE/IMG_0001.JPG"];
    let report = copy(&*session, &library, &all, options(folder.path())).await;
    // Two folders of the iPhone may have the same names.
    let expected = [
        "2026/2026-10/IMG_0001 (2).JPG",
        "2026/2026-10/IMG_0001.JPG",
        "Sem data/IMG_0002.JPG",
    ];
    assert_eq!(files_in(folder.path()), expected);
    assert_eq!(report.exported.len(), 3);
    assert_eq!(report.stopped_by, None);
    for (file, path) in report.exported.iter().zip([ONE, TWO, all[2]]) {
        let copy = fs::read(folder.path().join(&file.file)).unwrap();
        assert!(copy == original(&*session, path).await, "{path}");
    }
}

#[tokio::test]
async fn nothing_in_the_folder_is_ever_changed() {
    let iphone = iphone(&[(ONE, photo(1))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let folder = TempDir::new().unwrap();
    let month = folder.path().join("2026/2026-10");
    fs::create_dir_all(&month).unwrap();
    fs::write(month.join("IMG_0001.JPG"), "of the person").unwrap();
    fs::create_dir(month.join("IMG_0001 (2).JPG")).unwrap();
    copy(&*session, &library, &[ONE], options(folder.path())).await;
    let kept = fs::read_to_string(month.join("IMG_0001.JPG")).unwrap();
    assert_eq!(kept, "of the person");
    assert!(month.join("IMG_0001 (3).JPG").is_file());
}

#[tokio::test]
async fn a_live_photo_goes_whole_and_keeps_one_name() {
    let (photo, video) = ("100APPLE/IMG_0001.HEIC", "100APPLE/IMG_0001.MOV");
    let iphone = iphone(&[
        (photo, SimulatedMedia::heic(&live("ONE"))),
        (video, SimulatedMedia::mov(&live("ONE"))),
    ]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let folder = TempDir::new().unwrap();
    let month = folder.path().join("2026/2026-10");
    fs::create_dir_all(&month).unwrap();
    fs::write(month.join("IMG_0001.MOV"), "another video").unwrap();
    copy(&*session, &library, &[photo], options(folder.path())).await;
    assert!(month.join("IMG_0001 (2).HEIC").is_file());
    assert!(month.join("IMG_0001 (2).MOV").is_file());

    let alone = TempDir::new().unwrap();
    let options = ExportOptions {
        with_the_rest: false,
        ..options(alone.path())
    };
    copy(&*session, &library, &[photo], options).await;
    assert_eq!(files_in(alone.path()), ["2026/2026-10/IMG_0001.HEIC"]);
}

#[tokio::test]
async fn what_is_there_already_is_not_copied_twice() {
    let iphone = iphone(&[(ONE, photo(1))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let folder = TempDir::new().unwrap();
    copy(&*session, &library, &[ONE], options(folder.path())).await;
    let report = copy(&*session, &library, &[ONE], options(folder.path())).await;
    assert_eq!((report.exported.len(), report.there.len()), (0, 1));
    assert_eq!(files_in(folder.path()).len(), 1);
}

#[tokio::test]
async fn with_a_list_the_next_export_reads_only_what_is_new() {
    let iphone = iphone(&[(ONE, photo(1)), (TWO, photo(2))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let folder = TempDir::new().unwrap();
    let options = ExportOptions {
        keep_list: true,
        ..options(folder.path())
    };
    copy(&*session, &library, &[ONE], options.clone()).await;
    let list = fs::read_to_string(folder.path().join(LIST)).unwrap();
    assert!(!list.contains(this_iphone().as_str()) && !list.contains("100APPLE"));

    let before = iphone.media_reads();
    let report = copy(&*session, &library, &[ONE], options.clone()).await;
    assert_eq!((report.there.len(), iphone.media_reads()), (1, before));

    // The copy was changed, so it does not count.
    let file = folder.path().join("2026/2026-10/IMG_0001.JPG");
    fs::write(&file, "changed by the person").unwrap();
    let report = copy(&*session, &library, &[ONE, TWO], options).await;
    assert_eq!(report.exported.len(), 2);
    assert_eq!(fs::read_to_string(file).unwrap(), "changed by the person");
}

#[tokio::test]
async fn the_list_of_one_iphone_says_nothing_about_another() {
    let iphone = iphone(&[(ONE, photo(1))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let folder = TempDir::new().unwrap();
    let options = ExportOptions {
        keep_list: true,
        ..options(folder.path())
    };
    copy(&*session, &library, &[ONE], options.clone()).await;
    let before = iphone.media_reads();
    let ids = [library.files()[0].id.clone()];
    let (other, stop) = (DeviceId::new("OTHER"), Stop::default());
    let options = ExportOptions {
        device: &other,
        ..options
    };
    let copying = export(&*session, &library, &ids, options, &stop, &|_| ());
    copying.await.unwrap();
    assert!(iphone.media_reads() > before);
}

#[tokio::test]
async fn a_list_that_makes_no_sense_is_put_aside() {
    let iphone = iphone(&[(ONE, photo(1))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join(LIST), "{ half of a li").unwrap();
    let options = ExportOptions {
        keep_list: true,
        ..options(folder.path())
    };
    let report = copy(&*session, &library, &[ONE], options).await;
    assert_eq!((report.exported.len(), report.list_failed), (1, false));
    let aside = folder.path().join(".griddo-export.unread-1.json");
    assert_eq!(fs::read_to_string(aside).unwrap(), "{ half of a li");
}

#[tokio::test]
async fn an_original_that_changes_is_not_copied() {
    let iphone = iphone(&[(ONE, photo(1)), (TWO, photo(2))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    iphone.add_fault(Fault::ChangesMedia(ONE.into()));
    let folder = TempDir::new().unwrap();
    let report = copy(&*session, &library, &[ONE, TWO], options(folder.path())).await;
    assert_eq!(report.failed[0].code, "photos.sourceChanged");
    assert_eq!(files_in(folder.path()), ["2026/2026-10/IMG_0002.JPG"]);
}

#[tokio::test]
async fn a_cable_that_goes_out_leaves_only_whole_copies() {
    let files = [(ONE, photo(1)), (TWO, photo(2))];
    // Each photo takes 30 parts to copy.
    for parts in [0, 1, 29, 30, 45, 59] {
        let iphone = iphone(&files);
        let session = connect(&iphone).await;
        let library = analyze(&*session).await;
        iphone.add_fault(Fault::DropsAfterMedia(iphone.media_reads() + parts));
        let folder = TempDir::new().unwrap();
        let report = copy(&*session, &library, &[ONE, TWO], options(folder.path())).await;
        assert_eq!(report.stopped_by, Some("device.disconnected"));
        assert_eq!(report.exported.len(), usize::from(parts >= 30));
        assert_eq!(report.exported.len() + report.left.len(), 2, "{parts}");
        assert_eq!(files_in(folder.path()).len(), report.exported.len());
    }
}

#[tokio::test]
async fn it_stops_when_asked_and_leaves_no_half_of_a_file() {
    let iphone = iphone(&[(ONE, photo(1)), (TWO, photo(2))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let ids: Vec<_> = library.files().iter().map(|file| file.id.clone()).collect();
    let folder = TempDir::new().unwrap();
    let stop = Stop::default();
    let progress = |now: griddo_media::ExportProgress| {
        if now.bytes > 40_000 {
            stop.ask();
        }
    };
    let copying = export(
        &*session,
        &library,
        &ids,
        options(folder.path()),
        &stop,
        &progress,
    );
    let report = copying.await.unwrap();
    assert_eq!(report.stopped_by, Some("photos.stopped"));
    assert_eq!((report.exported.len(), report.left.len()), (1, 1));
    assert_eq!(files_in(folder.path()), ["2026/2026-10/IMG_0001.JPG"]);
}

/// A disk with room for so many bytes.
#[derive(Debug)]
struct SmallDrive(&'static AtomicU64);

struct SmallFile(Box<dyn Output>, &'static AtomicU64);

impl Drive for SmallDrive {
    fn create(&self, path: &Path) -> io::Result<Box<dyn Output>> {
        Ok(Box::new(SmallFile(OwnDrive.create(path)?, self.0)))
    }
}

impl Write for SmallFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let left = self.1.load(Ordering::SeqCst);
        if left < bytes.len() as u64 {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.1.fetch_sub(bytes.len() as u64, Ordering::SeqCst);
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Output for SmallFile {
    fn finish(&mut self) -> io::Result<()> {
        self.0.finish()
    }
}

#[tokio::test]
async fn a_disk_that_gets_full_stops_it_and_keeps_what_is_whole() {
    static ROOM: AtomicU64 = AtomicU64::new(45_000);
    let iphone = iphone(&[(ONE, photo(1)), (TWO, photo(2))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let ids: Vec<_> = library.files().iter().map(|file| file.id.clone()).collect();
    let folder = TempDir::new().unwrap();
    let (drive, stop) = (SmallDrive(&ROOM), Stop::default());
    let options = ExportOptions {
        drive: &drive,
        ..options(folder.path())
    };
    let copying = export(&*session, &library, &ids, options, &stop, &|_| ());
    let report = copying.await.unwrap();
    assert_eq!(report.stopped_by, Some("export.noSpace"));
    assert_eq!((report.exported.len(), report.left.len()), (1, 1));
    assert_eq!(files_in(folder.path()), ["2026/2026-10/IMG_0001.JPG"]);
}

#[tokio::test]
async fn a_folder_that_went_away_stops_it() {
    let iphone = iphone(&[(ONE, photo(1))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let folder = TempDir::new().unwrap();
    let gone = folder.path().join("gone");
    let report = copy(&*session, &library, &[ONE], options(&gone)).await;
    assert_eq!(report.stopped_by, Some("export.noFolder"));
    assert!(!gone.exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_in_the_folder_leads_nowhere() {
    let iphone = iphone(&[(ONE, photo(1))]);
    let session = connect(&iphone).await;
    let library = analyze(&*session).await;
    let (folder, outside) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    std::os::unix::fs::symlink(outside.path(), folder.path().join("2026")).unwrap();
    let report = copy(&*session, &library, &[ONE], options(folder.path())).await;
    assert_eq!(report.exported, []);
    assert_eq!(files_in(outside.path()), Vec::<String>::new());
}

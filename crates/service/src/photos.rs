//! The photos of the open iPhone. They are looked at only when the person asks, and nothing about
//! them stays after the iPhone or the app is closed.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::{Duration, Instant},
};

use griddo_core::topics::Language;
use griddo_media::{
    AnalysisStep, ExportFailure, ExportOptions, Exported, Format, Group, Kind, Library, Limits,
    Media, MediaError, MediaId, OwnDrive, Repeated, export,
};
use serde::Serialize;
use time::macros::format_description;

use crate::{
    event::{Event, PhotosStep},
    failure::{Failure, ServiceError},
    file::data_url,
    job::Job,
    service::{Change, Open, Service},
    settings::PhotoSettings,
};

/// An interface that draws every step of thousands would do nothing else.
const BETWEEN_STEPS: Duration = Duration::from_millis(100);

#[derive(Debug, Default)]
pub(crate) struct Photos {
    job: Job,
    album: RwLock<Option<Arc<Album>>>,
    /// Where the copies go. Only the window of the system says it, never a request.
    folder: RwLock<Option<PathBuf>>,
}

/// What an analysis found.
#[derive(Clone, Debug)]
struct Album {
    library: Library,
    unreadable: usize,
    stopped_by: Option<String>,
}

impl Photos {
    /// Forgets the photos of the iPhone that was open.
    pub(crate) fn leave(&self) {
        self.job.leave();
        self.keep(None);
    }

    fn keep(&self, album: Option<Arc<Album>>) {
        *self.album.write().unwrap_or_else(PoisonError::into_inner) = album;
    }

    fn album(&self) -> Result<Arc<Album>, ServiceError> {
        let album = self.album.read().unwrap_or_else(PoisonError::into_inner);
        album.clone().ok_or(ServiceError::NoAnalysis)
    }

    fn folder(&self) -> Option<PathBuf> {
        let folder = self.folder.read().unwrap_or_else(PoisonError::into_inner);
        folder.clone()
    }
}

/// A photo, a video or what goes with one.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PhotoView {
    pub id: MediaId,
    pub name: String,
    /// The folder on the iPhone, which tells two files with the same name apart.
    pub folder: String,
    pub format: Format,
    pub kind: Kind,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub bytes: u64,
    /// Such as `2026-10-05T14:03:11`, as the clock showed it.
    pub taken: Option<String>,
    pub seconds: Option<u32>,
    pub screenshot: bool,
    /// Whether every part of the file is there.
    pub whole: bool,
    pub preview: bool,
}

/// Shows no name, which is personal.
impl std::fmt::Debug for PhotoView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut view = formatter.debug_struct("PhotoView");
        view.field("format", &self.format).finish_non_exhaustive()
    }
}

impl PhotoView {
    fn new(media: &Media, limits: Limits) -> Self {
        let written = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]");
        Self {
            id: media.id.clone(),
            name: media.name().to_owned(),
            folder: media
                .path()
                .split('/')
                .next()
                .unwrap_or_default()
                .to_owned(),
            format: media.format,
            kind: media.format.kind(),
            bytes: media.bytes(),
            taken: media.taken.and_then(|taken| taken.format(written).ok()),
            seconds: media.seconds,
            screenshot: media.is_screenshot,
            whole: media.is_whole,
            preview: media.has_preview(limits),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PhotosView {
    pub files: Vec<PhotoView>,
    pub groups: Vec<Group>,
    /// `None` until somebody looks for them.
    pub repeated: Option<Vec<Repeated>>,
    /// How many files the iPhone did not let anybody read.
    pub unreadable: usize,
    /// Code of what ended the analysis before the last file.
    pub stopped_by: Option<String>,
}

impl PhotosView {
    fn new(album: &Album, limits: Limits) -> Self {
        let files = album.library.files().iter();
        Self {
            files: files.map(|media| PhotoView::new(media, limits)).collect(),
            groups: album.library.groups().to_vec(),
            repeated: album.library.repeated().map(<[_]>::to_vec),
            unreadable: album.unreadable,
            stopped_by: album.stopped_by.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PhotosExported {
    pub folder: String,
    /// The copies that were read back and are the same as the originals.
    pub exported: Vec<Exported>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub bytes: u64,
    /// What was in the folder already.
    pub there: Vec<MediaId>,
    pub failed: Vec<ExportFailure>,
    /// What there was no time for.
    pub left: Vec<MediaId>,
    pub stopped_by: Option<String>,
    pub list_failed: bool,
}

fn limits(settings: PhotoSettings) -> Limits {
    Limits {
        piece: settings.piece_kb * 1024,
        preview: u64::from(settings.preview_mb) * 1_000_000,
    }
}

/// Says how it goes, and not more often than somebody can see. The last step always gets there with
/// the answer.
struct Teller<'a> {
    service: &'a Service,
    last: Mutex<Option<Instant>>,
}

impl<'a> Teller<'a> {
    fn new(service: &'a Service) -> Self {
        let last = Mutex::new(None);
        Self { service, last }
    }

    fn tell(&self, step: PhotosStep) {
        let mut last: MutexGuard<'_, Option<Instant>> =
            self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_none_or(|last| last.elapsed() >= BETWEEN_STEPS) {
            *last = Some(Instant::now());
            self.service.tell(Event::Photos { step });
        }
    }

    fn analysis(&self) -> impl Fn(AnalysisStep) + Send + Sync {
        |step| self.tell(PhotosStep::Analyzing { step })
    }
}

impl Service {
    /// Looks at every photo and video of the iPhone, without changing any.
    pub async fn analyze_photos(&self) -> Result<PhotosView, Failure> {
        let turn = self.photos.job.begin().await?;
        let iphone = self.open_iphone()?.iphone;
        let teller = Teller::new(self);
        // The number of the moment, for the ids of one analysis to be no good in another.
        let name = format!(
            "{:x}",
            std::time::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_nanos()
        );
        let (stop, progress) = (&self.photos.job.stop, teller.analysis());
        let analysis = Library::analyze(&*iphone, &name, stop, &progress).await?;
        let album = Arc::new(Album {
            library: analysis.library,
            unreadable: analysis.unreadable,
            stopped_by: analysis.stopped_by.map(|error| error.code().to_owned()),
        });
        if !turn.is_current() {
            return Err(MediaError::Stopped.into());
        }
        self.photos.keep(Some(album.clone()));
        Ok(PhotosView::new(&album, limits(self.chosen().photos)))
    }

    /// What the last analysis of this iPhone found.
    pub async fn photos(&self) -> Result<Option<PhotosView>, Failure> {
        let album = self.photos.album().ok();
        let limits = limits(self.chosen().photos);
        Ok(album.map(|album| PhotosView::new(&album, limits)))
    }

    /// Compares the files with the same size, to the last byte.
    pub async fn find_repeated(&self) -> Result<PhotosView, Failure> {
        let turn = self.photos.job.begin().await?;
        let iphone = self.open_iphone()?.iphone;
        let mut album = Album::clone(&*self.photos.album()?);
        let limits = limits(self.chosen().photos);
        let teller = Teller::new(self);
        let (stop, progress) = (&self.photos.job.stop, teller.analysis());
        let looking = album
            .library
            .find_repeated(&*iphone, limits, stop, &progress);
        let looked = looking.await;
        if !turn.is_current() {
            return Err(MediaError::Stopped.into());
        }
        // What was compared until it stopped does not have to be read again.
        let album = Arc::new(album);
        self.photos.keep(Some(album.clone()));
        looked?;
        Ok(PhotosView::new(&album, limits))
    }

    /// Something to show for a photo, when there is.
    pub async fn photo_preview(&self, id: MediaId) -> Result<Option<String>, Failure> {
        let now = self.photos.job.now();
        let iphone = self.open_iphone()?.iphone;
        let album = self.photos.album()?;
        let limits = limits(self.chosen().photos);
        let preview = album.library.preview(&*iphone, &id, limits).await?;
        if self.photos.job.now() != now {
            return Err(MediaError::UnknownMedia.into());
        }
        Ok(preview.map(|(format, content)| data_url(format, &content)))
    }

    /// The folder for the copies, which the person picked in a window of the system.
    pub fn set_export_folder(&self, folder: PathBuf) {
        let chosen = self.photos.folder.write();
        *chosen.unwrap_or_else(PoisonError::into_inner) = Some(folder);
    }

    /// Copies photos to the folder that the person chose.
    pub async fn export_photos(
        &self,
        ids: Vec<MediaId>,
        with_the_rest: bool,
        keep_list: bool,
    ) -> Result<PhotosExported, Failure> {
        let _turn = self.photos.job.begin().await?;
        let Open { id, iphone } = self.open_iphone()?;
        let album = self.photos.album()?;
        let folder = self.photos.folder().ok_or(ServiceError::NoFolder)?;
        let teller = Teller::new(self);
        let progress = |progress| teller.tell(PhotosStep::Exporting { progress });
        let options = ExportOptions {
            device: &id,
            drive: &OwnDrive,
            folder: &folder,
            no_date: match self.language() {
                Language::PtBr => "Sem data",
                Language::EnUs => "No date",
            },
            with_the_rest,
            keep_list,
            limits: limits(self.chosen().photos),
        };
        // Closing the app in the middle would leave half of a file behind.
        let change = Change::begin(&self.changing);
        let stop = &self.photos.job.stop;
        let report = export(&*iphone, &album.library, &ids, options, stop, &progress).await?;
        drop(change);
        Ok(PhotosExported {
            folder: folder.display().to_string(),
            bytes: report.bytes(),
            exported: report.exported,
            there: report.there,
            failed: report.failed,
            left: report.left,
            stopped_by: report.stopped_by.map(str::to_owned),
            list_failed: report.list_failed,
        })
    }

    /// Ends what is being done with the photos. What is done stays done.
    pub async fn stop_photos(&self) -> Result<(), Failure> {
        self.photos.job.stop.ask();
        Ok(())
    }
}

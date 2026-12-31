//! The iPhone itself: its screens, its apps and its bad days.

use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    device::{
        Condition, Connection, DataSizes, DeviceError, DeviceId, DeviceInfo, DeviceSession,
        Diagnostics, InstalledApp, MediaFile, Readiness,
    },
    grid::GridSpec,
    health::History,
    raw::RawIconState,
    snapshot::Snapshot,
};
use plist::Value;
use serde::Deserialize;
use time::OffsetDateTime;

use crate::{
    album::{self, Album, SimulatedMedia},
    demo, picture, screens,
};

/// Ways in which a real iPhone lets a write or a removal down.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fault {
    /// The screen is locked, and the iPhone says so.
    Locked,
    /// Takes the new screens and does nothing with them, without saying so.
    IgnoresWrites,
    /// The cable is pulled before the new screens arrive.
    DropsBeforeWrite,
    /// The cable is pulled after the new screens arrive and before the answer.
    DropsAfterWrite,
    /// The same, but the cable is back at once.
    ComesBackAfterWrite,
    /// The answer to a write gets lost, but the cable is still there.
    LosesTheAnswer,
    /// Shows the new screens only after being read this many times.
    TakesReads(u32),
    /// Gives new identifiers to the widgets on each write.
    RenewsWidgets,
    /// Puts the last thing of the last screen on a screen of its own on each write.
    MovesTheLastItem,
    /// Puts the widgets of each screen before its icons on each write.
    PutsWidgetsFirst,
    /// Forgets what the person chose in each widget on each write.
    ResetsWidgets,
    /// Leaves the first widget out of the screens on each write.
    LosesAWidget,
    /// Drops the last widget of the first stack on each write.
    LosesAStackMember,
    /// Turns the order of the widgets of each stack around on each write.
    SortsStacks,
    /// Stops telling what the person chose in the widgets, on every read.
    HidesChoices,
    /// Does not let this app be removed.
    RefusesRemoval(String),
    /// The cable is pulled when this app is about to be removed.
    DropsOnRemoval(String),
    /// Takes too long to remove this app, which only leaves after the apps are listed once more.
    RemovesLate(String),
    /// Lists a new screenshot before it is all there.
    SavesScreenshotsLate,
    /// Does not let anybody see the photos.
    HidesPhotos,
    /// The cable is pulled after this many parts of the photos are read.
    DropsAfterMedia(u32),
    /// This file among the photos changes as soon as a part of it is read.
    ChangesMedia(String),
    /// Takes too long to measure the data of this app.
    MeasuresLate(String),
    /// Does not answer about the battery and the storage.
    HidesCondition,
    /// Lists this file among the photos and does not let anybody read it.
    RefusesMedia(String),
}

#[derive(Debug)]
struct State {
    /// How long each answer takes.
    delay: Duration,
    connected: bool,
    /// How many times the cable was pulled.
    pulls: u32,
    readiness: Readiness,
    screens: RawIconState,
    /// Screens that were written but do not show up yet, and the reads left until they do.
    pending: Option<(RawIconState, u32)>,
    /// Icons of the apps that are only in the App Library.
    library: Vec<Value>,
    apps: Vec<InstalledApp>,
    /// An app whose removal goes on after nobody waits for it any more.
    leaving: Option<String>,
    data_sizes: DataSizes,
    condition: Condition,
    diagnostics: Option<Diagnostics>,
    faults: Vec<Fault>,
    writes: u32,
    /// How many widgets were added with a finger.
    added: u32,
    /// The pictures among the photos. The others come from apps and not from the screen.
    photos: Vec<Photo>,
    /// The ones that somebody tried to read before they were all there.
    saved: BTreeSet<String>,
    /// Everything else that the person has among the photos.
    album: Album,
    /// How many parts of the photos were read.
    media_reads: u32,
}

#[derive(Clone, Copy, Debug)]
enum Photo {
    Screenshot,
    Picture,
}

/// An iPhone that lives in memory.
#[derive(Clone, Debug)]
pub struct SimulatedIphone {
    info: DeviceInfo,
    grid: GridSpec,
    state: Arc<Mutex<State>>,
    /// How many times the cable had been pulled when this connection was opened. As with a real
    /// iPhone, the connection ends for good the next time.
    opened_after: Option<u32>,
}

impl SimulatedIphone {
    /// The iPhone of the demonstration mode, with the mess that a real one gathers.
    ///
    /// Every answer takes the given time, so that waiting looks like it does with a cable.
    pub fn demo(delay: Duration) -> Self {
        let demo = demo::load();
        let iphone = Self::new(demo.info, demo.screens, demo.apps, delay);
        let mut state = iphone.state();
        state.library = demo.library;
        state.data_sizes = demo.data_sizes;
        state.condition = demo.condition;
        state.diagnostics = demo.diagnostics;
        state.album = album::demo();
        drop(state);
        iphone
    }

    /// Days since each app of the demonstration was last used, or `None` for never.
    ///
    /// A real iPhone does not tell this to the computer: there it comes from the person.
    pub fn demo_last_used() -> Vec<(String, Option<u32>)> {
        demo::load().last_used
    }

    /// What Griddo would know of the iPhone of the demonstration from other days.
    pub fn demo_history(now: OffsetDateTime) -> History {
        demo::load().history(now)
    }

    /// An iPhone with these screens and the apps that are on them.
    pub fn with_screens(screens: RawIconState) -> Self {
        let info = DeviceInfo {
            id: DeviceId::new("SIMULATED-0000"),
            connection: Connection::Simulated,
            name: "Simulated iPhone".into(),
            product_type: "iPhone17,1".into(),
            ios_version: "27.3".into(),
        };
        let snapshot = Snapshot::from_raw(&screens);
        let apps = snapshot.items().filter_map(|item| {
            let bundle_id = item.bundle_id().filter(|id| !is_part_of_ios(id))?;
            Some(demo::installed(bundle_id, item.title()))
        });
        Self::new(info, screens, apps.collect(), Duration::ZERO)
    }

    fn new(
        info: DeviceInfo,
        screens: RawIconState,
        apps: Vec<InstalledApp>,
        delay: Duration,
    ) -> Self {
        Self {
            info,
            grid: GridSpec::default(),
            opened_after: None,
            state: Arc::new(Mutex::new(State {
                delay,
                connected: true,
                pulls: 0,
                readiness: Readiness::Ready,
                screens,
                pending: None,
                library: Vec::new(),
                apps,
                leaving: None,
                data_sizes: DataSizes::new(),
                condition: Condition::default(),
                diagnostics: None,
                faults: Vec::new(),
                writes: 0,
                added: 0,
                photos: Vec::new(),
                saved: BTreeSet::new(),
                album: Album::new(),
                media_reads: 0,
            })),
        }
    }

    /// Makes it look like an iPhone on a real cable, to see the interface as it is with one.
    pub fn on_a_cable(mut self, id: &str, name: &str) -> Self {
        self.info.id = DeviceId::new(id);
        self.info.connection = Connection::Usb;
        self.info.name = name.to_owned();
        self
    }

    pub fn into_shared(self) -> Arc<Self> {
        Arc::new(self)
    }

    /// Makes something go wrong from now on.
    pub fn add_fault(&self, fault: Fault) {
        self.state().faults.push(fault);
    }

    pub fn clear_faults(&self) {
        self.state().faults.clear();
    }

    /// Makes every answer take this long from now on.
    pub fn set_delay(&self, delay: Duration) {
        self.state().delay = delay;
    }

    pub fn set_connected(&self, connected: bool) {
        let mut state = self.state();
        if connected {
            state.connected = true;
        } else {
            state.pull_the_cable();
        }
    }

    pub fn set_readiness(&self, readiness: Readiness) {
        self.state().readiness = readiness;
    }

    /// Changes the screens as if the person had done it with a finger.
    pub fn set_screens(&self, screens: RawIconState) {
        self.state().screens = screens;
    }

    /// Installs an app that stays only in the App Library, until the next write brings it back.
    pub fn add_to_library(&self, bundle_id: &str, name: &str) {
        let mut state = self.state();
        state.library.push(demo::icon(bundle_id, name, false));
        if !is_part_of_ios(bundle_id) {
            state.apps.push(demo::installed(bundle_id, name));
        }
    }

    /// Adds a widget to the last screen, as the person does with a finger, or to a new one when it
    /// does not fit there. The `choice` is what the person picked in it.
    pub fn add_widget(&self, owner: &str, kind: &str, size: &str, choice: Option<&str>) {
        let mut state = self.state();
        state.added += 1;
        let widget = demo::widget(
            &format!("{kind}/{}", state.added),
            owner,
            kind,
            size,
            choice,
        );
        state.screens = screens::with_icons_at_the_end(&state.screens, vec![widget], &self.grid);
        state.screens = screens::as_listed(&state.screens, &self.grid);
    }

    /// Adds a widget that the person made in a chat with Claude. The kind is made up: no real one was
    /// seen yet.
    pub fn add_claude_widget(&self, size: &str, choice: &str) {
        self.add_widget(demo::CLAUDE, "made-up.custom", size, Some(choice));
    }

    /// Takes a picture of the screen, as the person does with the buttons.
    pub fn take_screenshot(&self) {
        self.state().photos.push(Photo::Screenshot);
    }

    /// Saves a picture that an app shows, which has a name just like the one of a screenshot.
    pub fn save_picture(&self) {
        self.state().photos.push(Photo::Picture);
    }

    /// Changes the battery and the storage.
    pub fn set_condition(&self, condition: Condition) {
        self.state().condition = condition;
    }

    pub fn set_diagnostics(&self, diagnostics: Option<Diagnostics>) {
        self.state().diagnostics = diagnostics;
    }

    /// Makes an app and its data take this much, or takes away what it tells about them.
    pub fn set_sizes(&self, bundle_id: &str, app: Option<u64>, data: Option<u64>) {
        let mut state = self.state();
        for installed in &mut state.apps {
            if installed.bundle_id == bundle_id {
                installed.app_bytes = app;
            }
        }
        match data {
            Some(data) => state.data_sizes.insert(bundle_id.to_owned(), data),
            None => state.data_sizes.remove(bundle_id),
        };
    }

    /// Puts a file among the photos, with a path such as `100APPLE/IMG_0001.HEIC`.
    pub fn add_media(&self, path: &str, media: SimulatedMedia) {
        self.state().album.insert(path.to_owned(), media);
    }

    pub fn remove_media(&self, path: &str) {
        self.state().album.remove(path);
    }

    /// How many parts of the photos were read.
    pub fn media_reads(&self) -> u32 {
        self.state().media_reads
    }

    /// The screens as they are, whether or not the cable is there.
    pub fn screens(&self) -> RawIconState {
        self.state().screens.clone()
    }

    /// How many times new screens arrived.
    pub fn writes(&self) -> u32 {
        self.state().writes
    }

    /// A connection to this iPhone.
    pub(crate) fn open(&self) -> Self {
        Self {
            opened_after: Some(self.state().pulls),
            ..self.clone()
        }
    }

    pub(crate) fn info(&self) -> &DeviceInfo {
        &self.info
    }

    pub(crate) fn is_connected(&self) -> bool {
        self.state().connected
    }

    pub(crate) fn readiness(&self) -> Readiness {
        self.state().readiness
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits as long as the cable would take and refuses when it is not there.
    async fn reach(&self) -> Result<MutexGuard<'_, State>, DeviceError> {
        let delay = self.state().delay;
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let state = self.state();
        let has_ended = self.opened_after.is_some_and(|pulls| pulls != state.pulls);
        if state.connected && !has_ended {
            Ok(state)
        } else {
            Err(DeviceError::Disconnected)
        }
    }
}

/// The iPhone does not list these among the installed apps.
fn is_part_of_ios(bundle_id: &str) -> bool {
    bundle_id.starts_with("com.apple.")
}

impl State {
    fn has(&self, fault: &Fault) -> bool {
        self.faults.contains(fault)
    }

    fn photos(&self) -> impl Iterator<Item = (String, Photo)> {
        let numbered = (1..).zip(self.photos.iter().copied());
        numbered.map(|(number, photo): (u32, _)| (format!("100APPLE/IMG_{number:04}.PNG"), photo))
    }

    fn media(&self, path: &str) -> Result<&SimulatedMedia, DeviceError> {
        let media = self.album.get(path);
        let media = media.filter(|_| !self.has(&Fault::RefusesMedia(path.to_owned())));
        media.ok_or_else(|| DeviceError::Refused("this photo is not for you".into()))
    }

    fn pull_the_cable(&mut self) {
        self.connected = false;
        self.pulls += 1;
    }

    fn reads_until_shown(&self) -> u32 {
        let mut faults = self.faults.iter();
        faults
            .find_map(|fault| match fault {
                Fault::TakesReads(reads) => Some(*reads),
                _ => None,
            })
            .unwrap_or(0)
    }

    fn receive(&mut self, screens: RawIconState, grid: &GridSpec) {
        self.writes += 1;
        if self.has(&Fault::IgnoresWrites) {
            return;
        }
        let screens = screens::without_empty_places(&screens);
        let screens = screens::without_repeated_choices(&screens);
        let mut screens = screens::without_stacks_of_one(&screens);
        if self.has(&Fault::RenewsWidgets) {
            screens = screens::with_new_widget_ids(&screens, self.writes);
        }
        if self.has(&Fault::ResetsWidgets) {
            screens = screens::with_reset_widgets(&screens);
        }
        if self.has(&Fault::LosesAWidget) {
            screens = screens::without_the_first_widget(&screens);
        }
        if self.has(&Fault::LosesAStackMember) {
            screens = screens::without_a_stack_member(&screens);
        }
        if self.has(&Fault::SortsStacks) {
            screens = screens::with_stacks_turned_around(&screens);
        }
        if self.has(&Fault::MovesTheLastItem) {
            screens = screens::with_last_item_apart(&screens);
        }
        let library = std::mem::take(&mut self.library);
        screens = screens::with_icons_at_the_end(&screens, library, grid);
        if self.has(&Fault::PutsWidgetsFirst) {
            screens = screens::with_widgets_first(&screens);
        }
        screens = screens::as_listed(&screens, grid);
        match self.reads_until_shown() {
            0 => self.screens = screens,
            reads => self.pending = Some((screens, reads)),
        }
    }

    fn uninstall(&mut self, bundle_id: &str) {
        let removed = self.apps.extract_if(.., |app| app.bundle_id == bundle_id);
        let app_bytes: u64 = removed.filter_map(|app| app.app_bytes).sum();
        let data_bytes = self.data_sizes.remove(bundle_id).unwrap_or(0);
        if let Some(free) = &mut self.condition.free_bytes {
            *free += app_bytes + data_bytes;
        }
        self.library.retain(|icon| {
            let fields = icon.as_dictionary();
            fields.is_none_or(|fields| !screens::belongs_to(fields, bundle_id))
        });
        self.screens = screens::without_app(&self.screens, bundle_id);
    }
}

#[async_trait]
impl DeviceSession for SimulatedIphone {
    async fn info(&self) -> Result<DeviceInfo, DeviceError> {
        drop(self.reach().await?);
        Ok(self.info.clone())
    }

    async fn grid(&self) -> Result<GridSpec, DeviceError> {
        drop(self.reach().await?);
        Ok(self.grid.clone())
    }

    async fn read_icon_state(&self) -> Result<RawIconState, DeviceError> {
        let mut state = self.reach().await?;
        if let Some((screens, reads)) = state.pending.take() {
            if reads == 0 {
                state.screens = screens;
            } else {
                state.pending = Some((screens, reads - 1));
            }
        }
        if state.has(&Fault::HidesChoices) {
            return Ok(screens::without_choices(&state.screens));
        }
        Ok(state.screens.clone())
    }

    fn takes_widget_changes(&self) -> bool {
        true
    }

    async fn write_icon_state(&self, write: ApprovedWrite) -> Result<(), DeviceError> {
        let mut state = self.reach().await?;
        if state.has(&Fault::Locked) {
            return Err(DeviceError::Locked);
        }
        if state.has(&Fault::DropsBeforeWrite) {
            state.pull_the_cable();
            return Err(DeviceError::Disconnected);
        }
        state.receive(write.into_state(), &self.grid);
        let comes_back = state.has(&Fault::ComesBackAfterWrite);
        if comes_back || state.has(&Fault::DropsAfterWrite) {
            state.pull_the_cable();
            state.connected = comes_back;
            return Err(DeviceError::Disconnected);
        }
        if state.has(&Fault::LosesTheAnswer) {
            return Err(DeviceError::TimedOut(state.delay));
        }
        Ok(())
    }

    async fn apps(&self) -> Result<Vec<InstalledApp>, DeviceError> {
        let mut state = self.reach().await?;
        let apps = state.apps.clone();
        if let Some(bundle_id) = state.leaving.take() {
            state.uninstall(&bundle_id);
        }
        Ok(apps)
    }

    async fn data_sizes(&self, bundle_ids: &[String]) -> Result<DataSizes, DeviceError> {
        let state = self.reach().await?;
        let is_late = |id: &String| state.has(&Fault::MeasuresLate(id.clone()));
        if bundle_ids.iter().any(is_late) {
            return Err(DeviceError::TimedOut(state.delay));
        }
        let sizes = state.data_sizes.iter();
        Ok(sizes
            .filter(|(bundle_id, _)| bundle_ids.contains(bundle_id))
            .map(|(bundle_id, bytes)| (bundle_id.clone(), *bytes))
            .collect())
    }

    async fn remove_app(&self, removal: ApprovedRemoval) -> Result<(), DeviceError> {
        let mut state = self.reach().await?;
        let bundle_id = removal.bundle_id();
        if state.has(&Fault::Locked) {
            return Err(DeviceError::Locked);
        }
        if state.has(&Fault::DropsOnRemoval(bundle_id.to_owned())) {
            state.pull_the_cable();
            return Err(DeviceError::Disconnected);
        }
        let is_installed = state.apps.iter().any(|app| app.bundle_id == bundle_id);
        if !is_installed || state.has(&Fault::RefusesRemoval(bundle_id.to_owned())) {
            return Err(DeviceError::Refused(format!("cannot remove {bundle_id}")));
        }
        if state.has(&Fault::RemovesLate(bundle_id.to_owned())) {
            state.leaving = Some(bundle_id.to_owned());
            return Err(DeviceError::TimedOut(state.delay));
        }
        state.uninstall(bundle_id);
        Ok(())
    }

    async fn condition(&self) -> Result<Condition, DeviceError> {
        let state = self.reach().await?;
        if state.has(&Fault::HidesCondition) {
            return Err(DeviceError::TimedOut(state.delay));
        }
        Ok(state.condition)
    }

    async fn diagnostics(&self) -> Result<Option<Diagnostics>, DeviceError> {
        Ok(self.reach().await?.diagnostics)
    }

    async fn icon_png(&self, display_identifier: &str) -> Result<Vec<u8>, DeviceError> {
        drop(self.reach().await?);
        picture::icon(display_identifier)
    }

    async fn first_screen_png(&self) -> Result<Option<Vec<u8>>, DeviceError> {
        let screens = self.reach().await?.screens.clone();
        picture::first_screen(&screens, &self.grid).map(Some)
    }

    async fn screenshots(&self) -> Result<Vec<String>, DeviceError> {
        let state = self.reach().await?;
        if state.has(&Fault::HidesPhotos) {
            return Err(DeviceError::Refused("the photos are not for you".into()));
        }
        Ok(state.photos().map(|(name, _)| name).collect())
    }

    async fn screenshot_png(&self, name: &str) -> Result<Option<Vec<u8>>, DeviceError> {
        let mut state = self.reach().await?;
        let photo = state.photos().find(|(other, _)| other == name);
        if !matches!(photo, Some((_, Photo::Screenshot))) {
            return Err(DeviceError::Refused("this is not a screenshot".into()));
        }
        if state.has(&Fault::SavesScreenshotsLate) && state.saved.insert(name.to_owned()) {
            return Ok(None);
        }
        // All of them show the first screen, which is as good as any other.
        let screens = state.screens.clone();
        drop(state);
        picture::first_screen(&screens, &self.grid).map(Some)
    }

    async fn media(&self) -> Result<Vec<String>, DeviceError> {
        let state = self.reach().await?;
        if state.has(&Fault::HidesPhotos) {
            return Err(DeviceError::Refused("the photos are not for you".into()));
        }
        Ok(state.album.keys().cloned().collect())
    }

    async fn media_file(&self, path: &str) -> Result<MediaFile, DeviceError> {
        let state = self.reach().await?;
        let media = state.media(path)?;
        Ok(MediaFile {
            path: path.to_owned(),
            size: media.size(),
            modified: Some(media.modified),
        })
    }

    async fn read_media(
        &self,
        path: &str,
        offset: u64,
        length: u32,
    ) -> Result<Vec<u8>, DeviceError> {
        let mut state = self.reach().await?;
        if state.has(&Fault::DropsAfterMedia(state.media_reads)) {
            state.pull_the_cable();
            return Err(DeviceError::Disconnected);
        }
        let media = state.media(path)?.clone();
        state.media_reads += 1;
        if state.has(&Fault::ChangesMedia(path.to_owned()))
            && let Some(media) = state.album.get_mut(path)
        {
            media.modified += 1;
        }
        drop(state);
        Ok(media.read(offset, length))
    }
}

//! The iPhone itself: its screens, its apps and its bad days.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use griddo_core::{
    approval::{ApprovedRemoval, ApprovedWrite},
    device::{
        AppSource, Connection, DataSizes, DeviceError, DeviceId, DeviceInfo, DeviceSession,
        InstalledApp, Readiness,
    },
    grid::GridSpec,
    raw::RawIconState,
    snapshot::Snapshot,
};

use crate::{demo, icon, screens};

/// Ways in which a real iPhone lets a write or a removal down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The screen is locked, and the iPhone says so.
    Locked,
    /// Takes the new screens and does nothing with them, without saying so.
    IgnoresWrites,
    /// The cable is pulled before the new screens arrive.
    DropsBeforeWrite,
    /// The cable is pulled after the new screens arrive and before the answer.
    DropsAfterWrite,
    /// The answer to a write gets lost, but the cable is still there.
    LosesTheAnswer,
    /// Shows the new screens only after being read this many times.
    TakesReads(u32),
    /// Gives new identifiers to the widgets on each write.
    RenewsWidgets,
    /// Puts the last thing of the last screen on a screen of its own on each write.
    MovesTheLastItem,
    /// Does not let this app be removed.
    RefusesRemoval(String),
    /// The cable is pulled when this app is about to be removed.
    DropsOnRemoval(String),
}

#[derive(Debug)]
struct State {
    connected: bool,
    readiness: Readiness,
    screens: RawIconState,
    /// Screens that were written but do not show up yet, and the reads left until they do.
    pending: Option<(RawIconState, u32)>,
    apps: Vec<InstalledApp>,
    data_sizes: DataSizes,
    faults: Vec<Fault>,
    writes: u32,
}

/// An iPhone that lives in memory.
#[derive(Debug)]
pub struct SimulatedIphone {
    info: DeviceInfo,
    grid: GridSpec,
    delay: Duration,
    state: Mutex<State>,
}

impl SimulatedIphone {
    /// The iPhone of the demonstration mode, with the mess that a real one gathers.
    ///
    /// Every answer takes the given time, so that waiting looks like it does with a cable.
    pub fn demo(delay: Duration) -> Self {
        let demo = demo::load();
        Self::new(demo.info, demo.screens, demo.apps, demo.data_sizes, delay)
    }

    /// Days since each app of the demonstration was last used, or `None` for never.
    ///
    /// A real iPhone does not tell this to the computer: there it comes from the person.
    pub fn demo_last_used() -> Vec<(String, Option<u32>)> {
        demo::load().last_used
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
        let apps = Snapshot::from_raw(&screens)
            .items()
            .filter_map(|item| {
                Some(InstalledApp {
                    bundle_id: item.bundle_id()?.to_owned(),
                    name: item.title().to_owned(),
                    version: None,
                    source: AppSource::User,
                    offloaded: false,
                    app_bytes: None,
                    genres: Vec::new(),
                })
            })
            .collect();
        Self::new(info, screens, apps, DataSizes::new(), Duration::ZERO)
    }

    fn new(
        info: DeviceInfo,
        screens: RawIconState,
        apps: Vec<InstalledApp>,
        data_sizes: DataSizes,
        delay: Duration,
    ) -> Self {
        Self {
            info,
            grid: GridSpec::default(),
            delay,
            state: Mutex::new(State {
                connected: true,
                readiness: Readiness::Ready,
                screens,
                pending: None,
                apps,
                data_sizes,
                faults: Vec::new(),
                writes: 0,
            }),
        }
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

    pub fn set_connected(&self, connected: bool) {
        self.state().connected = connected;
    }

    pub fn set_readiness(&self, readiness: Readiness) {
        self.state().readiness = readiness;
    }

    /// Changes the screens as if the person had done it with a finger.
    pub fn set_screens(&self, screens: RawIconState) {
        self.state().screens = screens;
    }

    /// The screens as they are, whether or not the cable is there.
    pub fn screens(&self) -> RawIconState {
        self.state().screens.clone()
    }

    /// How many times new screens arrived.
    pub fn writes(&self) -> u32 {
        self.state().writes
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
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        let state = self.state();
        if state.connected {
            Ok(state)
        } else {
            Err(DeviceError::Disconnected)
        }
    }
}

impl State {
    fn has(&self, fault: &Fault) -> bool {
        self.faults.contains(fault)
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

    fn receive(&mut self, screens: RawIconState) {
        self.writes += 1;
        if self.has(&Fault::IgnoresWrites) {
            return;
        }
        let mut screens = screens::without_empty_places(&screens);
        if self.has(&Fault::RenewsWidgets) {
            screens = screens::with_new_widget_ids(&screens, self.writes);
        }
        if self.has(&Fault::MovesTheLastItem) {
            screens = screens::with_last_item_apart(&screens);
        }
        match self.reads_until_shown() {
            0 => self.screens = screens,
            reads => self.pending = Some((screens, reads)),
        }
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
        Ok(state.screens.clone())
    }

    async fn write_icon_state(&self, write: ApprovedWrite) -> Result<(), DeviceError> {
        let mut state = self.reach().await?;
        if state.has(&Fault::Locked) {
            return Err(DeviceError::Locked);
        }
        if state.has(&Fault::DropsBeforeWrite) {
            state.connected = false;
            return Err(DeviceError::Disconnected);
        }
        state.receive(write.into_state());
        if state.has(&Fault::DropsAfterWrite) {
            state.connected = false;
            return Err(DeviceError::Disconnected);
        }
        if state.has(&Fault::LosesTheAnswer) {
            return Err(DeviceError::TimedOut(self.delay));
        }
        Ok(())
    }

    async fn apps(&self) -> Result<Vec<InstalledApp>, DeviceError> {
        Ok(self.reach().await?.apps.clone())
    }

    async fn data_sizes(&self, bundle_ids: &[String]) -> Result<DataSizes, DeviceError> {
        let state = self.reach().await?;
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
            state.connected = false;
            return Err(DeviceError::Disconnected);
        }
        let mut apps = state.apps.iter();
        let removable = apps.any(|app| app.bundle_id == bundle_id && app.source == AppSource::User);
        if !removable || state.has(&Fault::RefusesRemoval(bundle_id.to_owned())) {
            return Err(DeviceError::Refused(format!("cannot remove {bundle_id}")));
        }
        state.apps.retain(|app| app.bundle_id != bundle_id);
        state.data_sizes.remove(bundle_id);
        state.screens = screens::without_app(&state.screens, bundle_id);
        Ok(())
    }

    async fn icon_png(&self, display_identifier: &str) -> Result<Vec<u8>, DeviceError> {
        drop(self.reach().await?);
        icon::app(display_identifier)
    }

    async fn wallpaper_png(&self) -> Result<Option<Vec<u8>>, DeviceError> {
        drop(self.reach().await?);
        icon::wallpaper(self.info.id.as_str()).map(Some)
    }
}

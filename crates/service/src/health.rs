//! How the open iPhone is, and what changed since the last time.

use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use griddo_core::{
    device::{Condition, DataSizes, DeviceError, DeviceId, Diagnostics, InstalledApp},
    health::{self, Growth, History, HistoryStore, KeptHistory, Measurement, SpaceAt},
};
use serde::Serialize;
use time::OffsetDateTime;

use crate::{
    event::Event,
    failure::Failure,
    job::Job,
    service::{Open, Service, now},
    settings::HealthSettings,
};

/// The code of what stops when the person asks.
const STOPPED: &str = "health.stopped";

#[derive(Debug)]
pub(crate) struct Health {
    job: Job,
    store: HistoryStore,
    memory: Mutex<Memory>,
}

/// What stays only until the app closes.
#[derive(Debug, Default)]
struct Memory {
    histories: HashMap<DeviceId, History>,
    /// The last look at the open iPhone.
    view: Option<HealthView>,
}

impl Health {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            job: Job::default(),
            store: HistoryStore::new(folder),
            memory: Mutex::default(),
        }
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends what is going on. The history of each iPhone waits for it to come back.
    pub(crate) fn leave(&self) {
        self.job.leave();
        self.memory().view = None;
    }

    /// For the iPhone of the demonstration, which would have nothing to compare with.
    pub(crate) fn start_with(&self, device: DeviceId, history: History) {
        self.memory().histories.insert(device, history);
    }

    /// All that is known of an iPhone, from the memory and, when the person wants it, from the disk.
    fn history(&self, device: &DeviceId, settings: &HealthSettings) -> History {
        let mut history = match settings.keep_history {
            true => self.store.read(device),
            false => History::default(),
        };
        if let Some(memory) = self.memory().histories.get(device) {
            history.join(memory.clone());
        }
        history.keep(settings.keep_days, now());
        history
    }
}

/// Something that the iPhone was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Told<T> {
    /// It answered. What is missing in the answer is what it does not tell.
    Answer { value: T },
    /// The question got no answer.
    Failed { code: String },
    /// Nobody made sure yet of what the answer means on a real iPhone, so it is not asked.
    NotValidated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum DataReading {
    Waiting,
    Told,
    NotTold,
    Failed,
}

/// How much an app takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AppHealth {
    pub bundle_id: String,
    pub name: String,
    pub offloaded: bool,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub app_bytes: Option<u64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub data_bytes: Option<u64>,
    pub reading: DataReading,
}

/// A look at the iPhone, which may still be going on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HealthView {
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub at: OffsetDateTime,
    pub condition: Told<Condition>,
    pub diagnostics: Told<Diagnostics>,
    /// Those that take the most come first.
    pub apps: Vec<AppHealth>,
    /// How many of the apps were asked about.
    pub measured: usize,
    /// Whether everything was asked and answered. Only then does it count for the next comparison.
    pub complete: bool,
    /// Code of what ended it before the last app.
    pub stopped_by: Option<String>,
    /// Compared to the last complete one, when there is one.
    pub growth: Option<Growth>,
}

/// What is known from other days.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HealthHistory {
    pub space: Vec<SpaceAt>,
    /// What is on the disk, of every iPhone.
    pub kept: Vec<KeptHistory>,
    /// Which of them is the open one.
    pub this: Option<String>,
}

/// What was learned so far.
struct Look {
    at: OffsetDateTime,
    condition: Result<Condition, DeviceError>,
    diagnostics: Result<Option<Diagnostics>, DeviceError>,
    apps: Vec<InstalledApp>,
    data: DataSizes,
    asked: BTreeSet<String>,
    failed: BTreeSet<String>,
    stopped_by: Option<String>,
    before: Option<Measurement>,
}

impl Look {
    fn is_complete(&self) -> bool {
        self.condition.is_ok()
            && self.stopped_by.is_none()
            && self.failed.is_empty()
            && self.asked.len() == self.apps.len()
    }

    fn measurement(&self) -> Measurement {
        let condition = self.condition.clone().unwrap_or_default();
        Measurement::new(self.at, condition, &self.apps, &self.data)
    }

    fn view(&self) -> HealthView {
        let apps = self.apps.iter().map(|app| {
            let id = &app.bundle_id;
            let data_bytes = self.data.get(id).copied();
            AppHealth {
                bundle_id: id.clone(),
                name: app.name.clone(),
                offloaded: app.offloaded,
                app_bytes: app.app_bytes,
                data_bytes,
                reading: match () {
                    () if data_bytes.is_some() => DataReading::Told,
                    () if self.failed.contains(id) => DataReading::Failed,
                    () if self.asked.contains(id) => DataReading::NotTold,
                    () => DataReading::Waiting,
                },
            }
        });
        let mut apps: Vec<_> = apps.collect();
        apps.sort_by_key(|app| {
            let bytes = app.app_bytes.unwrap_or(0) + app.data_bytes.unwrap_or(0);
            (std::cmp::Reverse(bytes), app.name.clone())
        });
        let failed = |error: &DeviceError| error.code().to_owned();
        let before = self.before.as_ref();
        HealthView {
            at: self.at,
            condition: match &self.condition {
                Ok(value) => Told::Answer { value: *value },
                Err(error) => Told::Failed {
                    code: failed(error),
                },
            },
            diagnostics: match &self.diagnostics {
                Ok(Some(value)) => Told::Answer { value: *value },
                Ok(None) => Told::NotValidated,
                Err(error) => Told::Failed {
                    code: failed(error),
                },
            },
            measured: self.asked.len(),
            complete: self.is_complete(),
            stopped_by: self.stopped_by.clone(),
            growth: before.map(|before| health::growth(before, &self.measurement())),
            apps,
        }
    }
}

/// Whether the next question would fail too.
fn ends_it(error: &DeviceError) -> bool {
    !matches!(
        error,
        DeviceError::TimedOut(_) | DeviceError::Refused(_) | DeviceError::UnexpectedReply(_)
    )
}

impl Service {
    /// Asks the iPhone how it is, and measures its apps a few at a time.
    pub async fn measure_health(&self) -> Result<HealthView, Failure> {
        let turn = self.health.job.begin().await?;
        let Open { id, iphone } = self.open_iphone()?;
        let settings = self.chosen().health;
        let stop = &self.health.job.stop;
        let stopped = || Failure {
            code: STOPPED.to_owned(),
            detail: "the person asked to stop".to_owned(),
        };
        let condition = stop.or(iphone.condition()).await.ok_or_else(stopped)?;
        let diagnostics = stop.or(iphone.diagnostics()).await.ok_or_else(stopped)?;
        let apps = stop.or(iphone.apps()).await.ok_or_else(stopped)??;
        let mut look = Look {
            at: now(),
            condition,
            diagnostics,
            apps,
            data: DataSizes::new(),
            asked: BTreeSet::new(),
            failed: BTreeSet::new(),
            stopped_by: None,
            before: self.health.history(&id, &settings).last().cloned(),
        };
        let ids: Vec<String> = look.apps.iter().map(|app| app.bundle_id.clone()).collect();
        let tell = |look: &Look| {
            let view = Box::new(look.view());
            self.tell(Event::Health { view });
        };
        tell(&look);
        let batch = usize::try_from(settings.batch).unwrap_or(1).max(1);
        for some in ids.chunks(batch) {
            match stop.or(iphone.data_sizes(some)).await {
                None => {
                    look.stopped_by = Some(STOPPED.to_owned());
                    break;
                }
                Some(Ok(sizes)) => look.data.extend(sizes),
                Some(Err(error)) if ends_it(&error) => {
                    look.stopped_by = Some(error.code().to_owned());
                    break;
                }
                Some(Err(_)) => look.failed.extend(some.iter().cloned()),
            }
            look.asked.extend(some.iter().cloned());
            tell(&look);
        }
        if !turn.is_current() {
            return Err(stopped());
        }
        // The cleanup shows the same sizes.
        if let Some(mut work) = self.work_of(&id) {
            work.data_sizes.extend(look.data.clone());
        }
        let view = look.view();
        let is_complete = look.is_complete();
        {
            let mut memory = self.health.memory();
            memory.view = Some(view.clone());
            if is_complete {
                let history = memory.histories.entry(id.clone()).or_default();
                history.add(look.measurement());
            }
        }
        if is_complete && settings.keep_history {
            self.keep_health(&settings)?;
        }
        Ok(view)
    }

    /// Puts on the disk what is known of the open iPhone. The one of the demonstration is made up,
    /// so it stays out.
    pub(crate) fn keep_health(&self, settings: &HealthSettings) -> Result<(), Failure> {
        let is_demo = self.demo().is_some();
        let Some(Open { id, .. }) = self.open_iphone().ok().filter(|_| !is_demo) else {
            return Ok(());
        };
        let history = self.health.memory().histories.get(&id).cloned();
        let history = history.filter(|history| !history.is_empty());
        if let Some(history) = history {
            let days = settings.keep_days;
            self.health.store.save(&id, &history, days, now())?;
        }
        Ok(())
    }

    /// The last look at the open iPhone, if there was one.
    pub async fn health(&self) -> Result<Option<HealthView>, Failure> {
        Ok(self.health.memory().view.clone())
    }

    pub async fn health_history(&self) -> Result<HealthHistory, Failure> {
        let settings = self.chosen().health;
        let open = self.open_iphone().ok();
        let space = open.as_ref().map(|open| {
            let history = self.health.history(&open.id, &settings);
            history.space().to_vec()
        });
        Ok(HealthHistory {
            space: space.unwrap_or_default(),
            kept: self.health.store.list(),
            this: open.map(|open| HistoryStore::key_of(&open.id)),
        })
    }

    /// Erases what is known of one iPhone, from the disk and from the memory.
    pub async fn forget_health(&self, key: String) -> Result<HealthHistory, Failure> {
        let mut was_in_memory = false;
        self.health.memory().histories.retain(|id, _| {
            let is_this = HistoryStore::key_of(id) == key;
            was_in_memory |= is_this;
            !is_this
        });
        let is_kept = self.health.store.list().iter().any(|kept| kept.key == key);
        if is_kept || !was_in_memory {
            self.health.store.forget(&key)?;
        }
        self.health_history().await
    }

    /// Ends the measurement going on. What was measured stays on the screen.
    pub async fn stop_health(&self) -> Result<(), Failure> {
        self.health.job.stop.ask();
        Ok(())
    }
}

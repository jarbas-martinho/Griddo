//! The iPhone on the cable, the draft and the settings.

use std::{
    collections::BTreeMap,
    fmt,
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::{
        Arc, PoisonError, RwLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use griddo_contacts::CopyStore;
use griddo_core::{
    backup::{Backup, BackupId, BackupReason, BackupStore},
    cleanup::{self, CleanupApp, Inventory, LastUse},
    device::{
        Condition, DataSizes, DetectedDevice, DeviceError, DeviceGateway, DeviceId, DeviceSession,
    },
    edit::Edit,
    grid::GridSpec,
    item::{Item, ItemId},
    layout::Layout,
    nickname::NicknameStore,
    organize::{self, OrganizeOptions, Wishes},
    protect::Protections,
    removal::{self, RemovalError, RemovalPlan, RemovalStep},
    snapshot::Snapshot,
    topics::{Language, Topic},
    write::{self, Proposal, WriteError},
};
use griddo_device::UsbGateway;
use griddo_simulator::SimulatedIphone;
use time::OffsetDateTime;
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard, Notify, broadcast};

use crate::{
    agenda::Agenda,
    contacts::{AddressBooks, ICloud},
    event::Event,
    failure::{Failure, ServiceError},
    file::{FileContent, png_url},
    health::Health,
    photos::Photos,
    settings::{CableSettings, Settings, SettingsFile},
    steady::{Steady, Way},
    vault::{MemoryVault, SystemVault, Vault},
    view::{
        About, BackupLook, BackupsView, DraftView, Home, PhonePicture, PlanView, ProposalView,
        Removed, Restored, ScreensView, WriteOutcome, Written,
    },
    work::Work,
};

/// How many events can wait for an interface that is busy.
const EVENTS: usize = 256;

/// How long each answer of the demonstration takes, close to what a real iPhone does.
const DEMO_DELAY: Duration = Duration::from_millis(60);

/// Makes the way to the iPhones, which the service keeps until its settings change.
type Cable = Box<dyn Fn(&CableSettings) -> Arc<dyn DeviceGateway> + Send + Sync>;

/// What the service needs from the computer where it runs.
pub struct Computer {
    /// Where the settings and the copies of the screens are.
    pub folder: PathBuf,
    pub cable: Cable,
    /// Where the keys of the AI companies and the password of the contacts are.
    pub vault: Arc<dyn Vault>,
    /// The way to the accounts of contacts.
    pub address_books: Arc<dyn AddressBooks>,
}

impl Computer {
    /// A computer with a real cable, the accounts of Apple and the password manager of its system.
    pub fn with_cable(folder: PathBuf) -> Self {
        Self {
            folder,
            cable: Box::new(|settings| Arc::new(UsbGateway::new(settings.into()))),
            vault: Arc::new(SystemVault),
            address_books: Arc::new(ICloud),
        }
    }
}

impl fmt::Debug for Computer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut computer = formatter.debug_struct("Computer");
        computer.field("vault", &self.vault).finish_non_exhaustive()
    }
}

/// Answers the interface. There is one for the whole program.
pub struct Service {
    cable: Cable,
    /// The way to the iPhones. A real one takes care of one change at a time, so there is only one.
    way: Way,
    pub(crate) copies: BackupStore,
    pub(crate) nicknames: NicknameStore,
    settings_file: SettingsFile,
    settings: RwLock<Settings>,
    pub(crate) vault: Arc<dyn Vault>,
    /// Keys that the person did not want to keep on the computer.
    pub(crate) passing_keys: MemoryVault,
    work: Mutex<Option<Work>>,
    /// The connection of the work, for the icons to keep coming during a long request.
    iphone: RwLock<Option<Open>>,
    /// The iPhone of the demonstration, for what the person would do on it with a finger.
    demo: RwLock<Option<Arc<SimulatedIphone>>>,
    events: broadcast::Sender<Event>,
    pub(crate) given_up: Notify,
    /// Whether the person asked the removal going on to stop.
    enough_removed: AtomicBool,
    /// How many changes are going on, in the iPhone and in the account of the contacts.
    pub(crate) changing: AtomicUsize,
    pub(crate) address_books: Arc<dyn AddressBooks>,
    pub(crate) contact_copies: CopyStore,
    pub(crate) agenda: Mutex<Option<Agenda>>,
    /// Whether the person asked what is going on with the contacts to stop.
    pub(crate) enough_contacts: AtomicBool,
    pub(crate) contacts_given_up: Notify,
    pub(crate) photos: Photos,
    pub(crate) health: Health,
}

/// An iPhone and the way to it.
#[derive(Clone, Debug)]
pub(crate) struct Open {
    pub(crate) id: DeviceId,
    pub(crate) iphone: Arc<dyn DeviceSession>,
}

impl fmt::Debug for Service {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Service").finish_non_exhaustive()
    }
}

impl Service {
    pub fn new(computer: Computer) -> Self {
        let (settings_file, settings) = SettingsFile::open(computer.folder.clone());
        Self {
            way: Way::new((computer.cable)(&settings.cable)),
            cable: computer.cable,
            copies: BackupStore::new(computer.folder.join("backups")),
            nicknames: NicknameStore::new(computer.folder.join("widgets")),
            settings: RwLock::new(settings),
            settings_file,
            vault: computer.vault,
            passing_keys: MemoryVault::default(),
            work: Mutex::new(None),
            iphone: RwLock::new(None),
            demo: RwLock::new(None),
            events: broadcast::channel(EVENTS).0,
            given_up: Notify::new(),
            enough_removed: AtomicBool::new(false),
            changing: AtomicUsize::new(0),
            address_books: computer.address_books,
            contact_copies: CopyStore::new(computer.folder.join("contacts")),
            agenda: Mutex::new(None),
            enough_contacts: AtomicBool::new(false),
            contacts_given_up: Notify::new(),
            photos: Photos::default(),
            health: Health::new(computer.folder.join("health")),
        }
    }

    /// News of the requests that take long.
    pub fn events(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    /// Whether the iPhone or the contacts are being changed, which is no time to end the program.
    pub fn is_changing(&self) -> bool {
        self.changing.load(Ordering::SeqCst) > 0
    }

    /// Where the copies of the screens of every iPhone are. Creates it before the first one.
    pub fn copies_folder(&self) -> Result<&Path, Failure> {
        Ok(self.copies.ready_root()?)
    }

    /// Nobody may be listening, and that is fine.
    pub(crate) fn tell(&self, event: Event) {
        drop(self.events.send(event));
    }

    pub(crate) fn chosen(&self) -> Settings {
        let settings = self.settings.read();
        settings.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn language(&self) -> Language {
        self.chosen().language.unwrap_or_default()
    }

    /// Name of the folder for what has no place, when one is needed.
    pub(crate) fn folder_name(&self) -> &'static str {
        Topic::other().name(self.language())
    }

    /// The open iPhone. Requests that change it wait for one another here.
    pub(crate) async fn work(&self) -> Result<MappedMutexGuard<'_, Work>, ServiceError> {
        let work = self.work.lock().await;
        MutexGuard::try_map(work, Option::as_mut).map_err(|_| ServiceError::NoIphone)
    }

    fn iphone(&self) -> Result<Arc<dyn DeviceSession>, ServiceError> {
        Ok(self.open_iphone()?.iphone)
    }

    pub(crate) fn open_iphone(&self) -> Result<Open, ServiceError> {
        let iphone = self.iphone.read().unwrap_or_else(PoisonError::into_inner);
        iphone.clone().ok_or(ServiceError::NoIphone)
    }

    /// The same, when nobody is changing it and it is still this one.
    pub(crate) fn work_of(&self, id: &DeviceId) -> Option<MappedMutexGuard<'_, Work>> {
        let work = MutexGuard::try_map(self.work.try_lock().ok()?, Option::as_mut).ok()?;
        (work.device.id == *id).then_some(work)
    }

    pub(crate) fn demo(&self) -> Option<Arc<SimulatedIphone>> {
        let demo = self.demo.read().unwrap_or_else(PoisonError::into_inner);
        demo.clone()
    }

    fn set_demo(&self, demo: Option<Arc<SimulatedIphone>>) {
        *self.demo.write().unwrap_or_else(PoisonError::into_inner) = demo;
    }

    fn set_iphone(&self, iphone: Option<Open>) {
        let is_another = {
            let mut now = self.iphone.write().unwrap_or_else(PoisonError::into_inner);
            let id = |open: &Option<Open>| open.as_ref().map(|open| open.id.clone());
            let is_another = id(&now) != id(&iphone);
            *now = iphone;
            is_another
        };
        // What was found on one iPhone says nothing about another.
        if is_another {
            self.photos.leave();
            self.health.leave();
        }
    }
}

/// The iPhone and its screens.
impl Service {
    /// The iPhones on the cable. Asking does not make any of them show anything.
    pub async fn devices(&self) -> Result<Vec<DetectedDevice>, Failure> {
        Ok(self.way.now().devices().await?)
    }

    /// Opens an iPhone. When it was already open, the draft goes on from where it was.
    ///
    /// The first time, the iPhone asks its owner whether to trust this computer.
    pub async fn connect(&self, id: DeviceId) -> Result<Home, Failure> {
        let iphone = Steady::connect(self.way.clone(), id).await?;
        let mut open = self.work.lock().await;
        let mut work = Work::read(iphone, &self.copies, BackupReason::Opened, now()).await?;
        if let Some(old) = open.as_ref().filter(|old| old.device.id == work.device.id) {
            work.keep_from(old, self.folder_name())?;
        }
        self.set_demo(None);
        Ok(self.show(&mut open, work))
    }

    /// Opens a made-up iPhone, always from the beginning.
    pub async fn start_demo(&self) -> Result<Home, Failure> {
        let iphone = SimulatedIphone::demo(DEMO_DELAY).into_shared();
        let mut open = self.work.lock().await;
        let shared: Arc<dyn DeviceSession> = iphone.clone();
        let mut work = Work::read(shared, &self.copies, BackupReason::Opened, now()).await?;
        self.set_demo(Some(iphone));
        // It starts from the beginning, even after another one.
        self.set_iphone(None);
        let history = SimulatedIphone::demo_history(now());
        self.health.start_with(work.device.id.clone(), history);
        let today = now().date();
        let uses = SimulatedIphone::demo_last_used().into_iter();
        work.last_uses = uses
            .map(|(bundle_id, days_ago)| {
                let date = |days: u32| today - time::Duration::days(days.into());
                let last_use = days_ago.map(date).map(|date| LastUse::On { date });
                (bundle_id, last_use.unwrap_or(LastUse::Never))
            })
            .collect();
        Ok(self.show(&mut open, work))
    }

    fn show(&self, open: &mut Option<Work>, mut work: Work) -> Home {
        work.nicknames = self.nicknames.read(&work.device.id);
        self.set_iphone(Some(Open {
            id: work.device.id.clone(),
            iphone: work.iphone.clone(),
        }));
        open.insert(work).home(self.language())
    }

    /// Closes the iPhone. What was not written is lost.
    pub async fn disconnect(&self) -> Result<(), Failure> {
        *self.work.lock().await = None;
        self.set_iphone(None);
        self.set_demo(None);
        Ok(())
    }

    /// Reads the open iPhone again and brings the draft along.
    pub async fn refresh(&self) -> Result<Home, Failure> {
        let mut work = self.work().await?;
        self.read_again(&mut work, BackupReason::Opened).await
    }

    pub(crate) async fn read_again(
        &self,
        work: &mut Work,
        reason: BackupReason,
    ) -> Result<Home, Failure> {
        let mut new = Work::read(work.iphone.clone(), &self.copies, reason, now()).await?;
        new.keep_from(work, self.folder_name())?;
        *work = new;
        Ok(work.home(self.language()))
    }

    /// The icon of an app or web clip, by the `icon` of the item.
    pub async fn icon(&self, identifier: String) -> Result<String, Failure> {
        let icon = self.iphone()?.icon_png(&identifier).await?;
        Ok(png_url(&icon))
    }

    /// The first screen as the iPhone draws it now, for the person to compare. Not every iPhone
    /// gives it.
    pub async fn first_screen(&self) -> Result<Option<String>, Failure> {
        let picture = self.iphone()?.first_screen_png().await?;
        Ok(picture.map(|png| png_url(&png)))
    }

    /// A screenshot that the person took since the interface started to look, or `None` when there is
    /// no other. The interface says which ones it `have`, or nothing when it starts.
    ///
    /// Nothing that was among the photos before is ever opened.
    pub async fn new_picture(
        &self,
        have: Option<Vec<String>>,
    ) -> Result<Option<PhonePicture>, Failure> {
        let work = self.work().await?;
        let (iphone, device) = (work.iphone.clone(), work.device.id.clone());
        drop(work);
        let names = iphone.screenshots().await?;
        let new = {
            let mut work = self.work().await?;
            if work.device.id != device {
                return Ok(None);
            }
            work.new_screenshots(names, have)
        };
        for name in new {
            match iphone.screenshot_png(&name).await {
                Ok(Some(png)) => {
                    let source = png_url(&png);
                    return Ok(Some(PhonePicture { name, source }));
                }
                // The iPhone is still saving it.
                Ok(None) => {}
                // It is not a screenshot, or it is gone. The others may be fine.
                Err(DeviceError::Refused(_) | DeviceError::UnexpectedReply(_)) => {
                    self.work().await?.leave_out(name);
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(None)
    }

    /// Battery and storage, as they are now.
    pub async fn condition(&self) -> Result<Condition, Failure> {
        Ok(self.iphone()?.condition().await?)
    }
}

/// The draft. Nothing here reaches the iPhone.
impl Service {
    /// What a change would give, to show it while the person drags. What it leaves empty is
    /// still there.
    pub async fn preview(&self, edit: Edit) -> Result<ScreensView, Failure> {
        let work = self.work().await?;
        Ok(work.screens(work.draft.preview(&edit)?))
    }

    /// Makes a change. One that does not fit is refused, unless the person said that what is in
    /// the way can go to another screen.
    pub async fn edit(&self, edit: Edit, make_room: bool) -> Result<DraftView, Failure> {
        let mut work = self.work().await?;
        if make_room {
            work.draft.apply_making_room(&edit, self.folder_name())?;
        } else {
            work.draft.apply(&edit)?;
        }
        Ok(work.after_a_change())
    }

    pub async fn undo(&self) -> Result<DraftView, Failure> {
        let mut work = self.work().await?;
        work.draft.undo();
        Ok(work.after_a_change())
    }

    pub async fn redo(&self) -> Result<DraftView, Failure> {
        let mut work = self.work().await?;
        work.draft.redo();
        Ok(work.after_a_change())
    }

    /// Goes back to the screens of the iPhone, as one more step.
    pub async fn reset(&self) -> Result<DraftView, Failure> {
        let mut work = self.work().await?;
        let layout = work.draft.snapshot().layout().clone();
        work.draft.replace(&layout)?;
        Ok(work.after_a_change())
    }

    /// What the person may want at hand, to start from.
    pub async fn guess_wishes(&self) -> Result<Wishes, Failure> {
        let work = self.work().await?;
        Ok(Wishes::guess(work.draft.snapshot(), &work.apps))
    }

    /// Organizes by the rules, without any AI.
    pub async fn organize(
        &self,
        wishes: Wishes,
        options: OrganizeOptions,
    ) -> Result<DraftView, Failure> {
        let mut work = self.work().await?;
        let layout = organize::organize(
            work.draft.snapshot(),
            work.draft.layout(),
            &work.apps,
            work.draft.grid(),
            &wishes,
            &options,
            self.language(),
        )?;
        work.draft.replace(&layout)?;
        Ok(work.after_a_change())
    }
}

/// Writing to the iPhone and going back.
impl Service {
    /// Prepares the draft for the person to say yes or no.
    pub async fn propose(&self) -> Result<ProposalView, Failure> {
        let mut work = self.work().await?;
        let proposal = Proposal::new(&work.draft)?;
        let (coming_back, after) = work.after_a_write();
        let view = ProposalView {
            fingerprint: proposal.fingerprint().to_owned(),
            changes: proposal.changes(),
            widgets: proposal.widgets().map(|item| item.id().clone()).collect(),
            coming_back,
            after,
        };
        work.proposal = Some(proposal);
        Ok(view)
    }

    /// Writes the proposal that the person approved, which is the one with this fingerprint.
    pub async fn write(&self, fingerprint: String) -> Result<Written, Failure> {
        let mut work = self.work().await?;
        let proposal = work.proposal.clone().ok_or(WriteError::NotApproved)?;
        let approved = proposal.approve(&fingerprint)?;
        let patience = self.chosen().patience;
        let progress = |step| self.tell(Event::Write { step });
        let iphone = work.iphone.clone();
        let change = Change::begin(&self.changing);
        let report =
            write::write(&*iphone, &self.copies, approved, patience, now(), &progress).await;
        drop(change);
        if matches!(report, Ok(_) | Err(WriteError::Unconfirmed { .. })) {
            // It may be done already, so the same yes is not good for a second time.
            work.proposal = None;
            work.sent = Some(work.draft.clone());
        }
        let report = report?;

        work.see_written(&report, &self.copies, now(), self.folder_name())?;
        let outcome = match &report.outcome {
            None => WriteOutcome::Ignored,
            Some(found) if found.is_as_asked() => WriteOutcome::Done,
            Some(_) => WriteOutcome::Different,
        };
        let found = report.outcome.unwrap_or_default();
        let language = self.language();
        Ok(Written {
            outcome,
            aftermath: work.aftermath(&found, &report.widgets, &report.before, language),
            differences: found.differences,
            backup: report.backup,
            home: work.home(language),
        })
    }

    pub async fn backups(&self) -> Result<BackupsView, Failure> {
        let device = self.work().await?.device.id.clone();
        let list = self.copies.list(&device)?;
        Ok(BackupsView {
            folder: self.copies.folder_of(&device).display().to_string(),
            backups: list.backups,
            unreadable: list.unreadable,
        })
    }

    /// Makes a copy of the screens as they are on the iPhone now.
    pub async fn save_backup(&self) -> Result<Backup, Failure> {
        let work = self.work().await?;
        let screens = work.iphone.read_icon_state().await?;
        let (device, reason) = (&work.device, BackupReason::Asked);
        Ok(self.copies.save(device, &screens, reason, now())?)
    }

    /// Adds a file to the copies, such as the one that the original script saves.
    pub async fn import_backup(&self, file: FileContent) -> Result<Backup, Failure> {
        let work = self.work().await?;
        let content = file.into_bytes();
        Ok(self.copies.import(&work.device, &content, now())?)
    }

    /// Shows a copy as it would be on the iPhone of now. The draft stays as it is.
    pub async fn look_at_backup(&self, id: BackupId) -> Result<BackupLook, Failure> {
        let work = self.work().await?;
        let back = self.bring_back(&work, &id)?;
        Ok(BackupLook {
            same: work.draft.is_on_the_iphone(&back.layout),
            screens: work.screens(work.draft.as_listed(&back.layout)),
            gone: back.gone,
            away: back.away,
            added: back.added,
        })
    }

    /// Takes a copy to the draft, for the person to look at before writing.
    pub async fn restore(&self, id: BackupId) -> Result<Restored, Failure> {
        let mut work = self.work().await?;
        let back = self.bring_back(&work, &id)?;
        work.draft.ask_for(&back.layout)?;
        Ok(Restored {
            draft: work.after_a_change(),
            gone: back.gone,
            away: back.away,
            added: back.added,
        })
    }

    fn bring_back(&self, work: &Work, id: &BackupId) -> Result<BroughtBack, Failure> {
        let copy = Snapshot::from_raw(&self.copies.read(&work.device.id, id)?);
        let carried = work.carry(copy.layout(), &copy, copy.layout(), self.folder_name())?;
        let is_gone = |id: &ItemId| {
            let app = copy.item(id).and_then(Item::bundle_id);
            app.is_some_and(|bundle_id| work.is_gone(bundle_id))
        };
        let (gone, away): (Vec<_>, Vec<_>) = carried.gone.into_iter().partition(is_gone);
        let names = |ids: Vec<ItemId>| work.names_of(&ids, &copy, self.language());
        Ok(BroughtBack {
            layout: carried.layout,
            gone: names(gone),
            away: names(away),
            added: carried.added,
        })
    }
}

/// A copy made of what the iPhone has now.
struct BroughtBack {
    layout: Layout,
    /// Names of the apps that the iPhone no longer has.
    gone: Vec<String>,
    /// Names of what else is not on the screens now.
    away: Vec<String>,
    added: Vec<ItemId>,
}

/// Finding and removing what is not used.
impl Service {
    /// The apps that the person installed: suggestions first, then the largest ones.
    pub async fn cleanup(&self) -> Result<Vec<CleanupApp>, Failure> {
        Ok(self.review(&*self.work().await?))
    }

    fn review(&self, work: &Work) -> Vec<CleanupApp> {
        let Settings {
            cleanup: policy,
            protections,
            ..
        } = self.chosen();
        let protections = Protections::new(&protections);
        let inventory = Inventory {
            apps: &work.apps,
            screens: work.draft.snapshot(),
            data_sizes: &work.data_sizes,
            last_uses: &work.last_uses,
        };
        let (today, language) = (now().date(), self.language());
        cleanup::review(inventory, &protections, policy, today, language)
    }

    /// Takes in what the person told about the last use of some apps. `None` forgets it.
    pub async fn set_last_uses(
        &self,
        uses: BTreeMap<String, Option<LastUse>>,
    ) -> Result<Vec<CleanupApp>, Failure> {
        let mut work = self.work().await?;
        for (bundle_id, last_use) in uses {
            match last_use {
                Some(last_use) => work.last_uses.insert(bundle_id, last_use),
                None => work.last_uses.remove(&bundle_id),
            };
        }
        Ok(self.review(&work))
    }

    /// Measures the documents and data of some apps. A few at a time, since each takes a while.
    pub async fn measure_data(&self, bundle_ids: Vec<String>) -> Result<DataSizes, Failure> {
        let work = self.work().await?;
        let (iphone, device) = (work.iphone.clone(), work.device.id.clone());
        drop(work);
        let sizes = iphone.data_sizes(&bundle_ids).await?;
        let mut work = self.work().await?;
        if work.device.id == device {
            work.data_sizes.extend(sizes.clone());
        }
        Ok(sizes)
    }

    /// Prepares a list of apps for the person to say yes or no.
    ///
    /// A protected app has to be in `warned` too: the ones that the person still wants to
    /// remove after reading why they are protected.
    pub async fn plan_removal(
        &self,
        chosen: Vec<String>,
        warned: Vec<String>,
    ) -> Result<PlanView, Failure> {
        let mut work = self.work().await?;
        let protections = Protections::new(&self.chosen().protections);
        let plan = RemovalPlan::new(&chosen, &warned, &work.apps, &protections)?;
        let view = PlanView {
            fingerprint: plan.fingerprint().to_owned(),
            apps: plan.apps().to_vec(),
        };
        work.plan = Some(plan);
        // Here and not when the removal starts, which may be after the person asks it to stop.
        self.enough_removed.store(false, Ordering::Relaxed);
        Ok(view)
    }

    /// Removes the apps of the list that the person approved, which is good for one time.
    pub async fn remove(&self, fingerprint: String) -> Result<Removed, Failure> {
        let mut work = self.work().await?;
        let plan = work.plan.take().ok_or(RemovalError::NotApproved)?;
        let approved = plan.approve(&fingerprint)?;
        let progress = |step| {
            let is_a_turn = matches!(step, RemovalStep::Removing { .. });
            if is_a_turn && self.enough_removed.load(Ordering::Relaxed) {
                return ControlFlow::Break(());
            }
            self.tell(Event::Removal { step });
            ControlFlow::Continue(())
        };
        let iphone = work.iphone.clone();
        let change = Change::begin(&self.changing);
        let report = removal::remove(&*iphone, &self.copies, approved, now(), &progress).await?;
        drop(change);
        let home = self.read_again(&mut work, BackupReason::AfterRemoval).await;
        Ok(Removed {
            apps: report.apps,
            backup: report.backup,
            stopped_by: report.stopped_by.map(|error| error.code().to_owned()),
            home: home.ok(),
        })
    }

    /// Lets the removal going on finish the app of the moment and leave the others alone.
    pub async fn stop_removal(&self) -> Result<(), Failure> {
        self.enough_removed.store(true, Ordering::Relaxed);
        Ok(())
    }
}

/// What the person chose.
impl Service {
    pub async fn about(&self) -> Result<About, Failure> {
        Ok(About {
            version: env!("CARGO_PKG_VERSION"),
            grid: GridSpec::default(),
            settings_lost: self.settings_file.was_lost(),
        })
    }

    pub async fn settings(&self) -> Result<Settings, Failure> {
        Ok(self.chosen())
    }

    /// Saves the settings and gives back what was saved, which may have been brought to limits.
    pub async fn save_settings(&self, settings: Settings) -> Result<Settings, Failure> {
        let settings = self.settings_file.save(settings)?;
        let old = {
            let chosen = self.settings.write();
            let mut chosen = chosen.unwrap_or_else(PoisonError::into_inner);
            std::mem::replace(&mut *chosen, settings.clone())
        };
        if settings.health.keep_history && !old.health.keep_history {
            self.keep_health(&settings.health)?;
        }
        let mut open = self.work.lock().await;
        if old.cable != settings.cable {
            // Each gateway only knows of its own changes, so a write or a removal going on has to
            // end first. The open iPhone goes on through the new one.
            self.way.change((self.cable)(&settings.cable));
        }
        if let Some(work) = open.as_mut() {
            // An app on the list may have become a protected one.
            work.plan = None;
        }
        Ok(settings)
    }
}

/// Marks a change while it goes on, however it ends. The iPhone and the contacts may change at the
/// same time.
pub(crate) struct Change<'a>(&'a AtomicUsize);

impl<'a> Change<'a> {
    pub(crate) fn begin(changing: &'a AtomicUsize) -> Self {
        changing.fetch_add(1, Ordering::SeqCst);
        Self(changing)
    }
}

impl Drop for Change<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The time of the computer, or the universal one when the system does not tell its zone.
pub(crate) fn now() -> OffsetDateTime {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
}

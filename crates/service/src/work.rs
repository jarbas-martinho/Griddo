//! The open iPhone and what the person is doing with it.

use std::{collections::BTreeSet, mem, sync::Arc};

use griddo_core::{
    CoreError,
    backup::{Backup, BackupReason, BackupStore},
    carry::{Carried, carry_over},
    cleanup::LastUses,
    compare::{Outcome, arrived},
    device::{DataSizes, DeviceError, DeviceInfo, DeviceSession, InstalledApp},
    draft::Draft,
    item::{Item, ItemId},
    layout::Layout,
    nickname::Nicknames,
    raw::RawIconState,
    removal::RemovalPlan,
    snapshot::Snapshot,
    stack::WidgetPlan,
    topics::Language,
    widget::{self, WidgetCheck, WidgetRef},
    write::{Proposal, WriteReport},
};
use time::OffsetDateTime;

use crate::view::{
    Aftermath, AppName, DraftView, Home, ItemView, ScreensView, WidgetCheckView, WidgetView,
    WidgetsView,
};

/// Everything about the open iPhone: the connection, what was read and what is being prepared.
#[derive(Debug)]
pub(crate) struct Work {
    pub(crate) iphone: Arc<dyn DeviceSession>,
    pub(crate) device: DeviceInfo,
    pub(crate) apps: Vec<InstalledApp>,
    pub(crate) draft: Draft,
    /// The copy with the screens as they are on the iPhone.
    pub(crate) copy: Option<Backup>,
    pub(crate) data_sizes: DataSizes,
    /// It tells a lot about the person, so it stays in memory and is gone when the app closes.
    pub(crate) last_uses: LastUses,
    /// What was shown for approval. Any change to the draft takes it back.
    pub(crate) proposal: Option<Proposal>,
    /// The last draft that was sent, unless it was seen on the iPhone when the write ended. It may
    /// show up later, or be there already.
    pub(crate) sent: Option<Draft>,
    pub(crate) plan: Option<RemovalPlan>,
    /// A change inside the widgets that was shown for approval.
    pub(crate) widget_plan: Option<WidgetPlan>,
    pub(crate) nicknames: Nicknames,
    /// The screens from before the person went to add a widget, to tell the new one.
    pub(crate) before_widgets: Option<Snapshot>,
    /// The screenshots that are not to be read, which are the ones from before somebody started to look.
    old_screenshots: Option<BTreeSet<String>>,
}

impl Work {
    /// Reads the iPhone and makes a copy of its screens.
    pub(crate) async fn read(
        iphone: Arc<dyn DeviceSession>,
        copies: &BackupStore,
        reason: BackupReason,
        now: OffsetDateTime,
    ) -> Result<Self, DeviceError> {
        let device = iphone.info().await?;
        let grid = iphone.grid().await?;
        let screens = iphone.read_icon_state().await?;
        let apps = iphone.apps().await?;
        let mut work = Self {
            iphone,
            device,
            apps,
            draft: Draft::new(Snapshot::from_raw(&screens), grid),
            copy: None,
            data_sizes: DataSizes::new(),
            last_uses: LastUses::new(),
            proposal: None,
            sent: None,
            plan: None,
            widget_plan: None,
            nicknames: Nicknames::default(),
            before_widgets: None,
            old_screenshots: None,
        };
        work.make_copy(&screens, copies, reason, now);
        Ok(work)
    }

    /// Takes in the screens that were seen at the end of a write, and goes on asking for what is not
    /// there.
    pub(crate) fn see_written(
        &mut self,
        report: &WriteReport,
        copies: &BackupStore,
        now: OffsetDateTime,
        folder_name: &str,
    ) -> Result<(), CoreError> {
        let screens = &report.after;
        self.make_copy(screens, copies, BackupReason::AfterWrite, now);
        let draft = Draft::new(Snapshot::from_raw(screens), self.draft.grid().clone());
        let sent = mem::replace(&mut self.draft, draft);
        self.keep_draft(&sent, report.outcome.as_ref(), folder_name)?;
        self.sent = self.draft.is_changed().then(|| self.draft.clone());
        Ok(())
    }

    /// Looking at the screens does not depend on the copy. Writing and removing do, and both
    /// check it by themselves.
    fn make_copy(
        &mut self,
        screens: &RawIconState,
        copies: &BackupStore,
        reason: BackupReason,
        now: OffsetDateTime,
    ) {
        let copy = copies.save_if_new(&self.device, screens, reason, now);
        if let Err(error) = &copy {
            tracing::warn!(code = error.code(), "the screens could not be copied");
        }
        self.copy = copy.ok();
    }

    /// Brings to this read what the person did over an older one of the same iPhone.
    pub(crate) fn keep_from(&mut self, old: &Self, folder_name: &str) -> Result<(), CoreError> {
        self.data_sizes.clone_from(&old.data_sizes);
        self.last_uses.clone_from(&old.last_uses);
        self.sent.clone_from(&old.sent);
        self.old_screenshots.clone_from(&old.old_screenshots);
        self.nicknames.clone_from(&old.nicknames);
        self.before_widgets.clone_from(&old.before_widgets);
        let arrived = self.arrived();
        self.keep_draft(&old.draft, arrived.as_ref(), folder_name)
    }

    /// Goes on with an older draft over the screens of now, where the last one that was sent may
    /// have `arrived`.
    fn keep_draft(
        &mut self,
        old: &Draft,
        arrived: Option<&Outcome>,
        folder_name: &str,
    ) -> Result<(), CoreError> {
        let from = old.snapshot();
        if from == self.draft.snapshot() {
            self.draft = old.clone();
            return Ok(());
        }
        // What was sent may be there by now, and then things are where they were asked to be.
        let sent = self.sent.as_ref().filter(|sent| sent.snapshot() == from);
        let arrived = sent.zip(arrived);
        let is_there = arrived.is_some_and(|(sent, found)| {
            sent.layout() == old.layout() && found.differences.is_empty()
        });
        if is_there || !old.is_changed() {
            return Ok(());
        }
        let expected = arrived.map_or(from.layout(), |(sent, _)| sent.layout());
        let carried = self.carry(old.layout(), from, expected, folder_name)?;
        if old.closes_gaps() {
            self.draft.ask_for(&carried.layout)
        } else {
            self.draft.replace(&carried.layout)
        }
    }

    /// What the iPhone did with the last draft that was sent, as far as this read tells.
    fn arrived(&self) -> Option<Outcome> {
        let sent = self.sent.as_ref()?;
        arrived(sent.layout(), sent.snapshot(), self.draft.snapshot())
    }

    /// A layout of another read, made of what the iPhone has now. The things of that read are
    /// `expected` to be where this other layout has them.
    pub(crate) fn carry(
        &self,
        layout: &Layout,
        from: &Snapshot,
        expected: &Layout,
        folder_name: &str,
    ) -> Result<Carried, CoreError> {
        let (now, grid) = (self.draft.snapshot(), self.draft.grid());
        carry_over(layout, from, expected, now, grid, folder_name)
    }

    /// The screenshots that came since the start and that the interface does not `have`. When it only
    /// starts to look, all of them are old.
    pub(crate) fn new_screenshots(
        &mut self,
        mut names: Vec<String>,
        have: Option<Vec<String>>,
    ) -> Vec<String> {
        let (Some(have), Some(old)) = (have, &self.old_screenshots) else {
            self.old_screenshots = Some(names.into_iter().collect());
            return Vec::new();
        };
        names.retain(|name| !old.contains(name) && !have.contains(name));
        names
    }

    /// Never offers a photo again.
    pub(crate) fn leave_out(&mut self, name: String) {
        self.old_screenshots.get_or_insert_default().insert(name);
    }

    /// Whether an app is not on the iPhone any more, and not only off its screens.
    ///
    /// The iPhone does not tell which of its own apps it still has.
    pub(crate) fn is_gone(&self, bundle_id: &str) -> bool {
        let mut apps = self.apps.iter();
        !bundle_id.starts_with("com.apple.") && apps.all(|app| app.bundle_id != bundle_id)
    }

    /// Tells the new draft, and takes back what was shown for approval.
    pub(crate) fn after_a_change(&mut self) -> DraftView {
        self.proposal = None;
        self.widget_plan = None;
        self.draft_view()
    }

    pub(crate) fn home(&self, language: Language) -> Home {
        let snapshot = self.draft.snapshot();
        let items = snapshot.items();
        Home {
            device: self.device.clone(),
            grid: self.draft.grid().clone(),
            items: items.map(|item| self.item_view(item, language)).collect(),
            library: self.library(),
            now: self.screens(self.draft.original().clone()),
            draft: self.draft_view(),
            copy: self.copy.clone(),
            aftermath: self.sent.as_ref().and_then(|sent| {
                let found = self.arrived()?;
                let (before, now) = (sent.snapshot(), self.draft.snapshot());
                let checks = widget::check(sent.layout(), before, now, self.draft.grid());
                Some(self.aftermath(&found, &checks, before, language))
            }),
            widgets: self.widgets(language),
        }
    }

    /// Every widget of the screens and of the stacks, with the names that the person gave.
    pub(crate) fn widgets(&self, language: Language) -> WidgetsView {
        let read = self.draft.snapshot();
        let named = self.nicknames.on(read);
        let widgets = widget::widgets(read).into_iter().map(|widget| WidgetView {
            app: read.names_of_apps(widget.owner.as_deref(), &self.apps, language),
            icon: widget.owner,
            claude: widget.claude,
            size: widget.size,
            has_choice: widget.has_choice,
            nickname: named.sure.get(&widget.at).cloned(),
            at: widget.at,
        });
        WidgetsView {
            widgets: widgets.collect(),
            doubts: named.doubts,
            can_change: self.iphone.takes_widget_changes(),
        }
    }

    /// What the iPhone did by itself with screens that were made of the read `before`.
    pub(crate) fn aftermath(
        &self,
        found: &Outcome,
        checks: &[WidgetCheck],
        before: &Snapshot,
        language: Language,
    ) -> Aftermath {
        // An app that was removed takes its widgets along, and that is no work of a write.
        let was_removed = |id: &&ItemId| {
            let owners = before.item(id).map(|item| self.owners_that_left(item));
            owners.is_some_and(|owners| {
                !owners.is_empty() && owners.into_iter().all(|owner| self.is_gone(owner))
            })
        };
        let missing = found.missing.iter().filter(|id| !was_removed(id));
        let named = self.nicknames.on(before);
        let checks = checks.iter().filter(|check| !was_removed(&&check.before));
        let checks = checks.map(|check| {
            let (item, member) = (check.before.clone(), None);
            let nickname = named.sure.get(&WidgetRef { item, member });
            let name = || {
                let item = before.item(&check.before);
                item.map(|item| before.name_of(item, &self.apps, language))
            };
            WidgetCheckView {
                id: check.now.clone(),
                name: nickname.cloned().or_else(name).unwrap_or_default(),
                position: check.position,
                content: check.content,
                had: check.members.0,
                has: check.members.1,
                reordered: check.reordered,
                confirmed: check.is_confirmed(),
            }
        });
        Aftermath {
            missing: self.names_of(missing, before, language),
            unexpected: found.unexpected.clone(),
            came_back: found.came_back.clone(),
            adjusted: found.adjusted.clone(),
            reset: found.reset.clone(),
            widgets: checks.collect(),
        }
    }

    /// The apps of something of an older read that is not on the screens any more. When only one
    /// widget is left of a stack, it is still there, and the others are the ones that left.
    fn owners_that_left<'a>(&self, item: &'a Item) -> Vec<&'a str> {
        let now = self.draft.snapshot().item(item.id());
        let here = now.map(Item::owners).unwrap_or_default();
        let all = item.owners().iter().map(String::as_str);
        let left: Vec<&str> = all
            .clone()
            .filter(|owner| !here.iter().any(|one| one == owner))
            .collect();
        // Two widgets of the same app do not tell which one left.
        if left.is_empty() { all.collect() } else { left }
    }

    /// Names of what is not on the screens any more, taken from an older read.
    pub(crate) fn names_of<'a>(
        &self,
        ids: impl IntoIterator<Item = &'a ItemId>,
        read: &Snapshot,
        language: Language,
    ) -> Vec<String> {
        let name = |id: &ItemId| match read.item(id) {
            Some(item) if item.kind().is_widget() => {
                read.names_of_apps(self.owners_that_left(item), &self.apps, language)
            }
            Some(item) => read.name_of(item, &self.apps, language),
            None => id.to_string(),
        };
        ids.into_iter().map(name).collect()
    }

    pub(crate) fn draft_view(&self) -> DraftView {
        let draft = &self.draft;
        DraftView {
            layout: draft.layout().clone(),
            cells: draft.cells(),
            changed: draft.is_changed(),
            can_undo: draft.can_undo(),
            can_redo: draft.can_redo(),
        }
    }

    /// Any layout with the items that the iPhone has now, ready to be drawn.
    pub(crate) fn screens(&self, layout: Layout) -> ScreensView {
        ScreensView {
            cells: self.draft.cells_of(&layout),
            layout,
        }
    }

    fn library(&self) -> Vec<AppName> {
        let apps = self.draft.snapshot().only_in_library(&self.apps);
        apps.into_iter().map(AppName::from).collect()
    }

    /// What a write brings back to the screens, and how they should be after it.
    pub(crate) fn after_a_write(&self) -> (Vec<ItemView>, ScreensView) {
        let apps = self.draft.snapshot().only_in_library(&self.apps);
        let coming_back: Vec<ItemView> = apps.into_iter().map(ItemView::from).collect();
        let ids = coming_back.iter().map(|app| &app.id);
        let layout = self.draft.after_a_write(ids);
        (coming_back, self.screens(layout))
    }

    fn item_view(&self, item: &Item, language: Language) -> ItemView {
        self.item_view_on(self.draft.snapshot(), item, language)
    }

    /// The same for something of other screens, such as the ones that a change would give.
    pub(crate) fn item_view_on(
        &self,
        snapshot: &Snapshot,
        item: &Item,
        language: Language,
    ) -> ItemView {
        let mut apps = self.apps.iter();
        let app = apps.find(|app| item.bundle_id() == Some(&app.bundle_id));
        let owner = item.owners().first().map(String::as_str);
        ItemView {
            id: item.id().clone(),
            kind: item.kind(),
            name: snapshot.name_of(item, &self.apps, language),
            size: item.size().clone(),
            span: self.draft.grid().span(item.size()),
            icon: item.icon_identifier().or(owner).map(str::to_owned),
            offloaded: app.is_some_and(|app| app.offloaded),
        }
    }
}

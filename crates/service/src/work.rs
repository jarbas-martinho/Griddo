//! The open iPhone and what the person is doing with it.

use std::sync::Arc;

use griddo_core::{
    CoreError,
    backup::{Backup, BackupReason, BackupStore},
    carry::{Carried, carry_over, carry_written},
    cleanup::LastUses,
    compare::has_arrived,
    device::{DataSizes, DeviceError, DeviceInfo, DeviceSession, InstalledApp},
    draft::Draft,
    item::{Item, ItemKind},
    layout::Layout,
    raw::RawIconState,
    removal::RemovalPlan,
    snapshot::Snapshot,
    topics::Language,
    write::Proposal,
};
use time::OffsetDateTime;

use crate::view::{AppName, DraftView, Home, ItemView, ScreensView};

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
    /// Whether the draft, as it is now, was sent to the iPhone and may still show up there.
    pub(crate) sent: bool,
    pub(crate) plan: Option<RemovalPlan>,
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
            sent: false,
            plan: None,
        };
        work.make_copy(&screens, copies, reason, now);
        Ok(work)
    }

    /// Takes in a newer read of the screens, with a draft that starts from them.
    pub(crate) fn see(
        &mut self,
        screens: &RawIconState,
        copies: &BackupStore,
        reason: BackupReason,
        now: OffsetDateTime,
    ) {
        self.draft = Draft::new(Snapshot::from_raw(screens), self.draft.grid().clone());
        self.proposal = None;
        self.sent = false;
        self.make_copy(screens, copies, reason, now);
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
        let (layout, from) = (old.draft.layout(), old.draft.snapshot());
        if from == self.draft.snapshot() {
            self.draft = old.draft.clone();
            self.sent = old.sent;
        } else if old.draft.is_changed()
            // It may have been written before the cable was pulled, and then nothing is left to do.
            && !(old.sent && has_arrived(layout, from, self.draft.snapshot()))
        {
            let layout = self.carry(layout, from, folder_name)?.layout;
            if old.draft.closes_gaps() {
                self.draft.ask_for(&layout)?;
            } else {
                self.draft.replace(&layout)?;
            }
            self.sent = old.sent;
        }
        self.data_sizes.clone_from(&old.data_sizes);
        self.last_uses.clone_from(&old.last_uses);
        Ok(())
    }

    /// A layout of another read, made of what the iPhone has now.
    pub(crate) fn carry(
        &self,
        layout: &Layout,
        from: &Snapshot,
        folder_name: &str,
    ) -> Result<Carried, CoreError> {
        let draft = &self.draft;
        carry_over(layout, from, draft.snapshot(), draft.grid(), folder_name)
    }

    /// Goes on asking for what was `asked` of the iPhone and is not all there.
    pub(crate) fn keep_asking(
        &mut self,
        asked: &Layout,
        before: &Snapshot,
        folder_name: &str,
    ) -> Result<(), CoreError> {
        let draft = &self.draft;
        let (now, grid) = (draft.snapshot(), draft.grid());
        let layout = carry_written(asked, before, now, grid, folder_name)?.layout;
        self.draft.ask_for(&layout)?;
        self.sent = true;
        Ok(())
    }

    /// Whether an app of an older read is not on the iPhone any more, and not only off its screens.
    ///
    /// The iPhone does not tell which of its own apps it still has.
    pub(crate) fn has_lost(&self, item: &Item) -> bool {
        let is_lost = |bundle_id: &str| {
            let mut apps = self.apps.iter();
            !bundle_id.starts_with("com.apple.") && apps.all(|app| app.bundle_id != bundle_id)
        };
        item.kind() == ItemKind::App && item.bundle_id().is_some_and(is_lost)
    }

    /// Tells the new draft, and takes back what was shown for approval.
    pub(crate) fn after_a_change(&mut self) -> DraftView {
        self.proposal = None;
        self.sent = false;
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
        }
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
        let snapshot = self.draft.snapshot();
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

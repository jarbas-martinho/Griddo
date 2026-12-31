//! The widgets one by one: finding the one that the person added, giving names, and trying stacks.

use griddo_core::{
    backup::BackupReason,
    draft::Draft,
    nickname::{NicknameError, Nicknames},
    snapshot::Snapshot,
    stack::{WidgetChange, WidgetChangeError, WidgetPlan, change_widgets},
    widget::{WidgetRef, found_since},
    write::WriteError,
};

use crate::{
    event::Event,
    failure::{Failure, ServiceError},
    service::{Change, Service, now},
    view::{FoundWidgets, Home, ScreensView, WidgetPlanView, WidgetsView, WriteOutcome, Written},
};

/// Where a person starts a chat with Claude. No official address opens an ordinary chat with its
/// first message, and what the person asks for must not go in an address anyway.
pub const CLAUDE_PAGE: &str = "https://claude.ai/new";

impl Service {
    /// Remembers the screens as they are now, before the person goes to add a widget.
    pub async fn mark_widgets(&self) -> Result<Home, Failure> {
        let mut work = self.work().await?;
        let home = self.read_again(&mut work, BackupReason::Opened).await?;
        work.before_widgets = Some(work.draft.snapshot().clone());
        Ok(home)
    }

    /// Reads the same iPhone and tells what came since. The draft goes on over the new read.
    pub async fn find_widgets(&self) -> Result<FoundWidgets, Failure> {
        let mut work = self.work().await?;
        if work.before_widgets.is_none() {
            return Err(ServiceError::NoWidgetsBefore.into());
        }
        let home = self.read_again(&mut work, BackupReason::Opened).await?;
        let before = work.before_widgets.as_ref();
        let found = before.map(|before| found_since(before, work.draft.snapshot()));
        let found = found.unwrap_or_default();
        Ok(FoundWidgets {
            home,
            new: found.new,
            changed: found.changed,
        })
    }

    /// Gives a name to a widget, on this computer only.
    pub async fn name_widget(
        &self,
        widget: WidgetRef,
        name: String,
    ) -> Result<WidgetsView, Failure> {
        self.change_names(|names, read| names.give(&widget, &name, read))
            .await
    }

    pub async fn forget_nickname(&self, name: String) -> Result<WidgetsView, Failure> {
        self.change_names(|names, _| {
            names.forget(&name);
            Ok(())
        })
        .await
    }

    async fn change_names(
        &self,
        change: impl FnOnce(&mut Nicknames, &Snapshot) -> Result<(), NicknameError>,
    ) -> Result<WidgetsView, Failure> {
        let mut work = self.work().await?;
        let mut names = work.nicknames.clone();
        change(&mut names, work.draft.snapshot())?;
        self.nicknames.save(&work.device.id, &names)?;
        work.nicknames = names;
        Ok(work.widgets(self.language()))
    }

    /// Shows what a change inside the widgets would give. It is made of the screens of the iPhone, so
    /// the draft cannot have anything open.
    pub async fn plan_widget_change(
        &self,
        change: WidgetChange,
    ) -> Result<WidgetPlanView, Failure> {
        let mut work = self.work().await?;
        if !work.iphone.takes_widget_changes() {
            return Err(WidgetChangeError::NotHere.into());
        }
        if work.draft.is_changed() {
            return Err(ServiceError::DraftOpen.into());
        }
        let read = work.draft.snapshot();
        let screens = read.compose(read.layout())?;
        let plan = WidgetPlan::new(&screens, work.draft.grid(), &change)?;
        let after = plan.after();
        let language = self.language();
        let items = after.items();
        let view = WidgetPlanView {
            fingerprint: plan.fingerprint().to_owned(),
            items: items
                .map(|item| work.item_view_on(&after, item, language))
                .collect(),
            after: ScreensView {
                cells: Draft::new(after.clone(), work.draft.grid().clone()).cells(),
                layout: after.layout().clone(),
            },
        };
        work.widget_plan = Some(plan);
        Ok(view)
    }

    /// Writes the change that the person approved, which is good for one time.
    pub async fn write_widget_change(&self, fingerprint: String) -> Result<Written, Failure> {
        let mut work = self.work().await?;
        let plan = work.widget_plan.take().ok_or(WriteError::NotApproved)?;
        let approved = plan.approve(&fingerprint)?;
        let patience = self.chosen().patience;
        let progress = |step| self.tell(Event::Write { step });
        let iphone = work.iphone.clone();
        let change = Change::begin(&self.changing);
        let report =
            change_widgets(&*iphone, &self.copies, approved, patience, now(), &progress).await;
        drop(change);
        let report = report?;
        work.sent = None;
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

    /// Does on the iPhone of the demonstration what the person would do with a finger: adds a widget
    /// made with Claude.
    pub async fn add_demo_widget(&self, size: String) -> Result<(), Failure> {
        let demo = self.demo().ok_or(WidgetChangeError::NotHere)?;
        let choice = format!("made-up-{}", now().unix_timestamp_nanos());
        demo.add_claude_widget(&size, &choice);
        Ok(())
    }
}

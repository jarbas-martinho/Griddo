//! Sending a new layout to the iPhone.
//!
//! The order matters: check the approval, read again, make a copy, build, check that nothing was
//! lost, send, and read until the iPhone shows what was asked for.

use std::time::Duration;

use plist::Value;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::OffsetDateTime;

use crate::{
    approval::ApprovedWrite,
    backup::{Backup, BackupError, BackupReason, BackupStore},
    carry::{match_items, on_read},
    check::{Problem, problems},
    compare::{Change, Outcome, changes, outcome},
    device::{DeviceError, DeviceSession},
    draft::Draft,
    error::CoreError,
    grid::GridSpec,
    item::{Item, ItemId, content_hash},
    layout::Layout,
    order::as_listed,
    raw::RawIconState,
    snapshot::Snapshot,
};

/// How patient to be while the iPhone shows the new screens, which can take some seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Patience {
    /// How many times to read the screens before saying that they are not as asked.
    pub reads: u32,
    /// Time between two reads, in milliseconds.
    pub wait_ms: u64,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            reads: 20,
            wait_ms: 500,
        }
    }
}

/// A layout that is ready to be shown to the person, who decides whether it is written.
#[derive(Clone, Debug)]
pub struct Proposal {
    before: Snapshot,
    grid: GridSpec,
    layout: Layout,
    fingerprint: String,
}

impl Proposal {
    /// Refuses a draft that changes nothing or that would not fit.
    pub fn new(draft: &Draft) -> Result<Self, WriteError> {
        if !draft.is_changed() {
            return Err(WriteError::NothingChanged);
        }
        let problems = draft.problems();
        if !problems.is_empty() {
            return Err(WriteError::DoesNotFit(problems));
        }
        let before = draft.snapshot().clone();
        let both = [
            before.compose(before.layout())?.to_value(),
            before.compose(draft.layout())?.to_value(),
        ];
        Ok(Self {
            before,
            grid: draft.grid().clone(),
            layout: draft.layout().clone(),
            fingerprint: content_hash(&Value::Array(both.to_vec())),
        })
    }

    /// Says exactly which change this is. The approval has to repeat it.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// From the screens as the iPhone lists them now, since a write also closes the empty places
    /// that it has.
    pub fn changes(&self) -> Vec<Change> {
        changes(self.before.layout(), &self.layout)
    }

    /// Widgets, whose settings the iPhone may forget when the screens are written.
    pub fn widgets(&self) -> impl Iterator<Item = &Item> {
        let items = self.before.items();
        items.filter(|item| item.kind().is_widget())
    }

    /// Takes the yes of the person, who has to have seen this proposal and not another.
    pub fn approve(&self, fingerprint: &str) -> Result<ApprovedProposal, WriteError> {
        if fingerprint == self.fingerprint {
            Ok(ApprovedProposal(self.clone()))
        } else {
            Err(WriteError::NotApproved)
        }
    }
}

/// A proposal that the person said yes to.
#[derive(Clone, Debug)]
pub struct ApprovedProposal(Proposal);

/// What is being done, for the person who waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum WriteStep {
    Reading,
    Copying,
    Writing,
    /// Reading back for the n-th time.
    Checking {
        read: u32,
    },
}

/// What the iPhone shows after a write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteResult {
    /// What was asked for, except maybe for the place of a widget among the icons.
    Done,
    /// The same as before. The iPhone does this without a word when its screen is locked.
    Ignored,
    /// Something in between.
    Different(Outcome),
}

#[derive(Clone, Debug, PartialEq)]
pub struct WriteReport {
    pub result: WriteResult,
    /// Apps that were only in the App Library and now have an icon on the last screen.
    pub came_back: Vec<ItemId>,
    /// Screens where the iPhone put widgets in other places, with everything else as asked.
    pub adjusted: Vec<usize>,
    /// Widgets that lost what the person had chosen in them, by their new ids.
    pub reset: Vec<ItemId>,
    /// The copy to go back to.
    pub backup: Backup,
    /// The screens as the iPhone shows them now.
    pub after: RawIconState,
}

#[derive(Debug, Error)]
pub enum WriteError {
    #[error("the new screens are the same as the current ones")]
    NothingChanged,
    #[error("the new screens do not fit on the iPhone: {0:?}")]
    DoesNotFit(Vec<Problem>),
    #[error("this is not the proposal that was approved")]
    NotApproved,
    /// Apps came or went since the person approved, so nothing was written.
    #[error("the iPhone changed since the last read")]
    IphoneChanged,
    /// The last check before sending found a mistake in Griddo itself.
    #[error("the new screens do not hold the same things, so nothing was written")]
    LostItems,
    #[error("the copy of the screens failed, so nothing was written: {0}")]
    Backup(#[from] BackupError),
    #[error("nothing was written: {0}")]
    Core(#[from] CoreError),
    #[error("nothing was written: {0}")]
    Device(#[from] DeviceError),
    /// The new screens were sent, and then it was not possible to look at the result.
    #[error("the iPhone could not be read after the write: {error}")]
    Unconfirmed {
        backup: Box<Backup>,
        error: DeviceError,
    },
}

impl WriteError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NothingChanged => "write.nothingChanged",
            Self::DoesNotFit(_) => "write.doesNotFit",
            Self::NotApproved => "write.notApproved",
            Self::IphoneChanged => "write.iphoneChanged",
            Self::LostItems => "write.lostItems",
            Self::Backup(error) => error.code(),
            Self::Core(error) => error.code(),
            Self::Device(error) => error.code(),
            Self::Unconfirmed { .. } => "write.unconfirmed",
        }
    }
}

/// Writes an approved proposal and looks at what the iPhone did with it.
pub async fn write(
    iphone: &dyn DeviceSession,
    copies: &BackupStore,
    ApprovedProposal(proposal): ApprovedProposal,
    patience: Patience,
    now: OffsetDateTime,
    progress: &(dyn Fn(WriteStep) + Send + Sync),
) -> Result<WriteReport, WriteError> {
    progress(WriteStep::Reading);
    let screens = iphone.read_icon_state().await?;
    let before = Snapshot::from_raw(&screens);
    let asked = on_this_read(&proposal, &before)?;

    progress(WriteStep::Copying);
    let device = iphone.info().await?;
    let backup = copies.save_if_new(&device, &screens, BackupReason::BeforeWrite, now)?;

    let new_screens = before.compose(&asked)?;
    if !have_the_same_things(&screens, &new_screens) {
        return Err(WriteError::LostItems);
    }

    progress(WriteStep::Writing);
    let sent = iphone.write_icon_state(ApprovedWrite::new(new_screens));
    if let Err(error) = sent.await
        && !may_have_arrived(&error)
    {
        return Err(error.into());
    }

    let after = read_until_settled(iphone, &asked, &before, patience, progress).await;
    let after = after.map_err(|error| WriteError::Unconfirmed {
        backup: Box::new(backup.clone()),
        error,
    })?;
    let seen = Snapshot::from_raw(&after);
    let result = outcome(&asked, &before, &seen);
    let (came_back, reset) = (result.came_back.clone(), result.reset.clone());
    let (result, adjusted) = if result.is_exact() {
        (WriteResult::Done, Vec::new())
    } else if seen.layout() == before.layout() {
        (WriteResult::Ignored, Vec::new())
    } else if result.is_as_asked() {
        (WriteResult::Done, result.adjusted)
    } else {
        (WriteResult::Different(result), Vec::new())
    };
    Ok(WriteReport {
        result,
        came_back,
        adjusted,
        reset,
        backup,
        after,
    })
}

/// The approved layout, made of the items of a newer read.
fn on_this_read(proposal: &Proposal, now: &Snapshot) -> Result<Layout, WriteError> {
    let matches = match_items(&proposal.before, now);
    let counts = [&proposal.before, now].map(|snapshot| snapshot.items().count());
    if counts != [matches.len(); 2] {
        return Err(WriteError::IphoneChanged);
    }
    let layout = on_read(&proposal.layout, &matches, now);
    let layout = as_listed(&layout, now, &proposal.grid);
    now.check_items(&layout)?;
    let problems = problems(now, &layout, &proposal.grid);
    if problems.is_empty() {
        Ok(layout)
    } else {
        Err(WriteError::DoesNotFit(problems))
    }
}

/// Looks only at the values, without trusting the rest of the core.
fn have_the_same_things(before: &RawIconState, after: &RawIconState) -> bool {
    let mut left: Vec<&Value> = before.loose_values().collect();
    for value in after.loose_values() {
        match left.iter().position(|candidate| *candidate == value) {
            Some(index) => left.swap_remove(index),
            None => return false,
        };
    }
    left.is_empty()
}

/// Whether a change may have reached the iPhone in spite of the error.
pub(crate) fn may_have_arrived(error: &DeviceError) -> bool {
    matches!(
        error,
        DeviceError::Disconnected | DeviceError::TimedOut(_) | DeviceError::UnexpectedReply(_)
    )
}

/// Reads until the iPhone shows what was asked for and stops changing, because the apps of the
/// App Library may take longer to get their icons.
async fn read_until_settled(
    iphone: &dyn DeviceSession,
    asked: &Layout,
    before: &Snapshot,
    patience: Patience,
    progress: &(dyn Fn(WriteStep) + Send + Sync),
) -> Result<RawIconState, DeviceError> {
    let mut read = 1;
    let mut last = None;
    loop {
        progress(WriteStep::Checking { read });
        let screens = iphone.read_icon_state().await?;
        let is_settled = last.as_ref() == Some(&screens);
        let is_done = || {
            let seen = Snapshot::from_raw(&screens);
            // With a change of nothing but the place of widgets, the old screens would pass too.
            seen.layout() != before.layout() && outcome(asked, before, &seen).is_as_asked()
        };
        if (is_settled && is_done()) || read >= patience.reads {
            return Ok(screens);
        }
        last = Some(screens);
        read += 1;
        tokio::time::sleep(Duration::from_millis(patience.wait_ms)).await;
    }
}

#[cfg(test)]
mod tests {
    use plist::Dictionary;

    use super::*;

    fn text(text: &str) -> Value {
        Value::String(text.to_owned())
    }

    fn folder(inside: Vec<Value>) -> Value {
        let pages = Value::Array(vec![Value::Array(inside)]);
        let fields = [("listType", text("folder")), ("iconLists", pages)];
        let fields = fields.map(|(key, value)| (key.to_owned(), value));
        Value::Dictionary(Dictionary::from_iter(fields))
    }

    fn screens(dock: Vec<Value>, page: Vec<Value>) -> RawIconState {
        RawIconState::from_lists(dock, vec![page])
    }

    #[test]
    fn the_last_check_finds_whatever_was_lost_repeated_or_changed() {
        let before = screens(vec![text("a")], vec![folder(vec![text("b"), text("b")])]);
        let same = |names: &[&str]| {
            let page = names.iter().map(|name| text(name)).collect();
            have_the_same_things(&before, &screens(Vec::new(), page))
        };

        assert!(same(&["b", "a", "b"]));
        for wrong in [&["a", "b"][..], &["a", "a", "b", "b"], &["a", "b", "c"]] {
            assert!(!same(wrong), "{wrong:?}");
        }
    }
}

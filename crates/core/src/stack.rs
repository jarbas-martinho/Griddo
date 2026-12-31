//! Changes inside the widgets themselves: stacks put together, sorted and taken apart, and copies.
//!
//! [`Snapshot::compose`] only moves what the iPhone already has, and stays that way. What is here
//! makes new values, so each change is one of a short list, is checked by a second look at what came
//! out, and has a plan and an approval of its own. Only an iPhone that says that it takes these
//! changes gets them, and so far that is the simulated one.

use std::collections::BTreeSet;

use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use time::OffsetDateTime;

use crate::{
    approval::ApprovedWrite,
    backup::{BackupReason, BackupStore},
    check::size_of,
    compare::outcome,
    device::DeviceSession,
    grid::GridSpec,
    item::{CHOICE_KEY, GridSize, Item, ItemId, ItemKind, content_hash},
    layout::{Entry, Layout},
    order::as_listed,
    raw::RawIconState,
    snapshot::Snapshot,
    widget::{self, MEMBER_KEY, Part},
    write::{Patience, WriteError, WriteReport, WriteStep, may_have_arrived, read_until},
};

/// iOS does not take more widgets than this in one stack.
const MAX_IN_A_STACK: usize = 10;

/// What only a widget that is alone has. The rest goes along when it enters a stack.
const ONLY_ALONE: &[&str] = &[
    "displayIdentifier",
    "elements",
    "gridSize",
    "iconLists",
    "iconModDate",
    "iconType",
    CHOICE_KEY,
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum WidgetChange {
    /// Puts a widget at the end of a stack, or makes a stack of two widgets.
    Stack { widget: ItemId, onto: ItemId },
    /// Sorts the members of a stack. The list has the place of each one before.
    Reorder { stack: ItemId, order: Vec<usize> },
    /// Takes a member out of a stack and puts it after the stack.
    Separate { stack: ItemId, member: usize },
    /// Adds another widget of the same kind and size, with nothing chosen in it.
    Duplicate { widget: ItemId },
}

#[derive(Debug, Error)]
pub enum WidgetChangeError {
    #[error("this iPhone does not take changes in its widgets")]
    NotHere,
    #[error("there is no such widget")]
    UnknownWidget,
    #[error("this is not the kind of widget that the change is about")]
    WrongKind,
    #[error("the widgets have different sizes")]
    DifferentSizes,
    #[error("the space that the widget takes is not known")]
    UnknownSize,
    #[error("the stack is full")]
    StackIsFull,
    /// iOS drops one of two widgets that hold the same thing.
    #[error("both widgets show the same thing")]
    SameChoice,
    #[error("the order is not made of the members of the stack")]
    BadOrder,
    #[error("there is no room for one more widget")]
    NoRoom,
    #[error(transparent)]
    Write(#[from] WriteError),
}

impl WidgetChangeError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotHere => "widget.notHere",
            Self::UnknownWidget => "widget.unknown",
            Self::WrongKind => "widget.wrongKind",
            Self::DifferentSizes => "widget.differentSizes",
            Self::UnknownSize => "widget.unknownSize",
            Self::StackIsFull => "widget.stackIsFull",
            Self::SameChoice => "widget.sameChoice",
            Self::BadOrder => "widget.badOrder",
            Self::NoRoom => "widget.noRoom",
            Self::Write(error) => error.code(),
        }
    }
}

/// A change that is ready to be shown to the person, who decides whether it is written.
#[derive(Clone, Debug)]
pub struct WidgetPlan {
    before: RawIconState,
    after: RawIconState,
    grid: GridSpec,
    fingerprint: String,
}

impl WidgetPlan {
    pub fn new(
        before: &RawIconState,
        grid: &GridSpec,
        change: &WidgetChange,
    ) -> Result<Self, WidgetChangeError> {
        let mut screens = Screens::new(before, grid);
        let adds_one = matches!(change, WidgetChange::Duplicate { .. });
        match change {
            WidgetChange::Stack { widget, onto } => screens.stack(widget, onto)?,
            WidgetChange::Reorder { stack, order } => screens.reorder(stack, order)?,
            WidgetChange::Separate { stack, member } => screens.separate(stack, *member)?,
            WidgetChange::Duplicate { widget } => screens.duplicate(widget)?,
        }
        let after = screens.finish()?;
        if after == *before {
            return Err(WriteError::NothingChanged.into());
        }
        if !is_sound(before, &after, adds_one) {
            return Err(WriteError::LostItems.into());
        }
        let both = Value::Array(vec![before.to_value(), after.to_value()]);
        Ok(Self {
            fingerprint: content_hash(&both),
            before: before.clone(),
            after,
            grid: grid.clone(),
        })
    }

    /// Goes back with the yes of the person, to say what it is about.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// The screens as they will be.
    pub fn after(&self) -> Snapshot {
        Snapshot::from_raw(&self.after)
    }

    pub fn approve(&self, fingerprint: &str) -> Result<ApprovedPlan, WriteError> {
        if fingerprint == self.fingerprint {
            Ok(ApprovedPlan(self.clone()))
        } else {
            Err(WriteError::NotApproved)
        }
    }
}

/// A plan that the person said yes to.
#[derive(Clone, Debug)]
pub struct ApprovedPlan(WidgetPlan);

/// Writes an approved change and looks at what the iPhone did with it. The ids of the report are
/// those of the screens that were asked for, which `before` has.
pub async fn change_widgets(
    iphone: &dyn DeviceSession,
    copies: &BackupStore,
    ApprovedPlan(plan): ApprovedPlan,
    patience: Patience,
    now: OffsetDateTime,
    progress: &(dyn Fn(WriteStep) + Send + Sync),
) -> Result<WriteReport, WidgetChangeError> {
    if !iphone.takes_widget_changes() {
        return Err(WidgetChangeError::NotHere);
    }
    progress(WriteStep::Reading);
    let screens = iphone.read_icon_state().await.map_err(WriteError::from)?;
    let is_the_same =
        |other: &RawIconState| content_hash(&screens.to_value()) == content_hash(&other.to_value());
    // The new values were made of the ones that were read, so nothing at all may be different.
    if !is_the_same(&plan.before) {
        return Err(WriteError::IphoneChanged.into());
    }

    progress(WriteStep::Copying);
    let device = iphone.info().await.map_err(WriteError::from)?;
    let backup = copies
        .save_if_new(&device, &screens, BackupReason::BeforeWrite, now)
        .map_err(WriteError::from)?;

    progress(WriteStep::Writing);
    let sent = iphone.write_icon_state(ApprovedWrite::new(plan.after.clone()));
    if let Err(error) = sent.await
        && !may_have_arrived(&error)
    {
        return Err(WriteError::from(error).into());
    }

    let asked = plan.after();
    let found = |seen: &RawIconState| {
        let seen = Snapshot::from_raw(seen);
        let widgets = widget::check(asked.layout(), &asked, &seen, &plan.grid);
        (outcome(asked.layout(), &asked, &seen), widgets)
    };
    let is_done = |seen: &RawIconState| {
        let (outcome, widgets) = found(seen);
        let is_whole = |check: &widget::WidgetCheck| !check.reordered;
        outcome.is_as_asked() && widgets.iter().all(is_whole)
    };
    let after = read_until(iphone, &is_done, patience, progress).await;
    let after = after.map_err(|error| WriteError::Unconfirmed {
        backup: Box::new(backup.clone()),
        error,
    })?;
    let did_nothing = is_the_same(&after);
    let (outcome, widgets) = found(&after);
    Ok(WriteReport {
        outcome: (!did_nothing).then_some(outcome),
        widgets: if did_nothing { Vec::new() } else { widgets },
        before: asked,
        backup,
        after,
    })
}

/// The screens while they change.
struct Screens<'a> {
    read: Snapshot,
    grid: &'a GridSpec,
    dock: Vec<Value>,
    pages: Vec<Vec<Value>>,
    /// Every name in use, inside the stacks too.
    names: BTreeSet<String>,
    seed: String,
}

impl<'a> Screens<'a> {
    fn new(raw: &RawIconState, grid: &'a GridSpec) -> Self {
        let mut names = BTreeSet::new();
        raw.loose_values()
            .for_each(|value| collect_names(value, &mut names));
        Self {
            read: Snapshot::from_raw(raw),
            grid,
            dock: raw.dock().to_vec(),
            pages: raw.pages().to_vec(),
            names,
            seed: content_hash(&raw.to_value()),
        }
    }

    /// The screen and the place in its list, which are the same in the layout and in the raw lists.
    fn find(&self, id: &ItemId) -> Result<(usize, usize, Item), WidgetChangeError> {
        let mut pages = self.read.layout().pages.iter().enumerate();
        let place = pages.find_map(|(screen, page)| {
            let is_it = |entry: &Entry| matches!(entry, Entry::Item { id: other } if other == id);
            Some((screen, page.iter().position(is_it)?))
        });
        let item = self.read.item(id).cloned();
        let ((screen, index), item) = place.zip(item).ok_or(WidgetChangeError::UnknownWidget)?;
        if self.grid.span(item.size()).is_none() {
            return Err(WidgetChangeError::UnknownSize);
        }
        Ok((screen, index, item))
    }

    fn find_kind(
        &self,
        id: &ItemId,
        kind: ItemKind,
    ) -> Result<(usize, usize, Item), WidgetChangeError> {
        let found = self.find(id)?;
        if found.2.kind() == kind {
            Ok(found)
        } else {
            Err(WidgetChangeError::WrongKind)
        }
    }

    fn stack(&mut self, widget: &ItemId, onto: &ItemId) -> Result<(), WidgetChangeError> {
        let (from_screen, from_index, moved) = self.find_kind(widget, ItemKind::Widget)?;
        let (screen, index, target) = self.find(onto)?;
        if widget == onto || !target.kind().is_widget() {
            return Err(WidgetChangeError::WrongKind);
        }
        if moved.size() != target.size() {
            return Err(WidgetChangeError::DifferentSizes);
        }
        let (moved, there) = (widget::parts(&moved), widget::parts(&target));
        if moved.len() + there.len() > MAX_IN_A_STACK {
            return Err(WidgetChangeError::StackIsFull);
        }
        let is_there = |part: &Part<'_>| {
            let mut there = there.iter();
            part.choice().is_some() && there.any(|other| other.choice() == part.choice())
        };
        if moved.iter().any(is_there) {
            return Err(WidgetChangeError::SameChoice);
        }
        let members = there.iter().chain(&moved).map(as_member).collect();
        self.pages[screen][index] = stack_of(&target, members);
        self.pages[from_screen].remove(from_index);
        Ok(())
    }

    fn reorder(&mut self, stack: &ItemId, order: &[usize]) -> Result<(), WidgetChangeError> {
        let (screen, index, stack) = self.find_kind(stack, ItemKind::WidgetStack)?;
        let parts = widget::parts(&stack);
        let mut sorted = order.to_vec();
        sorted.sort_unstable();
        if !sorted.into_iter().eq(0..parts.len()) {
            return Err(WidgetChangeError::BadOrder);
        }
        if order.is_sorted() {
            return Err(WriteError::NothingChanged.into());
        }
        let members = order.iter().map(|&member| as_member(&parts[member]));
        self.pages[screen][index] = stack_of(&stack, members.collect());
        Ok(())
    }

    fn separate(&mut self, stack: &ItemId, member: usize) -> Result<(), WidgetChangeError> {
        let (screen, index, stack) = self.find_kind(stack, ItemKind::WidgetStack)?;
        let mut parts = widget::parts(&stack);
        if member >= parts.len() {
            return Err(WidgetChangeError::UnknownWidget);
        }
        let taken = parts.remove(member);
        let name = self.new_name();
        let apart = as_alone(&taken, taken.choice(), Value::String(name));
        self.pages[screen][index] = match parts.as_slice() {
            // What the iPhone does by itself forgets the choice, so this does it first.
            [last] => {
                let fields = stack.raw().as_dictionary();
                let name = fields.and_then(|fields| fields.get("displayIdentifier"));
                let name = name.cloned();
                let name = name.unwrap_or_else(|| Value::String(self.new_name()));
                as_alone(last, last.choice(), name)
            }
            _ => stack_of(&stack, parts.iter().map(as_member).collect()),
        };
        self.put_after(screen, index, apart)
    }

    fn duplicate(&mut self, widget: &ItemId) -> Result<(), WidgetChangeError> {
        let (screen, index, widget) = self.find_kind(widget, ItemKind::Widget)?;
        let name = Value::String(self.new_name());
        let parts = widget::parts(&widget);
        let part = parts.first().ok_or(WidgetChangeError::UnknownWidget)?;
        // What to show in it is for the person to choose on the iPhone. Two widgets with the same
        // choice do not last, and nobody but Claude can make a new one.
        let copy = as_alone(part, None, name);
        self.put_after(screen, index, copy)
    }

    /// Puts a widget after another one, or on a new screen after theirs.
    fn put_after(
        &mut self,
        screen: usize,
        index: usize,
        widget: Value,
    ) -> Result<(), WidgetChangeError> {
        let mut page = self.pages[screen].clone();
        page.insert(index + 1, widget.clone());
        if self.fits(&page) {
            self.pages[screen] = page;
        } else if self.pages.len() < usize::from(self.grid.max_pages) {
            self.pages.insert(screen + 1, vec![widget]);
        } else {
            return Err(WidgetChangeError::NoRoom);
        }
        Ok(())
    }

    fn fits(&self, page: &[Value]) -> bool {
        let page = RawIconState::from_lists(Vec::new(), vec![page.to_vec()]);
        let page = Snapshot::from_raw(&page);
        let mut entries = page.layout().pages.iter().flatten();
        let sizes: Vec<&GridSize> = entries
            .by_ref()
            .map(|entry| size_of(&page, entry))
            .collect();
        self.grid.fits(sizes)
    }

    /// A name for a new widget, shaped like the ones of the iPhone. It only tells the instance, and
    /// says nothing of what is in it.
    fn new_name(&mut self) -> String {
        let mut turn = 0_u32;
        loop {
            let hash = Sha256::digest(format!("griddo:{}:{turn}", self.seed));
            let hex: String = hash.iter().map(|byte| format!("{byte:02X}")).collect();
            let name = format!(
                "{}-{}-4{}-A{}-{}",
                &hex[..8],
                &hex[8..12],
                &hex[13..16],
                &hex[17..20],
                &hex[20..32]
            );
            if self.names.insert(name.clone()) {
                return name;
            }
            turn += 1;
        }
    }

    fn finish(mut self) -> Result<RawIconState, WidgetChangeError> {
        self.pages.retain(|page| !page.is_empty());
        if !self.pages.iter().all(|page| self.fits(page)) {
            return Err(WidgetChangeError::NoRoom);
        }
        let raw = RawIconState::from_lists(self.dock, self.pages);
        let read = Snapshot::from_raw(&raw);
        let layout: Layout = as_listed(read.layout(), &read, self.grid);
        let raw = read.compose(&layout).map_err(WriteError::from)?;
        Ok(raw)
    }
}

fn collect_names(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::Dictionary(fields) => {
            for (key, value) in fields {
                match value.as_string() {
                    Some(name) if key.ends_with("dentifier") => {
                        names.insert(name.to_uppercase());
                    }
                    _ => collect_names(value, names),
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_names(value, names);
            }
        }
        _ => {}
    }
}

fn as_member(part: &Part<'_>) -> Value {
    let mut fields = part.fields().clone();
    for key in ONLY_ALONE {
        fields.remove(key);
    }
    fields.remove(MEMBER_KEY);
    if let Some(choice) = part.choice() {
        fields.insert(MEMBER_KEY.into(), choice.clone());
    }
    Value::Dictionary(fields)
}

fn as_alone(part: &Part<'_>, choice: Option<&Value>, name: Value) -> Value {
    let mut fields = part.fields().clone();
    for key in ONLY_ALONE {
        fields.remove(key);
    }
    fields.remove(MEMBER_KEY);
    fields.insert("displayIdentifier".into(), name);
    let size = part.size().as_str().to_owned();
    fields.insert("gridSize".into(), Value::String(size));
    fields.insert("iconType".into(), Value::String("custom".into()));
    if let Some(choice) = choice {
        fields.insert(CHOICE_KEY.into(), choice.clone());
    }
    Value::Dictionary(fields)
}

/// A stack in the place of a widget, or the same stack with other members.
fn stack_of(target: &Item, members: Vec<Value>) -> Value {
    let old = target.raw().as_dictionary();
    let mut fields = match target.kind() {
        ItemKind::WidgetStack => old.cloned().unwrap_or_default(),
        _ => {
            // Fields that nobody knows are about the widget, and went into its member.
            let kept = ["displayIdentifier", "gridSize", "iconModDate", "iconType"];
            let kept = kept.into_iter().filter_map(|key| {
                let value = old?.get(key)?;
                Some((key.to_owned(), value.clone()))
            });
            let mut fields: Dictionary = kept.collect();
            fields.insert("iconLists".into(), Value::Array(Vec::new()));
            fields
        }
    };
    // Here it only says which one is on top, and that is the first one.
    let first = members.first().and_then(Value::as_dictionary);
    match first.and_then(|first| first.get(MEMBER_KEY)).cloned() {
        Some(first) => fields.insert(CHOICE_KEY.into(), first),
        None => fields.remove(CHOICE_KEY),
    };
    fields.insert("elements".into(), Value::Array(members));
    Value::Dictionary(fields)
}

/// Looks only at what came out: the same apps and sites, the same widgets with the same choices, and
/// at most one more, with none.
fn is_sound(before: &RawIconState, after: &RawIconState, adds_one: bool) -> bool {
    let [before, after] = [before, after].map(Snapshot::from_raw);
    let icons = |read: &Snapshot| -> Vec<(ItemId, String)> {
        let items = read.items().filter(|item| !item.kind().is_widget());
        items
            .map(|item| (item.id().clone(), content_hash(item.raw())))
            .collect()
    };
    let widgets = |read: &Snapshot| {
        let all = widget::all(read).into_iter();
        let mut all: Vec<_> = all
            .map(|(_, part)| {
                let choice = part.choice().map(content_hash);
                (part.kind(), part.size().clone(), choice)
            })
            .collect();
        all.sort();
        all
    };
    let (old, mut new) = (widgets(&before), widgets(&after));
    for widget in &old {
        let Some(index) = new.iter().position(|other| other == widget) else {
            return false;
        };
        new.remove(index);
    }
    let is_new_empty = new.iter().all(|(_, _, choice)| choice.is_none());
    icons(&before) == icons(&after) && new.len() == usize::from(adds_one) && is_new_empty
}

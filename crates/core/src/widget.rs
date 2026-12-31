//! The widgets one by one, alone or inside a stack, and what became of each after a write.
//!
//! Three things are kept apart here: which instance it is, what kind of widget it is, and what the
//! person chose in it. Two widgets of the same app and size may show different things. What was
//! chosen never leaves this crate: the interface only learns whether it is still the same.

use std::{collections::BTreeSet, sync::LazyLock};

use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};

use crate::{
    check::size_of,
    compare::match_items,
    grid::{Cell, GridSpec},
    item::{GridSize, Item, ItemId, ItemKind, content_hash},
    layout::{Entry, Layout},
    snapshot::Snapshot,
};

/// The field that names a member of a stack, which is also what the person chose in it.
pub(crate) const MEMBER_KEY: &str = "uniqueIdentifier";

/// One widget: an item of the screens or, inside a stack, one of its members.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WidgetRef {
    pub item: ItemId,
    /// Place inside the stack, counted from the top. `None` for a widget that is alone.
    pub member: Option<usize>,
}

/// What is known about the kind of a widget that belongs to the Claude app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ClaudeWidget {
    /// Made by the person in a chat.
    Custom,
    /// A quick way into the app, such as a new chat or the camera.
    Shortcut,
    /// No real sample told this kind yet, so nobody should guess.
    Unidentified,
}

#[derive(Deserialize)]
struct Known {
    claude: KnownClaude,
}

/// The kinds stay empty until they are seen on a real iPhone.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KnownClaude {
    bundle_ids: Vec<String>,
    custom: Vec<String>,
    shortcut: Vec<String>,
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static KNOWN: LazyLock<Known> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/widgets.json")).expect("valid list of widgets")
});

/// A widget as the iPhone describes it.
#[derive(Clone, Copy)]
pub(crate) struct Part<'a> {
    fields: &'a Dictionary,
    size: &'a GridSize,
    /// What the person chose in it. In a stack it is also the only thing that names a member.
    choice: Option<&'a Value>,
}

impl<'a> Part<'a> {
    pub(crate) fn fields(&self) -> &'a Dictionary {
        self.fields
    }

    /// The app that the widget belongs to.
    pub(crate) fn owner(&self) -> Option<&'a str> {
        crate::item::owner_of(self.fields)
    }

    pub(crate) fn kind(&self) -> String {
        crate::item::widget_signature(self.fields)
    }

    pub(crate) fn choice(&self) -> Option<&'a Value> {
        self.choice
    }

    pub(crate) fn size(&self) -> &'a GridSize {
        self.size
    }

    pub(crate) fn claude(&self) -> Option<ClaudeWidget> {
        let known = &KNOWN.claude;
        let is_in = |list: &[String], id: &str| list.iter().any(|other| other == id);
        let owner = self.owner()?;
        if !is_in(&known.bundle_ids, owner) {
            return None;
        }
        let kind = crate::item::text(self.fields, "widgetIdentifier").unwrap_or_default();
        Some(if is_in(&known.custom, kind) {
            ClaudeWidget::Custom
        } else if is_in(&known.shortcut, kind) {
            ClaudeWidget::Shortcut
        } else {
            ClaudeWidget::Unidentified
        })
    }
}

/// The widgets of one item: none for an app, one for a widget, and all the members of a stack.
pub(crate) fn parts(item: &Item) -> Vec<Part<'_>> {
    let Some(fields) = item.raw().as_dictionary() else {
        return Vec::new();
    };
    let size = item.size();
    match item.kind() {
        ItemKind::Widget => {
            // A widget may also come as a list with one element, which is the one that has the kind.
            let mut inside = members(fields);
            let inside = inside.next().unwrap_or(fields);
            vec![Part {
                fields: inside,
                size,
                choice: item.choice(),
            }]
        }
        ItemKind::WidgetStack => members(fields)
            .map(|fields| Part {
                fields,
                size,
                choice: fields.get(MEMBER_KEY),
            })
            .collect(),
        ItemKind::App | ItemKind::WebClip | ItemKind::Unknown => Vec::new(),
    }
}

fn members(fields: &Dictionary) -> impl Iterator<Item = &Dictionary> {
    let elements = fields.get("elements").and_then(Value::as_array);
    let elements = elements.into_iter().flatten();
    elements.filter_map(Value::as_dictionary)
}

/// Every widget of a read, in the order of the screens.
pub(crate) fn all(read: &Snapshot) -> Vec<(WidgetRef, Part<'_>)> {
    let items = read.layout().item_ids().filter_map(|id| read.item(id));
    items
        .flat_map(|item| {
            let is_stack = item.kind() == ItemKind::WidgetStack;
            let parts = parts(item).into_iter().enumerate();
            parts.map(move |(index, part)| {
                let at = WidgetRef {
                    item: item.id().clone(),
                    member: is_stack.then_some(index),
                };
                (at, part)
            })
        })
        .collect()
}

/// A widget for the person to tell from the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Widget {
    pub at: WidgetRef,
    /// Bundle id of its app.
    pub owner: Option<String>,
    pub claude: Option<ClaudeWidget>,
    pub size: GridSize,
    /// Whether the iPhone told what the person chose in it, which is the only way to check it later.
    pub has_choice: bool,
}

/// Every widget on the screens and inside the stacks, in the order of the screens.
pub fn widgets(read: &Snapshot) -> Vec<Widget> {
    let all = all(read).into_iter();
    all.map(|(at, part)| Widget {
        at,
        owner: part.owner().map(str::to_owned),
        claude: part.claude(),
        size: part.size().clone(),
        has_choice: part.choice().is_some(),
    })
    .collect()
}

/// What came to the screens since an older read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Widgets that were not there.
    pub new: Vec<WidgetRef>,
    /// Widgets that were there and now show something else, as when the person edits one.
    pub changed: Vec<WidgetRef>,
}

/// Compares two reads of the same iPhone. Nothing new is not a mistake: iOS may take a while, or
/// the person may have used a widget that was there.
pub fn found_since(before: &Snapshot, now: &Snapshot) -> Found {
    let matches = match_items(now, before, before.layout());
    let mut old = all(before);
    let mut new = all(now);
    let mut found = Found::default();
    let same_item = |now: &WidgetRef, old: &WidgetRef| matches.get(&now.item) == Some(&old.item);
    let alike = |now: &Part<'_>, old: &Part<'_>| now.kind() == old.kind() && now.size == old.size;
    let same_choice =
        |now: &Part<'_>, old: &Part<'_>| now.choice.is_some() && now.choice == old.choice;
    // The surest first. The place in the stack does not count, since the person may change it.
    for clue in 0..4 {
        new.retain(|(at, part)| {
            let same = old.iter().position(|(old_at, old_part)| {
                alike(part, old_part)
                    && match clue {
                        0 => same_item(at, old_at) && same_choice(part, old_part),
                        1 => same_choice(part, old_part),
                        2 => same_item(at, old_at),
                        _ => true,
                    }
            });
            if let Some(index) = same {
                let (_, old_part) = old.remove(index);
                if part.choice.is_some() && part.choice != old_part.choice {
                    found.changed.push(at.clone());
                }
            }
            same.is_none()
        });
    }
    found.new = new.into_iter().map(|(at, _)| at).collect();
    found
}

/// Where a widget is, compared with where it was asked to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum WidgetPosition {
    Confirmed,
    /// On the right screen, in another place that iOS chose.
    Adjusted,
    /// On another screen.
    Elsewhere,
    Missing,
}

/// Whether a widget still points to what the person chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum WidgetContent {
    Kept,
    Changed,
    /// The iPhone told it before and does not tell it now.
    NotToldAnymore,
    /// The iPhone never told it, so only the person can look.
    NeverTold,
}

/// What became of one widget, or of one stack with all its members, after a write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetCheck {
    /// Its id in the read from before.
    pub before: ItemId,
    /// Its id now, when it is still there.
    pub now: Option<ItemId>,
    pub position: WidgetPosition,
    pub content: WidgetContent,
    /// How many widgets the stack had and has. One for a widget that is alone.
    pub members: (usize, usize),
    /// Whether the members that are still there come in another order.
    pub reordered: bool,
}

impl WidgetCheck {
    /// Whether nothing is left for the person to look at on the iPhone.
    pub fn is_confirmed(&self) -> bool {
        self.position == WidgetPosition::Confirmed
            && self.content == WidgetContent::Kept
            && self.members.0 == self.members.1
            && !self.reordered
    }
}

/// Looks at each widget of the layout that was sent, made of the items of `before`.
pub fn check(
    asked: &Layout,
    before: &Snapshot,
    after: &Snapshot,
    grid: &GridSpec,
) -> Vec<WidgetCheck> {
    let matches = match_items(after, before, asked);
    let now_of = |id: &ItemId| {
        let mut matches = matches.iter();
        matches.find(|(_, old)| *old == id).map(|(now, _)| now)
    };
    let items = asked.item_ids().filter_map(|id| before.item(id));
    items
        .filter(|item| item.kind().is_widget())
        .map(|item| {
            let old = parts(item);
            let now = now_of(item.id()).and_then(|id| after.item(id));
            let Some(now) = now else {
                return WidgetCheck {
                    before: item.id().clone(),
                    now: None,
                    position: WidgetPosition::Missing,
                    content: WidgetContent::NotToldAnymore,
                    members: (old.len(), 0),
                    reordered: false,
                };
            };
            let new = parts(now);
            let wanted = place_of(item.id(), asked, before, grid);
            let position = match (wanted, place_of(now.id(), after.layout(), after, grid)) {
                (wanted, got) if wanted == got => WidgetPosition::Confirmed,
                (Some((wanted, _)), Some((got, _))) if wanted == got => WidgetPosition::Adjusted,
                _ => WidgetPosition::Elsewhere,
            };
            WidgetCheck {
                before: item.id().clone(),
                now: Some(now.id().clone()),
                position,
                content: compare_content(&old, &new),
                members: (old.len(), new.len()),
                reordered: is_reordered(&old, &new),
            }
        })
        .collect()
}

/// The screen and the cell of an item. The cell is `None` where nobody can tell what is where.
fn place_of(
    id: &ItemId,
    layout: &Layout,
    read: &Snapshot,
    grid: &GridSpec,
) -> Option<(usize, Option<Cell>)> {
    let mut pages = layout.pages.iter().enumerate();
    pages.find_map(|(screen, page)| {
        let is_it = |entry: &Entry| matches!(entry, Entry::Item { id: other } if other == id);
        let index = page.iter().position(is_it)?;
        let cells = grid.arrange(page.iter().map(|entry| size_of(read, entry)));
        Some((screen, cells[index]))
    })
}

fn compare_content(old: &[Part<'_>], new: &[Part<'_>]) -> WidgetContent {
    let mut left: Vec<&Part<'_>> = new.iter().collect();
    let (mut lost, mut unknown, mut changed) = (false, false, false);
    let is_same = |old: &Part<'_>, new: &Part<'_>| {
        new.kind() == old.kind() && new.choice.is_some() && new.choice == old.choice
    };
    // First those that are surely there, or the others would take their places.
    let rest: Vec<&Part<'_>> = old
        .iter()
        .filter(|old| {
            let same = left.iter().position(|new| is_same(old, new));
            same.map(|index| left.remove(index)).is_none()
        })
        .collect();
    for old in rest {
        let same = left.iter().position(|new| new.kind() == old.kind());
        // One that left the stack is counted apart.
        let Some(new) = same.map(|index| left.remove(index)) else {
            continue;
        };
        match (old.choice, new.choice) {
            (Some(_), None) => lost = true,
            (None, _) => unknown = true,
            (Some(_), Some(_)) => changed = true,
        }
    }
    // A member that nobody put there means that the stack is not the one that was sent.
    if changed || !left.is_empty() {
        WidgetContent::Changed
    } else if lost {
        WidgetContent::NotToldAnymore
    } else if unknown {
        WidgetContent::NeverTold
    } else {
        WidgetContent::Kept
    }
}

/// Whether what is in both comes in another order. Without the choice of each one, two members of
/// the same kind cannot be told apart, and are taken to be where they were.
fn is_reordered(old: &[Part<'_>], new: &[Part<'_>]) -> bool {
    let is_told = [old, new].iter().all(|parts| {
        let mut parts = parts.iter();
        parts.all(|part| part.choice.is_some())
    });
    let name = |part: &Part<'_>| {
        let choice = part.choice.filter(|_| is_told).map(content_hash);
        (part.kind(), choice)
    };
    let [old, new]: [Vec<_>; 2] = [old, new].map(|parts| parts.iter().map(name).collect());
    let in_old = new.iter().filter(|name| old.contains(name));
    let in_new = old.iter().filter(|name| new.contains(name));
    // Two copies of the same thing look the same in any order.
    let kinds: BTreeSet<_> = in_new.clone().collect();
    kinds.len() > 1 && !in_new.eq(in_old)
}

/// Whether a widget holds the same as in an older read, whatever is on top of a stack. What the
/// iPhone no longer tells does not count as another choice.
pub(crate) fn holds_the_same(old: &Item, new: &Item) -> bool {
    let (old, new) = (parts(old), parts(new));
    old.len() == new.len() && compare_content(&old, &new) != WidgetContent::Changed
}

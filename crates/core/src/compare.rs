//! What changed between two layouts.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::{
    carry::with_ids,
    item::{Item, ItemId, ItemKind},
    layout::{Entry, Folder, FolderId, Layout},
    snapshot::Snapshot,
    widget::parts,
};

/// Where something is, without its position there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Spot {
    Dock,
    /// Counted from zero.
    Screen {
        screen: usize,
    },
    Folder {
        folder: FolderId,
        name: String,
    },
}

/// One difference between two layouts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Change {
    ItemMoved {
        item: ItemId,
        from: Spot,
        to: Spot,
    },
    FolderCreated {
        folder: FolderId,
        name: String,
        at: Spot,
    },
    FolderRemoved {
        folder: FolderId,
        name: String,
    },
    FolderRenamed {
        folder: FolderId,
        from: String,
        to: String,
    },
    FolderMoved {
        folder: FolderId,
        name: String,
        from: Spot,
        to: Spot,
    },
    /// What was already there changed places among itself.
    Reordered {
        at: Spot,
    },
}

/// Lists the differences between two layouts of the same items, in the order of the screens.
///
/// An empty list means that they are the same. Items that are in only one of the two are not
/// listed.
pub fn changes(before: &Layout, after: &Layout) -> Vec<Change> {
    let before = Placed::new(before);
    let after = Placed::new(after);
    let mut changes = Vec::new();
    for (key, to) in &after.order {
        let from = before.spots.get(key);
        match (key, from) {
            (Key::Item(item), Some(from)) if !same_spot(from, to) => {
                changes.push(Change::ItemMoved {
                    item: item.clone(),
                    from: from.clone(),
                    to: to.clone(),
                });
            }
            (Key::Item(_), _) => {}
            (Key::Folder(folder), None) => changes.push(Change::FolderCreated {
                folder: folder.clone(),
                name: after.name(folder),
                at: to.clone(),
            }),
            (Key::Folder(folder), Some(from)) => {
                let (old, new) = (before.name(folder), after.name(folder));
                if from != to {
                    changes.push(Change::FolderMoved {
                        folder: folder.clone(),
                        name: new.clone(),
                        from: from.clone(),
                        to: to.clone(),
                    });
                }
                if old != new {
                    changes.push(Change::FolderRenamed {
                        folder: folder.clone(),
                        from: old,
                        to: new,
                    });
                }
            }
        }
    }
    for (key, _) in &before.order {
        if let Key::Folder(folder) = key
            && !after.spots.contains_key(key)
        {
            changes.push(Change::FolderRemoved {
                folder: folder.clone(),
                name: before.name(folder),
            });
        }
    }
    changes.extend(
        after
            .lists
            .iter()
            .filter(|(at, list)| {
                let mut old = before.lists.iter();
                old.any(|(spot, old)| same_spot(spot, at) && was_reordered(old, list))
            })
            .map(|(at, _)| Change::Reordered { at: at.clone() }),
    );
    changes
}

/// Whether the iPhone did what it was asked to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Differences from what was asked for to what is there.
    pub differences: Vec<Change>,
    /// Items that were on the screens before and are not there now, by their old ids.
    ///
    /// A stack that lost one of its widgets counts too, although the rest of it is in its place.
    pub missing: Vec<ItemId>,
    /// Items that appeared, by their new ids.
    pub unexpected: Vec<ItemId>,
    /// Apps that got an icon after everything else, by their new ids.
    ///
    /// The iPhone does this on every write to the apps that were only in the App Library, so it
    /// is not a difference.
    pub came_back: Vec<ItemId>,
    /// Screens that have what was asked for, but with the widgets in other places.
    ///
    /// Only the iPhone knows for sure where a widget may go, and it may even change their order,
    /// so this is not a difference either.
    pub adjusted: Vec<usize>,
    /// Widgets that lost what the person had chosen in them, by their new ids.
    ///
    /// The screens are as asked, but the person has to choose again.
    pub reset: Vec<ItemId>,
}

impl Outcome {
    /// Whether the screens hold what was asked for, in the order that was asked for.
    pub fn is_as_asked(&self) -> bool {
        self.differences.is_empty() && self.missing.is_empty() && self.unexpected.is_empty()
    }
}

/// Compares the layout that was sent, made of the items of `before`, with a later read.
///
/// The iPhone may renew the ids of widgets, and it does not keep the ids of folders, so those
/// do not count as a difference.
pub fn outcome(asked: &Layout, before: &Snapshot, after: &Snapshot) -> Outcome {
    let matches = match_items(after, before, asked);
    let known: BTreeSet<&ItemId> = matches.values().collect();
    let came_back = new_apps_at_the_end(after, |id| !matches.contains_key(id));
    let is_unexpected = |id: &ItemId| !matches.contains_key(id) && !came_back.contains(id);
    let found = with_ids(after.layout(), |id| matches.get(id).cloned());
    let [asked, found] = [asked, &found].map(folders_by_name);
    let is_icon = |entry: &&Entry| match entry {
        Entry::Item { id } => !before.item(id).is_some_and(|item| item.kind().is_widget()),
        Entry::Folder(_) => true,
    };
    let moved_only_widgets = |change: &Change| {
        let Change::Reordered {
            at: Spot::Screen { screen },
        } = change
        else {
            return None;
        };
        let icons = |layout: &Layout| -> Vec<Entry> {
            let entries = layout.pages[*screen].iter();
            entries.filter(is_icon).cloned().collect()
        };
        (icons(&asked) == icons(&found)).then_some(*screen)
    };
    let mut differences = changes(&asked, &found);
    let adjusted = differences.iter().filter_map(moved_only_widgets).collect();
    differences.retain(|change| moved_only_widgets(change).is_none());
    let was_reset = |id: &&ItemId| {
        let had = matches.get(id).and_then(|old| before.item(old));
        // A stack does not tell what was chosen in the widgets that it has.
        let widget = after.item(id).filter(|now| now.kind() == ItemKind::Widget);
        had.is_some_and(Item::has_choice) && widget.is_some_and(|now| !now.has_choice())
    };
    let reset = after.layout().item_ids().filter(was_reset);
    Outcome {
        differences,
        missing: before
            .layout()
            .item_ids()
            .filter(|id| !known.contains(id) || came_apart(id, before, after))
            .cloned()
            .collect(),
        unexpected: after
            .layout()
            .item_ids()
            .filter(|id| is_unexpected(id))
            .cloned()
            .collect(),
        came_back,
        adjusted,
        reset: reset.cloned().collect(),
    }
}

/// Whether a stack has fewer widgets than it had. What is left has the place and the id of the
/// stack, even when it is only one widget.
pub(crate) fn came_apart(id: &ItemId, before: &Snapshot, after: &Snapshot) -> bool {
    let count = |read: &Snapshot| read.item(id).map_or(0, |item| parts(item).len());
    let left = count(after);
    left > 0 && left < count(before)
}

/// What the iPhone did with the screens that it has just been sent, or `None` when it still has the
/// ones of `before`.
///
/// Whatever changed in so little time is its work, so a widget that is where it was before was put
/// back there.
pub fn answer(asked: &Layout, before: &Snapshot, now: &Snapshot) -> Option<Outcome> {
    let found = outcome(asked, before, now);
    let is_exact = found.is_as_asked() && found.adjusted.is_empty();
    let is_untouched = outcome(before.layout(), before, now) == Outcome::default();
    (is_exact || !is_untouched).then_some(found)
}

/// The same for screens that were sent a while ago, since when the person may have changed some.
///
/// A widget that is where it was before then counts as a difference, unless something else shows
/// that the screens arrived: an icon in another place, or an app back from the App Library.
pub fn arrived(asked: &Layout, before: &Snapshot, now: &Snapshot) -> Option<Outcome> {
    let mut found = answer(asked, before, now)?;
    let kept = outcome(before.layout(), before, now);
    if kept.differences.is_empty() && kept.came_back.is_empty() {
        let is_as_before = |screen: &mut usize| !kept.adjusted.contains(screen);
        let left = found.adjusted.extract_if(.., is_as_before);
        let left = left.map(|screen| Change::Reordered {
            at: Spot::Screen { screen },
        });
        found.differences.extend(left);
    }
    Some(found)
}

/// What tells equal widgets apart when their ids are new, the surest first.
const CLUES: [fn(&Item, &Item) -> bool; 3] = [
    |now, old| now.has_choice() && now.choice() == old.choice(),
    |now, old| now.has_choice() && old.has_choice(),
    |_, _| true,
];

/// Pairs what is there `now` with what an older read had, where each old thing is `expected` to be
/// in that layout: the one of the older read or, after a write, the one that was asked for.
///
/// The id is only a clue when nothing else had the same one, since the numbers that tell equal ids
/// apart follow the order of the screens. The rest is paired by what it is and by what the person
/// chose in it, looking first in the expected place.
pub(crate) fn match_items(
    now: &Snapshot,
    old: &Snapshot,
    expected: &Layout,
) -> BTreeMap<ItemId, ItemId> {
    let repeated: BTreeSet<ItemId> = [now, old].into_iter().flat_map(repeated_ids).collect();
    let is_known = |item: &&Item| {
        let mut reads = [now, old].into_iter();
        reads.all(|read| read.item(item.id()).is_some()) && !repeated.contains(&item.own_id())
    };
    let known = now.items().filter(is_known).map(Item::id);
    let mut matches: BTreeMap<ItemId, ItemId> = known.map(|id| (id.clone(), id.clone())).collect();
    let [places, expected_places] =
        [now.layout(), expected].map(|layout| Placed::new(&folders_by_name(layout)).spots);
    let is_in_place = |now: &Item, old: &Item| {
        let place = places.get(&Key::Item(now.id().clone()));
        place == expected_places.get(&Key::Item(old.id().clone()))
    };
    let new = now.layout().item_ids().filter_map(|id| now.item(id));
    let mut new: Vec<&Item> = new.filter(|item| !is_known(item)).collect();
    let free = expected.item_ids().filter_map(|id| old.item(id));
    let mut free: Vec<&Item> = free.filter(|item| !is_known(item)).collect();
    for is_alike in CLUES {
        for anywhere in [false, true] {
            new.retain(|now| {
                let same = free.iter().position(|old| {
                    now.signature() == old.signature()
                        && is_alike(now, old)
                        && (anywhere || is_in_place(now, old))
                });
                if let Some(index) = same {
                    matches.insert(now.id().clone(), free.remove(index).id().clone());
                }
                same.is_none()
            });
        }
    }
    matches
}

/// The ids that more than one thing came with.
fn repeated_ids(read: &Snapshot) -> BTreeSet<ItemId> {
    let mut seen = BTreeSet::new();
    let ids = read.items().map(Item::own_id);
    ids.filter(|id| !seen.insert(id.clone())).collect()
}

/// The new icons of apps that were put after everything else, on the last screen or on others
/// that were created for them.
///
/// They may still be listed before a widget, when there was a gap to fill. Nothing else can come
/// after them, because it would have filled that gap first.
fn new_apps_at_the_end(screens: &Snapshot, is_new: impl Fn(&ItemId) -> bool) -> Vec<ItemId> {
    let item = |entry: &Entry| match entry {
        Entry::Item { id } => screens.item(id),
        Entry::Folder(_) => None,
    };
    let entries = screens.layout().pages.iter().flatten().rev().map(item);
    let was_a_widget = |item: &Item| item.kind().is_widget() && !is_new(item.id());
    let last = entries.filter(|item| !item.is_some_and(was_a_widget));
    let is_new_app = |item: &&Item| item.kind() == ItemKind::App && is_new(item.id());
    let apps = last.map_while(|item| item.filter(is_new_app));
    let mut ids: Vec<ItemId> = apps.map(|item| item.id().clone()).collect();
    ids.reverse();
    ids
}

/// The same layout with folder ids made of the names, the only thing that survives a write.
fn folders_by_name(layout: &Layout) -> Layout {
    let mut repeats: HashMap<String, usize> = HashMap::new();
    let mut layout = layout.normalized();
    for entry in layout.lists_mut().flatten() {
        if let Entry::Folder(folder) = entry {
            let count = repeats.entry(folder.name.clone()).or_default();
            *count += 1;
            folder.id = FolderId::new(format!("{}#{count}", folder.name));
        }
    }
    layout
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Item(ItemId),
    Folder(FolderId),
}

/// The same information as a layout, by thing instead of by place.
struct Placed {
    order: Vec<(Key, Spot)>,
    spots: BTreeMap<Key, Spot>,
    /// What is in each spot. `None` ends a folder page, so that another division into pages
    /// counts as another order.
    lists: Vec<(Spot, Vec<Option<Key>>)>,
    names: BTreeMap<FolderId, String>,
}

impl Placed {
    fn new(layout: &Layout) -> Self {
        let layout = layout.normalized();
        let mut placed = Self {
            order: Vec::new(),
            spots: BTreeMap::new(),
            lists: Vec::new(),
            names: BTreeMap::new(),
        };
        placed.add_entries(Spot::Dock, &layout.dock);
        for (screen, entries) in layout.pages.iter().enumerate() {
            placed.add_entries(Spot::Screen { screen }, entries);
        }
        placed.spots = placed.order.iter().cloned().collect();
        placed
    }

    fn add_entries(&mut self, spot: Spot, entries: &[Entry]) {
        let keys = entries
            .iter()
            .map(|entry| match entry {
                Entry::Item { id } => Some(Key::Item(id.clone())),
                Entry::Folder(folder) => Some(Key::Folder(folder.id.clone())),
            })
            .collect();
        self.lists.push((spot.clone(), keys));
        for entry in entries {
            match entry {
                Entry::Item { id } => self.order.push((Key::Item(id.clone()), spot.clone())),
                Entry::Folder(folder) => self.add_folder(&spot, folder),
            }
        }
    }

    fn add_folder(&mut self, spot: &Spot, folder: &Folder) {
        let inside = Spot::Folder {
            folder: folder.id.clone(),
            name: folder.name.clone(),
        };
        let mut keys = Vec::new();
        self.order
            .push((Key::Folder(folder.id.clone()), spot.clone()));
        for page in &folder.pages {
            for id in page {
                keys.push(Some(Key::Item(id.clone())));
                self.order.push((Key::Item(id.clone()), inside.clone()));
            }
            keys.push(None);
        }
        self.lists.push((inside, keys));
        self.names.insert(folder.id.clone(), folder.name.clone());
    }

    fn name(&self, folder: &FolderId) -> String {
        self.names.get(folder).cloned().unwrap_or_default()
    }
}

/// A renamed folder is still the same place.
fn same_spot(one: &Spot, other: &Spot) -> bool {
    match (one, other) {
        (Spot::Folder { folder: one, .. }, Spot::Folder { folder: other, .. }) => one == other,
        _ => one == other,
    }
}

/// Whether the things that are in both lists come in another order.
fn was_reordered(before: &[Option<Key>], after: &[Option<Key>]) -> bool {
    if before.iter().collect::<BTreeSet<_>>() == after.iter().collect() {
        return before != after;
    }
    let common = |list: &[Option<Key>], other: &[Option<Key>]| -> Vec<Key> {
        list.iter()
            .filter(|key| other.contains(key))
            .flatten()
            .cloned()
            .collect()
    };
    common(before, after) != common(after, before)
}

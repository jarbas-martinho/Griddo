//! Taking a layout from one read to another, such as from a backup to the iPhone of today.

use std::collections::BTreeMap;

use crate::{
    compare::{CLUES, match_written},
    error::CoreError,
    grid::GridSpec,
    item::{Item, ItemId},
    layout::{Entry, Folder, Layout},
    repair::repair,
    snapshot::Snapshot,
};

/// A layout of another read, made of the items that the iPhone has now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carried {
    pub layout: Layout,
    /// Items of the old read that the iPhone no longer has, by their old ids.
    pub gone: Vec<ItemId>,
    /// Items that the old read did not have. Widgets stay on their screen, and the rest went to the
    /// end.
    pub added: Vec<ItemId>,
}

/// Rebuilds a layout of the `from` read with the items of the `to` read.
///
/// Apps that were removed and widgets that no longer exist are left out: Griddo never creates
/// an item. The result always holds exactly the items of `to` and fits the grid.
pub fn carry_over(
    layout: &Layout,
    from: &Snapshot,
    to: &Snapshot,
    grid: &GridSpec,
    folder_name: &str,
) -> Result<Carried, CoreError> {
    carry_matches(layout, from, &match_items(from, to), to, grid, folder_name)
}

/// The same, for what was `asked` of the iPhone and is not all there in the read that came `after`.
///
/// Equal things are told apart by what was chosen in them and by where they were asked to be,
/// because what did arrive is no longer where the older read had it.
pub fn carry_written(
    asked: &Layout,
    before: &Snapshot,
    after: &Snapshot,
    grid: &GridSpec,
    folder_name: &str,
) -> Result<Carried, CoreError> {
    let matches = match_written(after, before, asked).into_iter();
    let matches = matches.map(|(now, old)| (old, now)).collect();
    carry_matches(asked, before, &matches, after, grid, folder_name)
}

fn carry_matches(
    layout: &Layout,
    from: &Snapshot,
    matches: &BTreeMap<ItemId, ItemId>,
    to: &Snapshot,
    grid: &GridSpec,
    folder_name: &str,
) -> Result<Carried, CoreError> {
    let gone = from
        .layout()
        .item_ids()
        .filter(|id| !matches.contains_key(id))
        .cloned()
        .collect();
    let known: Vec<&ItemId> = matches.values().collect();
    let added = to
        .layout()
        .item_ids()
        .filter(|id| !known.contains(id))
        .cloned()
        .collect();
    let layout = on_read(layout, matches, to);
    Ok(Carried {
        layout: repair(&layout, to, grid, folder_name)?,
        gone,
        added,
    })
}

/// Pairs the items of two reads.
///
/// The id is the first clue. The iPhone may give a widget a new one, so what is left is paired
/// by what it is and by what the person chose in it, in the order of the screens.
pub fn match_items(from: &Snapshot, to: &Snapshot) -> BTreeMap<ItemId, ItemId> {
    let mut matches: BTreeMap<ItemId, ItemId> = from
        .items()
        .map(|item| item.id())
        .filter(|id| to.item(id).is_some())
        .map(|id| (id.clone(), id.clone()))
        .collect();
    let is_free = |item: &&Item| !matches.contains_key(item.id());
    let mut new: Vec<&Item> = in_order(to).filter(is_free).collect();
    let mut old: Vec<&Item> = in_order(from).filter(is_free).collect();
    for is_alike in CLUES {
        old.retain(|old| {
            let same = new
                .iter()
                .position(|now| now.signature() == old.signature() && is_alike(now, old));
            if let Some(index) = same {
                matches.insert(old.id().clone(), new.remove(index).id().clone());
            }
            same.is_none()
        });
    }
    matches
}

/// The same layout with the ids that its items and folders have in another read.
pub(crate) fn on_read(
    layout: &Layout,
    matches: &BTreeMap<ItemId, ItemId>,
    read: &Snapshot,
) -> Layout {
    let mut layout = with_ids(layout, |id| matches.get(id).cloned());
    let mut free: Vec<&Folder> = read.layout().folders().collect();
    let mut strangers = Vec::new();
    for entry in layout.lists_mut().flatten() {
        if let Entry::Folder(folder) = entry {
            match free.iter().position(|other| other.id == folder.id) {
                Some(index) => drop(free.remove(index)),
                None => strangers.push(folder),
            }
        }
    }
    // The iPhone does not keep the ids of folders, so what they hold and their names help.
    let clues: [fn(&Folder, &Folder) -> bool; 2] =
        [have_most_in_common, |one, other| one.name == other.name];
    for is_same in clues {
        strangers.retain_mut(|folder| {
            let same = free.iter().position(|other| is_same(folder, other));
            if let Some(index) = same {
                folder.id = free.remove(index).id.clone();
            }
            same.is_none()
        });
    }
    layout
}

/// Whether most of what is in each folder is in the other. Only one folder can pass this.
fn have_most_in_common(one: &Folder, other: &Folder) -> bool {
    let [one, other] = [one, other].map(|folder| folder.pages.iter().flatten());
    let is_common = |id: &&ItemId| other.clone().any(|other| other == *id);
    one.clone().filter(is_common).count() * 2 > one.count().max(other.clone().count())
}

/// The same layout with other ids. Items without one are left out.
pub(crate) fn with_ids(layout: &Layout, new_id: impl Fn(&ItemId) -> Option<ItemId>) -> Layout {
    let list = |entries: &Vec<Entry>| -> Vec<Entry> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item { id } => new_id(id).map(Entry::item),
                Entry::Folder(folder) => {
                    let page = |page: &Vec<ItemId>| page.iter().filter_map(&new_id).collect();
                    Some(Entry::Folder(Folder {
                        pages: folder.pages.iter().map(page).collect(),
                        ..folder.clone()
                    }))
                }
            })
            .collect()
    };
    let layout = Layout {
        dock: list(&layout.dock),
        pages: layout.pages.iter().map(list).collect(),
    };
    layout.normalized()
}

fn in_order(snapshot: &Snapshot) -> impl Iterator<Item = &Item> {
    let ids = snapshot.layout().item_ids();
    ids.filter_map(|id| snapshot.item(id))
}

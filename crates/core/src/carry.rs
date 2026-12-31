//! Taking a layout from one read to another, such as from a backup to the iPhone of today.

use std::collections::BTreeMap;

use crate::{
    compare::{came_apart, match_items},
    error::CoreError,
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, Folder, Layout},
    repair::repair,
    snapshot::Snapshot,
};

/// A layout of another read, made of the items that the iPhone has now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carried {
    pub layout: Layout,
    /// Items of the old read that the iPhone no longer has, by their old ids.
    ///
    /// A stack that lost one of its widgets counts too, although the rest of it is in its place.
    pub gone: Vec<ItemId>,
    /// Items that the old read did not have. Widgets stay on their screen, and the rest went to the
    /// end.
    pub added: Vec<ItemId>,
}

/// Rebuilds a layout of the `from` read with the items of the `to` read.
///
/// Apps that were removed and widgets that no longer exist are left out: Griddo never creates
/// an item. The result always holds exactly the items of `to` and fits the grid.
///
/// Equal things are told apart by where the old ones are `expected` to be in the `to` read: where
/// they were or, when a write may have arrived in between, where they were asked to be.
pub fn carry_over(
    layout: &Layout,
    from: &Snapshot,
    expected: &Layout,
    to: &Snapshot,
    grid: &GridSpec,
    folder_name: &str,
) -> Result<Carried, CoreError> {
    let matches = new_ids(from, expected, to);
    let gone = from
        .layout()
        .item_ids()
        .filter(|id| !matches.contains_key(id) || came_apart(id, from, to))
        .cloned()
        .collect();
    let known: Vec<&ItemId> = matches.values().collect();
    let added = to
        .layout()
        .item_ids()
        .filter(|id| !known.contains(id))
        .cloned()
        .collect();
    let layout = on_read(layout, &matches, to);
    Ok(Carried {
        layout: repair(&layout, to, grid, folder_name)?,
        gone,
        added,
    })
}

/// The ids that the things of the `from` read have in the `to` read, for those that are there.
pub(crate) fn new_ids(
    from: &Snapshot,
    expected: &Layout,
    to: &Snapshot,
) -> BTreeMap<ItemId, ItemId> {
    let matches = match_items(to, from, expected).into_iter();
    matches.map(|(now, old)| (old, now)).collect()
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

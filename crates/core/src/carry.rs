//! Taking a layout from one read to another, such as from a backup to the iPhone of today.

use std::collections::{BTreeMap, HashMap};

use crate::{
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
    pub gone: Vec<ItemId>,
    /// Items that the old read did not have. They went to the end.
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
    let matches = match_items(from, to);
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
    let layout = with_ids(layout, |id| matches.get(id).cloned());
    Ok(Carried {
        layout: repair(&layout, to, grid, folder_name)?,
        gone,
        added,
    })
}

/// Pairs the items of two reads.
///
/// The id is the first clue. The iPhone may give a widget a new one, so what is left is paired
/// by what it is, in the order of the screens.
pub fn match_items(from: &Snapshot, to: &Snapshot) -> BTreeMap<ItemId, ItemId> {
    let mut matches: BTreeMap<ItemId, ItemId> = from
        .items()
        .map(|item| item.id())
        .filter(|id| to.item(id).is_some())
        .map(|id| (id.clone(), id.clone()))
        .collect();
    let mut free: HashMap<&str, Vec<&ItemId>> = HashMap::new();
    for item in in_order(to).filter(|item| !matches.contains_key(item.id())) {
        free.entry(item.signature()).or_default().push(item.id());
    }
    for item in in_order(from) {
        if !matches.contains_key(item.id())
            && let Some(ids) = free.get_mut(item.signature())
            && !ids.is_empty()
        {
            matches.insert(item.id().clone(), ids.remove(0).clone());
        }
    }
    matches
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

fn in_order(snapshot: &Snapshot) -> impl Iterator<Item = &crate::item::Item> {
    let ids = snapshot.layout().item_ids();
    ids.filter_map(|id| snapshot.item(id))
}

//! What would not fit on the iPhone.

use serde::{Deserialize, Serialize};

use crate::{
    grid::GridSpec,
    item::{GridSize, ItemId},
    layout::{Entry, Folder, FolderId, Layout},
    snapshot::Snapshot,
};

/// Something in a layout that the iPhone would refuse or change on its own.
///
/// Screens are counted from zero and do not include the dock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Problem {
    DockTooFull {
        count: usize,
        capacity: usize,
    },
    WidgetInDock {
        item: ItemId,
    },
    WidgetInFolder {
        folder: FolderId,
        item: ItemId,
    },
    ScreenTooFull {
        screen: usize,
        slots: usize,
        capacity: usize,
    },
    /// There are enough places, but not together in the shape that a widget needs.
    ScreenDoesNotFit {
        screen: usize,
        items: Vec<ItemId>,
    },
    /// The size of the widget is newer than this version, so the screen it is on can lose
    /// items but not receive any.
    UnknownSize {
        screen: usize,
        item: ItemId,
    },
    TooManyScreens {
        count: usize,
        capacity: usize,
    },
    FolderPageTooFull {
        folder: FolderId,
        page: usize,
        count: usize,
        capacity: usize,
    },
    TooManyFolderPages {
        folder: FolderId,
        count: usize,
        capacity: usize,
    },
    FolderWithoutName {
        folder: FolderId,
    },
}

/// Lists everything that would not fit. An empty list means that the layout can be written.
///
/// What the iPhone itself showed is always accepted: a screen that only lost items since the
/// read is not a problem, even when it holds something this version does not know.
pub fn problems(snapshot: &Snapshot, layout: &Layout, grid: &GridSpec) -> Vec<Problem> {
    let layout = layout.normalized();
    let mut problems = Vec::new();
    check_dock(snapshot, &layout.dock, grid, &mut problems);
    if layout.pages.len() > usize::from(grid.max_pages)
        && layout.pages.len() > snapshot.layout().pages.len()
    {
        problems.push(Problem::TooManyScreens {
            count: layout.pages.len(),
            capacity: grid.max_pages.into(),
        });
    }
    for (screen, entries) in layout.pages.iter().enumerate() {
        check_screen(snapshot, screen, entries, grid, &mut problems);
    }
    for folder in layout.folders() {
        check_folder(snapshot, folder, grid, &mut problems);
    }
    problems
}

fn check_dock(
    snapshot: &Snapshot,
    entries: &[Entry],
    grid: &GridSpec,
    problems: &mut Vec<Problem>,
) {
    if only_lost_entries(&snapshot.layout().dock, entries) {
        return;
    }
    let capacity = usize::from(grid.dock_capacity);
    if entries.len() > capacity {
        problems.push(Problem::DockTooFull {
            count: entries.len(),
            capacity,
        });
    }
    problems.extend(
        widgets_in(snapshot, entries.iter().filter_map(single_item))
            .map(|item| Problem::WidgetInDock { item }),
    );
}

fn check_screen(
    snapshot: &Snapshot,
    screen: usize,
    entries: &[Entry],
    grid: &GridSpec,
    problems: &mut Vec<Problem>,
) {
    if was_a_screen(snapshot, entries) {
        return;
    }
    let sizes: Vec<&GridSize> = entries
        .iter()
        .map(|entry| size_of(snapshot, entry))
        .collect();
    let mut slots = 0;
    let mut unknown = Vec::new();
    for (entry, size) in entries.iter().zip(&sizes) {
        match (grid.span(size), entry) {
            (Some(span), _) => slots += span.slots(),
            (None, Entry::Item { id }) => unknown.push(Problem::UnknownSize {
                screen,
                item: id.clone(),
            }),
            (None, Entry::Folder(_)) => {}
        }
    }
    let capacity = grid.page_slots();
    if !unknown.is_empty() {
        problems.extend(unknown);
    } else if slots > capacity {
        problems.push(Problem::ScreenTooFull {
            screen,
            slots,
            capacity,
        });
    } else {
        let cells = grid.arrange(sizes.iter().copied());
        let items: Vec<ItemId> = entries
            .iter()
            .zip(cells)
            .filter(|(_, cell)| cell.is_none())
            .filter_map(|(entry, _)| single_item(entry).cloned())
            .collect();
        if !items.is_empty() {
            problems.push(Problem::ScreenDoesNotFit { screen, items });
        }
    }
}

fn check_folder(
    snapshot: &Snapshot,
    folder: &Folder,
    grid: &GridSpec,
    problems: &mut Vec<Problem>,
) {
    let original = original_folder(snapshot, folder);
    if lacks_name(snapshot, folder) {
        problems.push(Problem::FolderWithoutName {
            folder: folder.id.clone(),
        });
    }
    let original_pages = original.map_or(&[][..], |original| &original.pages);
    let capacity = usize::from(grid.folder_max_pages);
    if folder.pages.len() > capacity && folder.pages.len() > original_pages.len() {
        problems.push(Problem::TooManyFolderPages {
            folder: folder.id.clone(),
            count: folder.pages.len(),
            capacity,
        });
    }
    let capacity = grid.folder_page_slots();
    for (page, items) in folder.pages.iter().enumerate() {
        if original_pages.iter().any(|before| only_lost(before, items)) {
            continue;
        }
        if items.len() > capacity {
            problems.push(Problem::FolderPageTooFull {
                folder: folder.id.clone(),
                page,
                count: items.len(),
                capacity,
            });
        }
        problems.extend(
            widgets_in(snapshot, items.iter()).map(|item| Problem::WidgetInFolder {
                folder: folder.id.clone(),
                item,
            }),
        );
    }
}

fn original_folder<'a>(snapshot: &'a Snapshot, folder: &Folder) -> Option<&'a Folder> {
    let mut folders = snapshot.layout().folders();
    folders.find(|original| original.id == folder.id)
}

/// Whether the folder needs a name. One that came nameless from the iPhone can stay that way.
pub(crate) fn lacks_name(snapshot: &Snapshot, folder: &Folder) -> bool {
    let is_original = |original: &Folder| original.name == folder.name;
    folder.name.trim().is_empty() && !original_folder(snapshot, folder).is_some_and(is_original)
}

/// Whether the entries were together on a screen of the iPhone, in this order.
pub(crate) fn was_a_screen(snapshot: &Snapshot, entries: &[Entry]) -> bool {
    let mut pages = snapshot.layout().pages.iter();
    pages.any(|page| only_lost_entries(page, entries))
}

fn single_item(entry: &Entry) -> Option<&ItemId> {
    match entry {
        Entry::Item { id } => Some(id),
        Entry::Folder(_) => None,
    }
}

/// Folders take one place, like any app.
pub(crate) fn size_of<'a>(snapshot: &'a Snapshot, entry: &Entry) -> &'a GridSize {
    single_item(entry)
        .and_then(|id| snapshot.item(id))
        .map_or(&GridSize::Icon, |item| item.size())
}

fn widgets_in<'a>(
    snapshot: &Snapshot,
    items: impl Iterator<Item = &'a ItemId>,
) -> impl Iterator<Item = ItemId> {
    items
        .filter(|id| {
            snapshot
                .item(id)
                .is_some_and(|item| item.kind().is_widget())
        })
        .cloned()
}

/// Whether `after` is `before` with some entries taken out and the rest in the same order.
///
/// A folder counts as the same entry whatever is inside it, since it takes one place.
pub(crate) fn only_lost_entries(before: &[Entry], after: &[Entry]) -> bool {
    let key = |entry: &Entry| match entry {
        Entry::Item { id } => (id.as_str().to_owned(), false),
        Entry::Folder(folder) => (folder.id.as_str().to_owned(), true),
    };
    let before: Vec<_> = before.iter().map(key).collect();
    let after: Vec<_> = after.iter().map(key).collect();
    only_lost(&before, &after)
}

fn only_lost<T: PartialEq>(before: &[T], after: &[T]) -> bool {
    let mut before = before.iter();
    after
        .iter()
        .all(|entry| before.any(|candidate| candidate == entry))
}

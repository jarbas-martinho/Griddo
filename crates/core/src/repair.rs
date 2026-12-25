//! Making any layout fit the iPhone, whoever wrote it.
//!
//! Suggestions come from an AI that may forget or repeat an app, and backups come from another
//! day. Both go through here before a person sees them.

use std::collections::BTreeSet;

use crate::{
    check::{lacks_name, only_lost_entries, problems, size_of, was_a_screen},
    edit::{Picked, is_picked, new_folder_id},
    error::CoreError,
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, Folder, FolderId, Layout},
    snapshot::Snapshot,
};

/// Returns the closest layout that holds exactly the items of the snapshot and has no
/// [`problems`]. A layout that already is like that comes back the same.
///
/// Items that do not exist are ignored and repeated ones stay in their first place. What was
/// forgotten goes to the end, except for a widget, which stays on its screen. Where there is not
/// room for all, the widgets stay and the last icons go to the next screen with room.
/// Folders without a name get `folder_name`.
pub fn repair(
    layout: &Layout,
    snapshot: &Snapshot,
    grid: &GridSpec,
    folder_name: &str,
) -> Result<Layout, CoreError> {
    make_room(layout, &[], snapshot, grid, folder_name)
}

/// The same for a layout in which the person has just moved something, which stays where it was
/// put. It is the others that make room.
pub(crate) fn make_room(
    layout: &Layout,
    moved: &[Picked],
    snapshot: &Snapshot,
    grid: &GridSpec,
    folder_name: &str,
) -> Result<Layout, CoreError> {
    let mut seen = BTreeSet::new();
    let mut layout = known_once(layout, snapshot, &mut seen);
    put_widgets_back(&mut layout, snapshot, &mut seen);
    let mut work = Repair {
        layout,
        moved,
        snapshot,
        grid,
        waiting: Vec::new(),
    };
    work.fix_folders(folder_name);
    work.fix_dock();
    work.fix_screens();
    let end = work.layout.pages.len().saturating_sub(1);
    let forgotten = snapshot.layout().item_ids().filter(|id| !seen.contains(id));
    let forgotten = forgotten.map(|id| (end, Entry::item(id.clone())));
    work.waiting.extend(forgotten);
    work.settle_waiting();
    work.fold_extra_screens();

    let layout = work.layout.normalized();
    snapshot.check_items(&layout)?;
    if problems(snapshot, &layout, grid).is_empty() {
        Ok(layout)
    } else {
        Err(CoreError::NoRoom)
    }
}

fn known_once(layout: &Layout, snapshot: &Snapshot, seen: &mut BTreeSet<ItemId>) -> Layout {
    let mut keep = |id: &ItemId| snapshot.item(id).is_some() && seen.insert(id.clone());
    let mut known = layout.clone();
    for entries in known.lists_mut() {
        entries.retain_mut(|entry| match entry {
            Entry::Item { id } => keep(id),
            Entry::Folder(folder) => {
                for page in &mut folder.pages {
                    page.retain(&mut keep);
                }
                true
            }
        });
    }
    known.normalized()
}

/// Puts the forgotten widgets where they were. Only a person puts a widget on a screen, while an
/// app may have got there on its own.
fn put_widgets_back(layout: &mut Layout, snapshot: &Snapshot, seen: &mut BTreeSet<ItemId>) {
    let screens = snapshot.layout().pages.iter().zip(&mut layout.pages);
    for (before, now) in screens {
        for (index, entry) in before.iter().enumerate() {
            let Entry::Item { id } = entry else { continue };
            if is_widget(snapshot, id) && seen.insert(id.clone()) {
                now.insert(index.min(now.len()), entry.clone());
            }
        }
    }
}

fn is_widget(snapshot: &Snapshot, id: &ItemId) -> bool {
    let item = snapshot.item(id);
    item.is_some_and(|item| item.kind().is_widget())
}

struct Repair<'a> {
    layout: Layout,
    moved: &'a [Picked],
    snapshot: &'a Snapshot,
    grid: &'a GridSpec,
    /// Entries without a place yet, with the first screen where they may go.
    waiting: Vec<(usize, Entry)>,
}

impl Repair<'_> {
    fn fix_folders(&mut self, folder_name: &str) {
        let mut ids = BTreeSet::new();
        let mut layout = std::mem::take(&mut self.layout);
        let free_id = new_folder_id(&layout);
        for (list, entries) in layout.lists_mut().enumerate() {
            let screen = list.saturating_sub(1);
            for entry in entries {
                let Entry::Folder(folder) = entry else {
                    continue;
                };
                if !ids.insert(folder.id.clone()) {
                    folder.id = FolderId::new(format!("{free_id}.{}", ids.len()));
                    ids.insert(folder.id.clone());
                }
                if lacks_name(self.snapshot, folder) {
                    folder.name = folder_name.to_owned();
                }
                if !self.folder_fits(folder) {
                    self.rebuild_pages(folder, screen);
                }
            }
        }
        self.layout = layout.normalized();
    }

    fn folder_fits(&self, folder: &Folder) -> bool {
        let alone = Layout {
            dock: Vec::new(),
            pages: vec![vec![Entry::Folder(folder.clone())]],
        };
        problems(self.snapshot, &alone, self.grid).is_empty()
    }

    fn rebuild_pages(&mut self, folder: &mut Folder, screen: usize) {
        let items = std::mem::take(&mut folder.pages).concat();
        let (widgets, apps): (Vec<_>, Vec<_>) = items
            .into_iter()
            .partition(|id| is_widget(self.snapshot, id));
        folder.pages = self.grid.folder_pages(&apps);
        let most = usize::from(self.grid.folder_max_pages).min(folder.pages.len());
        let too_many = folder.pages.split_off(most).concat();
        let outside = widgets.into_iter().chain(too_many);
        self.waiting
            .extend(outside.map(|id| (screen, Entry::item(id))));
    }

    fn fix_dock(&mut self) {
        if only_lost_entries(&self.snapshot.layout().dock, &self.layout.dock) {
            return;
        }
        let capacity = usize::from(self.grid.dock_capacity);
        let entries = std::mem::take(&mut self.layout.dock);
        let (dock, others) = self.part(entries, |dock| {
            dock.len() <= capacity && !dock.iter().any(|entry| self.is_a_widget(entry))
        });
        self.layout.dock = dock;
        self.waiting
            .extend(others.into_iter().map(|entry| (0, entry)));
    }

    fn fix_screens(&mut self) {
        for screen in 0..self.layout.pages.len() {
            let entries = std::mem::take(&mut self.layout.pages[screen]);
            let kept = if was_a_screen(self.snapshot, &entries) {
                entries
            } else {
                self.keep_what_fits(screen, entries)
            };
            self.layout.pages[screen] = kept;
        }
    }

    fn keep_what_fits(&mut self, screen: usize, entries: Vec<Entry>) -> Vec<Entry> {
        let unknown = entries.iter().find(|entry| self.is_unknown_size(entry));
        let original = unknown.and_then(|unknown| {
            let mut pages = self.snapshot.layout().pages.iter();
            pages.find(|page| page.contains(unknown))
        });
        let (kept, others) = self.part(entries, |kept| match original {
            Some(original) => only_lost_entries(original, kept),
            None => self.fits(kept),
        });
        self.waiting
            .extend(others.into_iter().map(|entry| (screen, entry)));
        kept
    }

    /// Parts what is in one place into what stays there and what has to leave, both in order.
    ///
    /// A widget of unknown size has nowhere else to go, so it is the first to stay. Then come what
    /// was moved, the other widgets, and the icons from the first one on.
    fn part(
        &self,
        entries: Vec<Entry>,
        fits: impl Fn(&[Entry]) -> bool,
    ) -> (Vec<Entry>, Vec<Entry>) {
        let mut by_right: Vec<usize> = (0..entries.len()).collect();
        by_right.sort_by_key(|&index| {
            let entry = &entries[index];
            let rights = [
                self.is_unknown_size(entry),
                self.was_moved(entry),
                self.is_a_widget(entry),
            ];
            rights.map(|has_it| !has_it)
        });
        let mut stay = BTreeSet::new();
        for index in by_right {
            stay.insert(index);
            let together: Vec<Entry> = stay.iter().map(|&index| entries[index].clone()).collect();
            if !fits(&together) {
                stay.remove(&index);
            }
        }
        let mut indexes = 0..entries.len();
        let stays = |_: &Entry| indexes.next().is_some_and(|index| stay.contains(&index));
        entries.into_iter().partition(stays)
    }

    fn was_moved(&self, entry: &Entry) -> bool {
        self.moved.iter().any(|moved| is_picked(entry, moved))
    }

    fn settle_waiting(&mut self) {
        for (from, entry) in std::mem::take(&mut self.waiting) {
            if let Err(entry) = self.settle(from, entry) {
                self.layout.pages.push(vec![entry]);
            }
        }
    }

    /// Puts the entry at the end of the first screen with room, or gives it back.
    fn settle(&mut self, from: usize, entry: Entry) -> Result<(), Entry> {
        for screen in from..self.layout.pages.len() {
            self.layout.pages[screen].push(entry.clone());
            if self.fits(&self.layout.pages[screen]) {
                return Ok(());
            }
            self.layout.pages[screen].pop();
        }
        Err(entry)
    }

    /// Moves the last screens into the free places of the others when there are too many.
    fn fold_extra_screens(&mut self) {
        let limit = usize::from(self.grid.max_pages).max(self.snapshot.layout().pages.len());
        while self.layout.pages.len() > limit {
            let last = self.layout.pages.pop().unwrap_or_default();
            let without_room: Vec<Entry> = last
                .into_iter()
                .filter_map(|entry| self.settle(0, entry).err())
                .collect();
            if !without_room.is_empty() {
                self.layout.pages.push(without_room);
                return;
            }
        }
    }

    fn fits(&self, entries: &[Entry]) -> bool {
        let sizes = entries.iter().map(|entry| size_of(self.snapshot, entry));
        self.grid.fits(sizes)
    }

    fn is_unknown_size(&self, entry: &Entry) -> bool {
        self.grid.span(size_of(self.snapshot, entry)).is_none()
    }

    fn is_a_widget(&self, entry: &Entry) -> bool {
        matches!(entry, Entry::Item { id } if is_widget(self.snapshot, id))
    }
}

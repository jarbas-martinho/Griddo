//! Changes that a person makes to a layout, one at a time.

use std::{collections::BTreeSet, iter};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    grid::GridSpec,
    item::{GridSize, ItemId},
    layout::{Entry, Folder, FolderId, Layout},
    snapshot::Snapshot,
};

/// Something that can be picked up: an item, wherever it is, or a whole folder.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Picked {
    Item { id: ItemId },
    Folder { id: FolderId },
}

/// Where the picked things go.
///
/// Screens are numbered as they are before the change. Positions are counted without the
/// picked things, and a position past the end means the end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Place {
    Dock {
        index: usize,
    },
    Screen {
        screen: usize,
        index: usize,
    },
    /// A screen that does not exist yet, right before the one with this number.
    NewScreen {
        before: usize,
    },
    /// Inside a folder. A picked folder is emptied into it.
    Folder {
        folder: FolderId,
        page: usize,
        index: usize,
    },
}

/// One change. Empty screens, folders and folder pages disappear after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Edit {
    Move {
        picked: Vec<Picked>,
        to: Place,
    },
    /// The new folder takes the place of the first item.
    CreateFolder {
        name: String,
        items: Vec<ItemId>,
    },
    RenameFolder {
        folder: FolderId,
        name: String,
    },
    /// Leaves what was inside in the place of the folder.
    DissolveFolder {
        folder: FolderId,
    },
    MoveScreen {
        from: usize,
        to: usize,
    },
    /// Pushes what does not fit on a screen to the next ones.
    SpillScreen {
        screen: usize,
    },
}

/// Why a change was refused. The layout stays as it was.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum EditError {
    #[error("nothing was picked")]
    NothingPicked,
    #[error("there is no item {0}")]
    UnknownItem(ItemId),
    #[error("there is no folder {0}")]
    UnknownFolder(FolderId),
    #[error("there is no screen {0}")]
    UnknownScreen(usize),
    #[error("{0} is a widget, which only goes on screens")]
    WidgetOutsideScreen(ItemId),
    #[error("the size of {0} is not known")]
    UnknownSize(ItemId),
}

impl EditError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NothingPicked => "edit.nothingPicked",
            Self::UnknownItem(_) => "edit.unknownItem",
            Self::UnknownFolder(_) => "edit.unknownFolder",
            Self::UnknownScreen(_) => "edit.unknownScreen",
            Self::WidgetOutsideScreen(_) => "edit.widgetOutsideScreen",
            Self::UnknownSize(_) => "edit.unknownSize",
        }
    }
}

/// Applies one change and returns the new layout.
///
/// No change loses or repeats an item. A change may leave a screen or the dock too full, which
/// [`crate::check::problems`] reports, so that a person can put things in before taking others out.
pub fn apply(
    edit: &Edit,
    layout: &Layout,
    snapshot: &Snapshot,
    grid: &GridSpec,
) -> Result<Layout, EditError> {
    let mut editor = Editor {
        layout: layout.normalized(),
        snapshot,
        grid,
    };
    match edit {
        Edit::Move { picked, to } => editor.move_to(picked, to)?,
        Edit::CreateFolder { name, items } => editor.create_folder(name, items)?,
        Edit::RenameFolder { folder, name } => editor.folder(folder)?.name.clone_from(name),
        Edit::DissolveFolder { folder } => editor.dissolve(folder)?,
        Edit::MoveScreen { from, to } => editor.move_screen(*from, *to)?,
        Edit::SpillScreen { screen } => editor.spill(*screen)?,
    }
    Ok(editor.layout.normalized())
}

/// Splits items into folder pages.
pub(crate) fn folder_pages(items: &[ItemId], grid: &GridSpec) -> Vec<Vec<ItemId>> {
    items
        .chunks(grid.folder_page_slots().max(1))
        .map(<[ItemId]>::to_vec)
        .collect()
}

/// An id for a folder created in Griddo that no other folder of the layout has.
pub(crate) fn new_folder_id(layout: &Layout) -> FolderId {
    let taken: BTreeSet<&FolderId> = layout.folders().map(|folder| &folder.id).collect();
    (1..)
        .map(|number: usize| FolderId::new(format!("new:{number}")))
        .find(|id| !taken.contains(id))
        .unwrap_or_else(|| FolderId::new("new"))
}

/// Which list of the layout, and where in it.
#[derive(Clone, Copy)]
struct Position {
    /// The dock, or the number of a screen.
    screen: Option<usize>,
    index: usize,
}

struct Editor<'a> {
    layout: Layout,
    snapshot: &'a Snapshot,
    grid: &'a GridSpec,
}

impl Editor<'_> {
    fn move_to(&mut self, picked: &[Picked], to: &Place) -> Result<(), EditError> {
        let target = match to {
            Place::Folder { folder, .. } => Some(folder),
            _ => None,
        };
        let picked = self.distinct(picked, target);
        if picked.is_empty() {
            return Err(EditError::NothingPicked);
        }
        let entries = picked
            .into_iter()
            .map(|picked| match picked {
                Picked::Item { id } => self.take_item(id).map(|()| Entry::item(id.clone())),
                Picked::Folder { id } => self.take_folder(id).map(|(_, folder)| folder),
            })
            .collect::<Result<Vec<_>, _>>()?;
        match to {
            Place::Dock { index } => {
                self.refuse_widgets(entries.iter().flat_map(Entry::item_ids))?;
                insert(&mut self.layout.dock, *index, entries);
            }
            Place::Screen { screen, index } => insert(self.screen(*screen)?, *index, entries),
            Place::NewScreen { before } => {
                insert(&mut self.layout.pages, *before, [entries]);
            }
            Place::Folder {
                folder,
                page,
                index,
            } => {
                let items = entries.iter().flat_map(Entry::item_ids);
                self.refuse_widgets(items.clone())?;
                self.insert_in_folder(folder, *page, *index, items.cloned().collect())?;
            }
        }
        Ok(())
    }

    fn create_folder(&mut self, name: &str, items: &[ItemId]) -> Result<(), EditError> {
        let mut seen = BTreeSet::new();
        let items: Vec<ItemId> = items
            .iter()
            .filter(|id| seen.insert(*id))
            .cloned()
            .collect();
        let first = items.first().ok_or(EditError::NothingPicked)?;
        self.refuse_widgets(items.iter())?;
        let position = self
            .position_of(|entry| entry.item_ids().any(|id| id == first))
            .ok_or_else(|| EditError::UnknownItem(first.clone()))?;
        let (before, rest) = self.entries(position.screen).split_at(position.index);
        let gone_before = before
            .iter()
            .filter(|entry| matches!(entry, Entry::Item { id } if items.contains(id)))
            .count();
        // There are no folders inside folders, so the new one goes right after.
        let inside_a_folder = matches!(rest.first(), Some(Entry::Folder(_)));
        for id in &items {
            self.take_item(id)?;
        }
        let folder = Entry::Folder(Folder {
            id: new_folder_id(&self.layout),
            name: name.to_owned(),
            pages: folder_pages(&items, self.grid),
        });
        let index = position.index - gone_before + usize::from(inside_a_folder);
        insert(self.entries_mut(position.screen), index, [folder]);
        Ok(())
    }

    fn dissolve(&mut self, id: &FolderId) -> Result<(), EditError> {
        let (position, folder) = self.take_folder(id)?;
        let items: Vec<Entry> = folder.item_ids().cloned().map(Entry::item).collect();
        insert(self.entries_mut(position.screen), position.index, items);
        Ok(())
    }

    fn move_screen(&mut self, from: usize, to: usize) -> Result<(), EditError> {
        self.screen(from)?;
        let screen = self.layout.pages.remove(from);
        insert(&mut self.layout.pages, to, [screen]);
        Ok(())
    }

    fn spill(&mut self, first: usize) -> Result<(), EditError> {
        self.screen(first)?;
        let mut screen = first;
        while let Some(entries) = self.layout.pages.get(screen) {
            let mut keep = entries.len();
            while keep > 1 && !self.fits(&entries[..keep])? {
                keep -= 1;
            }
            let rest = self.layout.pages[screen].split_off(keep);
            if rest.is_empty() {
                break;
            }
            screen += 1;
            if screen == self.layout.pages.len() {
                self.layout.pages.push(rest);
            } else {
                insert(&mut self.layout.pages[screen], 0, rest);
            }
        }
        Ok(())
    }

    fn fits(&self, entries: &[Entry]) -> Result<bool, EditError> {
        let mut sizes = Vec::with_capacity(entries.len());
        for entry in entries {
            let size = match entry {
                Entry::Item { id } => {
                    let item = self.snapshot.item(id);
                    let size = item.map_or(&GridSize::Icon, |item| item.size());
                    if self.grid.span(size).is_none() {
                        return Err(EditError::UnknownSize(id.clone()));
                    }
                    size
                }
                Entry::Folder(_) => &GridSize::Icon,
            };
            sizes.push(size);
        }
        Ok(self.grid.fits(sizes))
    }

    /// Drops repeats, items that go along with their own folder, and the target itself.
    fn distinct<'p>(&self, picked: &'p [Picked], target: Option<&FolderId>) -> Vec<&'p Picked> {
        let along: BTreeSet<&ItemId> = self
            .layout
            .folders()
            .filter(|folder| Some(&folder.id) != target)
            .filter(|folder| {
                picked
                    .iter()
                    .any(|picked| matches!(picked, Picked::Folder { id } if *id == folder.id))
            })
            .flat_map(|folder| folder.pages.iter().flatten())
            .collect();
        let mut seen = BTreeSet::new();
        picked
            .iter()
            .filter(|picked| match picked {
                Picked::Item { id } => !along.contains(id),
                Picked::Folder { id } => Some(id) != target,
            })
            .filter(|picked| seen.insert(*picked))
            .collect()
    }

    fn insert_in_folder(
        &mut self,
        folder: &FolderId,
        page: usize,
        index: usize,
        items: Vec<ItemId>,
    ) -> Result<(), EditError> {
        let capacity = self.grid.folder_page_slots().max(1);
        let pages = &mut self.folder(folder)?.pages;
        let mut page = page.min(pages.len());
        if page == pages.len() {
            pages.push(Vec::new());
        }
        insert(&mut pages[page], index, items);
        while pages[page].len() > capacity {
            let rest = pages[page].split_off(capacity);
            page += 1;
            if page == pages.len() {
                pages.push(rest);
            } else {
                insert(&mut pages[page], 0, rest);
            }
        }
        Ok(())
    }

    /// Takes an item out and leaves an empty folder or screen behind, so that the positions
    /// asked for still mean the same.
    fn take_item(&mut self, item: &ItemId) -> Result<(), EditError> {
        for entries in self.layout.lists_mut() {
            for index in 0..entries.len() {
                match &mut entries[index] {
                    Entry::Item { id } if id == item => {
                        entries.remove(index);
                        return Ok(());
                    }
                    Entry::Item { .. } => {}
                    Entry::Folder(folder) => {
                        for page in &mut folder.pages {
                            if let Some(index) = page.iter().position(|id| id == item) {
                                page.remove(index);
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
        Err(EditError::UnknownItem(item.clone()))
    }

    fn take_folder(&mut self, id: &FolderId) -> Result<(Position, Entry), EditError> {
        let position = self
            .position_of(|entry| matches!(entry, Entry::Folder(folder) if folder.id == *id))
            .ok_or_else(|| EditError::UnknownFolder(id.clone()))?;
        let folder = self.entries_mut(position.screen).remove(position.index);
        Ok((position, folder))
    }

    fn folder(&mut self, id: &FolderId) -> Result<&mut Folder, EditError> {
        self.layout
            .lists_mut()
            .flatten()
            .find_map(|entry| match entry {
                Entry::Folder(folder) if folder.id == *id => Some(folder),
                _ => None,
            })
            .ok_or_else(|| EditError::UnknownFolder(id.clone()))
    }

    fn position_of(&self, matches: impl Fn(&Entry) -> bool) -> Option<Position> {
        let screens = (0..self.layout.pages.len()).map(Some);
        iter::once(None).chain(screens).find_map(|screen| {
            let index = self.entries(screen).iter().position(&matches)?;
            Some(Position { screen, index })
        })
    }

    fn entries(&self, screen: Option<usize>) -> &[Entry] {
        match screen {
            None => &self.layout.dock,
            Some(screen) => &self.layout.pages[screen],
        }
    }

    fn entries_mut(&mut self, screen: Option<usize>) -> &mut Vec<Entry> {
        match screen {
            None => &mut self.layout.dock,
            Some(screen) => &mut self.layout.pages[screen],
        }
    }

    fn screen(&mut self, screen: usize) -> Result<&mut Vec<Entry>, EditError> {
        self.layout
            .pages
            .get_mut(screen)
            .ok_or(EditError::UnknownScreen(screen))
    }

    fn refuse_widgets<'i>(
        &self,
        mut items: impl Iterator<Item = &'i ItemId>,
    ) -> Result<(), EditError> {
        let widget = items.find(|id| {
            let item = self.snapshot.item(id);
            item.is_some_and(|item| item.kind().is_widget())
        });
        match widget {
            Some(id) => Err(EditError::WidgetOutsideScreen(id.clone())),
            None => Ok(()),
        }
    }
}

fn insert<T>(list: &mut Vec<T>, index: usize, values: impl IntoIterator<Item = T>) {
    let index = index.min(list.len());
    list.splice(index..index, values);
}

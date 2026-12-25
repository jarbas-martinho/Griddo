//! Changes that a person makes to a layout, one at a time.

use std::{collections::BTreeSet, iter, slice};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    check::{Problem, problems, size_of},
    error::CoreError,
    grid::{Cell, GridSpec},
    item::ItemId,
    layout::{Entry, Folder, FolderId, Layout},
    order::as_listed,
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
    /// Takes one thing a few places on, or back with a negative number. It goes to the first place
    /// that changes the order, because a widget only moves by whole rows and an icon fills the gap
    /// before it. Past the edge it goes to the next screen, or to the next page of its folder.
    /// Past the last one, nothing changes.
    Nudge {
        picked: Picked,
        by: i32,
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
}

impl Edit {
    /// What the person took somewhere else.
    pub(crate) fn moved(&self) -> &[Picked] {
        match self {
            Self::Move { picked, .. } => picked,
            Self::Nudge { picked, .. } => slice::from_ref(picked),
            Self::CreateFolder { .. }
            | Self::RenameFolder { .. }
            | Self::DissolveFolder { .. }
            | Self::MoveScreen { .. } => &[],
        }
    }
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
    #[error("the iPhone would not take it: {0:?}")]
    DoesNotFit(Problem),
    #[error("no room could be made for it: {0}")]
    NoRoom(#[from] CoreError),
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
            Self::DoesNotFit(problem) => match problem {
                Problem::DockTooFull { .. } => "edit.dockTooFull",
                Problem::WidgetInDock { .. } | Problem::WidgetInFolder { .. } => {
                    "edit.widgetOutsideScreen"
                }
                Problem::ScreenTooFull { .. } => "edit.screenTooFull",
                Problem::ScreenDoesNotFit { .. } => "edit.screenDoesNotFit",
                Problem::UnknownSize { .. } => "edit.unknownSize",
                Problem::TooManyScreens { .. } => "edit.tooManyScreens",
                Problem::FolderPageTooFull { .. } | Problem::TooManyFolderPages { .. } => {
                    "edit.folderTooFull"
                }
                Problem::FolderWithoutName { .. } => "edit.folderWithoutName",
            },
            Self::NoRoom(error) => error.code(),
        }
    }
}

/// Applies one change and returns the new layout.
///
/// No change loses or repeats an item, but it may leave a screen or the dock too full.
/// [`Draft`](crate::draft::Draft) looks at that.
pub fn apply(
    edit: &Edit,
    layout: &Layout,
    snapshot: &Snapshot,
    grid: &GridSpec,
) -> Result<Layout, EditError> {
    Ok(preview(edit, layout, snapshot, grid)?.normalized())
}

/// The same as [`apply`], with the screens and the folders that the change leaves empty still
/// there. The places of a [`Place`] go on meaning the same on what comes out.
pub(crate) fn preview(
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
        Edit::Nudge { picked, by } => editor.nudge(picked, *by)?,
        Edit::CreateFolder { name, items } => editor.create_folder(name, items)?,
        Edit::RenameFolder { folder, name } => editor.folder(folder)?.name.clone_from(name),
        Edit::DissolveFolder { folder } => editor.dissolve(folder)?,
        Edit::MoveScreen { from, to } => editor.move_screen(*from, *to)?,
    }
    Ok(editor.layout)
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

    fn nudge(&mut self, picked: &Picked, by: i32) -> Result<(), EditError> {
        let before = as_listed(&self.layout, self.snapshot, self.grid);
        let start = self.slot_of(&before, picked);
        // Where the places are known, they are what counts, and a widget takes many of them.
        let step = if start.is_some() { by.signum() } else { by };
        let (here, beyond) = self.places_onward(picked, step)?;
        let here = here.into_iter().map(|to| (to, true));
        for (to, has_to_fit) in here.chain(beyond.into_iter().map(|to| (to, false))) {
            let mut tried = Self {
                layout: self.layout.clone(),
                ..*self
            };
            tried.move_to(slice::from_ref(picked), &to)?;
            let after = as_listed(&tried.layout, self.snapshot, self.grid);
            let fits = || problems(self.snapshot, &after, self.grid).is_empty();
            let is_far = || match (start, self.slot_of(&after, picked)) {
                (Some(start), Some(end)) => (end - start) * by.signum() >= by.saturating_abs(),
                _ => true,
            };
            // The person has to know that the next screen is full, and can make room there.
            if after != before && (!has_to_fit || (is_far() && fits())) {
                self.layout = tried.layout;
                break;
            }
        }
        Ok(())
    }

    /// The place of one thing on its screen, or `None` out of the screens and where nobody can
    /// tell what is where.
    fn slot_of(&self, layout: &Layout, picked: &Picked) -> Option<i32> {
        let mut pages = layout.pages.iter();
        let (page, index) = pages.find_map(|page| {
            let index = page.iter().position(|entry| is_picked(entry, picked))?;
            Some((page, index))
        })?;
        let sizes = page.iter().map(|entry| size_of(self.snapshot, entry));
        let cells = self.grid.arrange(sizes).into_iter();
        let cells: Vec<Cell> = cells.collect::<Option<_>>()?;
        let slot = self.grid.slot(cells[index].column, cells[index].row);
        i32::try_from(slot).ok()
    }

    /// Where one thing may go in a direction, in order: on the list where it is, and past its edge.
    fn places_onward(
        &self,
        picked: &Picked,
        by: i32,
    ) -> Result<(Vec<Place>, Vec<Place>), EditError> {
        let loose = self.position_of(|entry| is_picked(entry, picked));
        if let Some(Position { screen, index }) = loose {
            let here = onward(index, by, self.entries(screen).len());
            let here = here.map(|index| match screen {
                None => Place::Dock { index },
                Some(screen) => Place::Screen { screen, index },
            });
            let beyond = screen.and_then(|screen| neighbor(screen, by, self.layout.pages.len()));
            let index = if by > 0 { 0 } else { usize::MAX };
            let beyond = beyond.map(|screen| Place::Screen { screen, index });
            return Ok((here.collect(), beyond.into_iter().collect()));
        }

        let id = match picked {
            Picked::Item { id } => id,
            Picked::Folder { id } => return Err(EditError::UnknownFolder(id.clone())),
        };
        let found = self.layout.folders().find_map(|folder| {
            let mut pages = folder.pages.iter().enumerate();
            let place = |(page, items): (usize, &Vec<ItemId>)| {
                Some((folder, page, items.iter().position(|item| item == id)?))
            };
            pages.find_map(place)
        });
        let (folder, page, index) = found.ok_or_else(|| EditError::UnknownItem(id.clone()))?;
        let at = |page, index| Place::Folder {
            folder: folder.id.clone(),
            page,
            index,
        };
        let here = onward(index, by, folder.pages[page].len()).map(|index| at(page, index));
        let beyond = match neighbor(page, by, folder.pages.len()) {
            None => vec![],
            Some(page) if by > 0 => vec![at(page, 0)],
            // When that page is full, the last one there gives its place.
            Some(page) => {
                let count = folder.pages[page].len();
                vec![at(page, count), at(page, count.saturating_sub(1))]
            }
        };
        Ok((here.collect(), beyond))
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
            pages: self.grid.folder_pages(&items),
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

pub(crate) fn is_picked(entry: &Entry, picked: &Picked) -> bool {
    match (entry, picked) {
        (Entry::Item { id }, Picked::Item { id: wanted }) => id == wanted,
        (Entry::Folder(folder), Picked::Folder { id }) => folder.id == *id,
        _ => false,
    }
}

fn shifted(index: usize, by: i32) -> Option<usize> {
    index.checked_add_signed(isize::try_from(by).ok()?)
}

/// The positions of a list from a few places on up to its edge.
fn onward(index: usize, by: i32, count: usize) -> impl Iterator<Item = usize> {
    let step = by.signum();
    iter::successors(shifted(index, by), move |index| shifted(*index, step))
        .take_while(move |index| step != 0 && *index < count)
}

/// The list right after this one, or right before it.
fn neighbor(list: usize, by: i32, count: usize) -> Option<usize> {
    shifted(list, by.signum()).filter(|next| *next != list && *next < count)
}

fn insert<T>(list: &mut Vec<T>, index: usize, values: impl IntoIterator<Item = T>) {
    let index = index.min(list.len());
    list.splice(index..index, values);
}

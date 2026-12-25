//! An arrangement of items, with no knowledge of what each item is.

use std::{fmt, iter};

use serde::{Deserialize, Serialize};

use crate::item::ItemId;

/// Name of a folder inside one read of the home screen, or of one created in Griddo.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FolderId(String);

impl FolderId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FolderId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A folder and its pages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
    pub pages: Vec<Vec<ItemId>>,
}

/// What can be in the dock or on a screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Entry {
    Item { id: ItemId },
    Folder(Folder),
}

impl Entry {
    pub fn item(id: ItemId) -> Self {
        Self::Item { id }
    }

    /// Items in this entry: itself, or everything inside the folder.
    pub fn item_ids(&self) -> impl Iterator<Item = &ItemId> + Clone {
        let (single, folder) = match self {
            Self::Item { id } => (Some(id), None),
            Self::Folder(folder) => (None, Some(folder)),
        };
        single.into_iter().chain(
            folder
                .into_iter()
                .flat_map(|folder| folder.pages.iter().flatten()),
        )
    }
}

/// The dock and the screens, in the order they appear on the iPhone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Layout {
    pub dock: Vec<Entry>,
    pub pages: Vec<Vec<Entry>>,
}

impl Layout {
    /// Every entry, starting with the dock.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.dock.iter().chain(self.pages.iter().flatten())
    }

    /// Every item, including those inside folders, starting with the dock.
    pub fn item_ids(&self) -> impl Iterator<Item = &ItemId> {
        self.entries().flat_map(Entry::item_ids)
    }

    /// Every folder, starting with the dock.
    pub fn folders(&self) -> impl Iterator<Item = &Folder> {
        self.entries().filter_map(|entry| match entry {
            Entry::Folder(folder) => Some(folder),
            Entry::Item { .. } => None,
        })
    }

    /// The dock and then each screen.
    pub(crate) fn lists_mut(&mut self) -> impl Iterator<Item = &mut Vec<Entry>> {
        iter::once(&mut self.dock).chain(&mut self.pages)
    }

    /// The same layout without empty screens, empty folders and empty folder pages, which
    /// the iPhone does not keep.
    pub fn normalized(&self) -> Self {
        Self {
            dock: normalized_list(&self.dock),
            pages: self
                .pages
                .iter()
                .map(|page| normalized_list(page))
                .filter(|page| !page.is_empty())
                .collect(),
        }
    }
}

fn normalized_list(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Item { .. } => Some(entry.clone()),
            Entry::Folder(folder) => {
                let pages: Vec<_> = folder
                    .pages
                    .iter()
                    .filter(|page| !page.is_empty())
                    .cloned()
                    .collect();
                (!pages.is_empty()).then(|| {
                    Entry::Folder(Folder {
                        pages,
                        ..folder.clone()
                    })
                })
            }
        })
        .collect()
}

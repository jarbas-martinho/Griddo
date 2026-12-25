//! Organizing the screens by rules, without any AI.
//!
//! The first screen has what the person opens every day, the dock has the most used apps, and
//! the rest goes into folders by subject. The [`Style`] says where work goes and how much stays
//! out of folders.

use std::{collections::BTreeSet, slice};

use serde::{Deserialize, Serialize};

use crate::{
    check::size_of,
    device::InstalledApp,
    error::CoreError,
    grid::GridSpec,
    item::{Item, ItemId, ItemKind},
    layout::{Entry, Folder, FolderId, Layout},
    matcher::{AppFacts, is_same_name},
    repair::repair,
    snapshot::Snapshot,
    topics::{Language, Topic},
};

/// What the person wants at hand. An item in two lists stays in the first one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Wishes {
    /// The most used apps, for the dock.
    pub dock: Vec<ItemId>,
    /// What is opened every day, for the first screen.
    pub daily: Vec<ItemId>,
    /// For the second screen.
    pub work: Vec<ItemId>,
}

impl Wishes {
    /// A first guess for the person to change: the dock and the first screen stay as they are,
    /// and the apps that look like work get a screen.
    pub fn guess(snapshot: &Snapshot, apps: &[InstalledApp]) -> Self {
        let loose = |entries: &[Entry]| -> Vec<ItemId> {
            let items = entries.iter().filter_map(|entry| match entry {
                Entry::Item { id } => snapshot.item(id),
                Entry::Folder(_) => None,
            });
            let items = items.filter(|item| !item.kind().is_widget());
            items.map(|item| item.id().clone()).collect()
        };
        let dock = loose(&snapshot.layout().dock);
        let first_screen = snapshot.layout().pages.first();
        let daily = first_screen.map(|page| loose(page)).unwrap_or_default();
        let work = items_in_order(snapshot)
            .filter(|item| item.kind() == ItemKind::App)
            .filter(|item| Topic::of(AppFacts::of_item(item, apps)).id() == Topic::WORK)
            .map(|item| item.id().clone())
            .filter(|id| !dock.contains(id) && !daily.contains(id))
            .collect();
        Self { dock, daily, work }
    }
}

/// What goes on each screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Style {
    /// What is opened every day, then work, then the rest in folders by subject.
    #[default]
    Routine,
    /// What is opened every day, then all the rest in folders by subject, work included.
    Subject,
    /// As few screens as possible, with only some of the daily apps out of folders.
    Minimal,
}

/// Rows of daily apps that stay out of folders in [`Style::Minimal`].
pub const ESSENTIAL_ROWS: usize = 2;

/// How to organize.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OrganizeOptions {
    pub style: Style,
    /// Whether the folders of the draft stay, and only the loose apps get a new place.
    pub keep_folders: bool,
    /// Subjects with fewer apps than this stay out of folders.
    pub smallest_folder: usize,
}

impl Default for OrganizeOptions {
    fn default() -> Self {
        Self {
            style: Style::default(),
            keep_folders: false,
            smallest_folder: 2,
        }
    }
}

/// Suggests a layout that holds every item and fits the iPhone.
///
/// The folders that stay are the ones of `now`, which the person may have changed. All the rest
/// starts from the iPhone, so that trying one style does not change what the next one gives.
///
/// Widgets stay on the screen where they are, or go to the last ones when there are fewer
/// screens. New folders get their names in the given language. Organizing again with the same
/// wishes changes nothing.
pub fn organize(
    snapshot: &Snapshot,
    now: &Layout,
    apps: &[InstalledApp],
    grid: &GridSpec,
    wishes: &Wishes,
    options: &OrganizeOptions,
    language: Language,
) -> Result<Layout, CoreError> {
    let mut placed = BTreeSet::new();
    let mut pick = |ids: &[ItemId], most: usize| -> Vec<Entry> {
        let ids = ids.iter().filter(|id| {
            let item = snapshot.item(id);
            item.is_some_and(|item| !item.kind().is_widget()) && placed.insert((*id).clone())
        });
        ids.take(most).cloned().map(Entry::item).collect()
    };
    let all = usize::MAX;
    let dock = pick(&wishes.dock, all);
    let mut groups = match options.style {
        Style::Routine => vec![pick(&wishes.daily, all), pick(&wishes.work, all)],
        Style::Subject => vec![pick(&wishes.daily, all)],
        Style::Minimal => vec![pick(
            &wishes.daily,
            ESSENTIAL_ROWS * usize::from(grid.columns),
        )],
    };
    let subject = |item: &Item| match wishes.work.contains(item.id()) {
        true => Topic::WORK,
        false => Topic::of(AppFacts::of_item(item, apps)).id(),
    };
    groups.push(rest(
        snapshot, now, grid, &placed, subject, options, language,
    ));
    if options.style == Style::Minimal {
        groups = vec![groups.concat()];
    }

    let layout = Layout {
        dock,
        pages: fill_screens(snapshot, grid, &groups),
    };
    let folder_name = Topic::other().name(language);
    repair(&layout, snapshot, grid, folder_name)
}

/// Gives each group screens of its own. Its icons take the places of the icons that are there now,
/// around the widgets. The widgets of the screens that are left over go to the last one, or after
/// it.
fn fill_screens(snapshot: &Snapshot, grid: &GridSpec, groups: &[Vec<Entry>]) -> Vec<Vec<Entry>> {
    let now = &snapshot.layout().pages;
    let fits = |screen: &[Entry]| grid.fits(screen.iter().map(|entry| size_of(snapshot, entry)));
    let with_icons = |screen: usize, icons: &[Entry]| {
        let mut icons = icons.iter().cloned();
        let mut entries = Vec::new();
        for entry in now.get(screen).into_iter().flatten() {
            if is_widget(snapshot, entry) {
                entries.push(entry.clone());
            } else {
                entries.extend(icons.next());
            }
        }
        entries.extend(icons);
        entries
    };

    let mut screens = Vec::new();
    for group in groups {
        let mut waiting = &group[..];
        while !waiting.is_empty() {
            let here = screens.len();
            let most = waiting.len().min(grid.page_slots());
            let count = (0..=most)
                .rev()
                .find(|&count| fits(&with_icons(here, &waiting[..count])));
            // An empty screen takes even what this version does not know.
            let least = usize::from(with_icons(here, &[]).is_empty());
            let (icons, others) = waiting.split_at(count.unwrap_or_default().max(least));
            screens.push(with_icons(here, icons));
            waiting = others;
        }
    }

    let last = screens.len().saturating_sub(1);
    let left_over = now.iter().skip(screens.len()).flatten();
    for widget in left_over.filter(|entry| is_widget(snapshot, entry)) {
        let with_it = |screen: &[Entry]| [screen, slice::from_ref(widget)].concat();
        let place = (last..screens.len()).find(|&screen| fits(&with_it(&screens[screen])));
        match place {
            Some(screen) => screens[screen] = with_it(&screens[screen]),
            None => screens.push(vec![widget.clone()]),
        }
    }
    screens
}

/// Whatever was not picked: folders first, then the loose items.
fn rest(
    snapshot: &Snapshot,
    now: &Layout,
    grid: &GridSpec,
    placed: &BTreeSet<ItemId>,
    subject: impl Fn(&Item) -> &'static str,
    options: &OrganizeOptions,
    language: Language,
) -> Vec<Entry> {
    let mut folders = Vec::new();
    if options.keep_folders {
        folders.extend(now.folders().cloned());
        for folder in &mut folders {
            for page in &mut folder.pages {
                page.retain(|id| !placed.contains(id));
            }
        }
    }
    let kept: BTreeSet<ItemId> = folders
        .iter()
        .flat_map(|folder| folder.pages.concat())
        .collect();
    let waiting: Vec<&Item> = items_in_order(snapshot)
        .filter(|item| !item.kind().is_widget())
        .filter(|item| !placed.contains(item.id()) && !kept.contains(item.id()))
        .collect();

    let (known, mut loose): (Vec<&Item>, Vec<&Item>) = waiting
        .into_iter()
        .partition(|item| item.kind() != ItemKind::Unknown);
    for topic in Topic::all() {
        let is_about = |item: &&&Item| subject(item) == topic.id();
        let items: Vec<&Item> = known.iter().filter(is_about).copied().collect();
        let same_name = |folder: &Folder| {
            let mut names = topic.names();
            names.any(|name| is_same_name(name, &folder.name))
        };
        if let Some(folder) = folders.iter_mut().find(|folder| same_name(folder)) {
            for item in items {
                if !add(folder, item, grid) {
                    loose.push(item);
                }
            }
        } else if items.len() < options.smallest_folder {
            loose.extend(items);
        } else {
            let (items, others) = items.split_at(items.len().min(grid.folder_slots()));
            loose.extend(others);
            let ids: Vec<ItemId> = items.iter().map(|item| item.id().clone()).collect();
            let old = snapshot.layout().folders().find(|folder| same_name(folder));
            folders.push(Folder {
                id: match old {
                    Some(folder) => folder.id.clone(),
                    None => FolderId::new(format!("topic:{}", topic.id())),
                },
                name: topic.name(language).to_owned(),
                pages: grid.folder_pages(&ids),
            });
        }
    }
    // What the person wants at hand may have been all that a folder had.
    folders.retain(|folder| folder.pages.iter().any(|page| !page.is_empty()));
    let folders = folders.into_iter().map(Entry::Folder);
    let loose = loose.into_iter().map(|item| Entry::item(item.id().clone()));
    folders.chain(loose).collect()
}

/// Returns whether the folder had room.
fn add(folder: &mut Folder, item: &Item, grid: &GridSpec) -> bool {
    let id = item.id().clone();
    let has_room = folder.pages.len() < usize::from(grid.folder_max_pages);
    match folder.pages.last_mut() {
        Some(page) if page.len() < grid.folder_page_slots() => page.push(id),
        _ if has_room => folder.pages.push(vec![id]),
        _ => return false,
    }
    true
}

fn items_in_order(snapshot: &Snapshot) -> impl Iterator<Item = &Item> {
    let ids = snapshot.layout().item_ids();
    ids.filter_map(|id| snapshot.item(id))
}

fn is_widget(snapshot: &Snapshot, entry: &Entry) -> bool {
    match entry {
        Entry::Item { id } => {
            let item = snapshot.item(id);
            item.is_some_and(|item| item.kind().is_widget())
        }
        Entry::Folder(_) => false,
    }
}

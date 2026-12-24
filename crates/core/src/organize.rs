//! Organizing the screens by rules, without any AI.
//!
//! The first screen has what the person opens every day, the dock has the most used apps, and
//! the rest goes into folders by subject. The [`Style`] says where work goes and how much stays
//! out of folders.

use std::collections::BTreeSet;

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
    /// Whether the folders that exist stay, and only the loose apps get a new place.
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
/// Widgets stay on the screen where they are, or go to the last one when there are fewer
/// screens. New folders get their names in the given language. Organizing again with the same
/// wishes changes nothing.
pub fn organize(
    snapshot: &Snapshot,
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
    groups.push(rest(
        snapshot, apps, grid, &placed, wishes, options, language,
    ));
    if options.style == Style::Minimal {
        groups = fill_the_first(snapshot, grid, groups.concat());
    } else {
        groups.retain(|group| !group.is_empty());
    }

    let last = groups.len().saturating_sub(1);
    let mut screens = vec![Vec::new(); last + 1];
    for (screen, entries) in snapshot.layout().pages.iter().enumerate() {
        let widgets = entries.iter().filter(|entry| is_widget(snapshot, entry));
        screens[screen.min(last)].extend(widgets.cloned());
    }
    for (screen, group) in screens.iter_mut().zip(groups) {
        screen.extend(group);
    }
    let layout = Layout {
        dock,
        pages: screens
            .into_iter()
            .flat_map(|entries| split(snapshot, grid, entries))
            .filter(|entries| !entries.is_empty())
            .collect(),
    };
    let folder_name = Topic::other().name(language);
    repair(&layout, snapshot, grid, folder_name)
}

/// Divides the entries between the first screen, next to the widgets that it has, and the others.
fn fill_the_first(snapshot: &Snapshot, grid: &GridSpec, entries: Vec<Entry>) -> Vec<Vec<Entry>> {
    let first = snapshot.layout().pages.first().into_iter().flatten();
    let widgets = first.filter(|entry| is_widget(snapshot, entry)).cloned();
    let mut screens = split(snapshot, grid, widgets.chain(entries).collect());
    for screen in &mut screens {
        screen.retain(|entry| !is_widget(snapshot, entry));
    }
    let others = screens.split_off(1).concat();
    screens.push(others);
    screens
}

/// Whatever was not picked: folders first, then the loose items.
fn rest(
    snapshot: &Snapshot,
    apps: &[InstalledApp],
    grid: &GridSpec,
    placed: &BTreeSet<ItemId>,
    wishes: &Wishes,
    options: &OrganizeOptions,
    language: Language,
) -> Vec<Entry> {
    let mut folders = Vec::new();
    if options.keep_folders {
        folders.extend(snapshot.layout().folders().cloned());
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
    let subject = |item: &Item| match wishes.work.contains(item.id()) {
        true => Topic::WORK,
        false => Topic::of(AppFacts::of_item(item, apps)).id(),
    };
    for topic in Topic::all() {
        let is_about = |item: &&&Item| subject(item) == topic.id();
        let items: Vec<&Item> = known.iter().filter(is_about).copied().collect();
        let ids = || items.iter().map(|item| item.id().clone());
        let same_name = |folder: &Folder| {
            let mut names = topic.names();
            names.any(|name| is_same_name(name, &folder.name))
        };
        if let Some(folder) = folders.iter_mut().find(|folder| same_name(folder)) {
            for id in ids() {
                add(folder, id, grid);
            }
        } else if items.len() < options.smallest_folder {
            loose.extend(items);
        } else {
            let old = snapshot.layout().folders().find(|folder| same_name(folder));
            folders.push(Folder {
                id: match old {
                    Some(folder) => folder.id.clone(),
                    None => FolderId::new(format!("topic:{}", topic.id())),
                },
                name: topic.name(language).to_owned(),
                pages: grid.folder_pages(&ids().collect::<Vec<_>>()),
            });
        }
    }
    let folders = folders.into_iter().map(Entry::Folder);
    let loose = loose.into_iter().map(|item| Entry::item(item.id().clone()));
    folders.chain(loose).collect()
}

fn add(folder: &mut Folder, id: ItemId, grid: &GridSpec) {
    match folder.pages.last_mut() {
        Some(page) if page.len() < grid.folder_page_slots() => page.push(id),
        _ => folder.pages.push(vec![id]),
    }
}

/// Starts another screen whenever one is full.
fn split(snapshot: &Snapshot, grid: &GridSpec, entries: Vec<Entry>) -> Vec<Vec<Entry>> {
    let mut screens: Vec<Vec<Entry>> = vec![Vec::new()];
    for entry in entries {
        if let Some(screen) = screens.last_mut() {
            screen.push(entry);
            let fits = grid.fits(screen.iter().map(|entry| size_of(snapshot, entry)));
            if !fits && screen.len() > 1 {
                let extra = screen.split_off(screen.len() - 1);
                screens.push(extra);
            }
        }
    }
    screens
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

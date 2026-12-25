//! Layouts written by someone who does not know the rules.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, folder, state, widget};
use griddo_core::{
    CoreError,
    check::problems,
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, Folder, FolderId, Layout},
    repair::repair,
    snapshot::Snapshot,
};
use plist::Value;
use pretty_assertions::assert_eq;
use proptest::prelude::*;

fn apps(prefix: &str, count: usize) -> Vec<Value> {
    (0..count)
        .map(|n| app(&format!("{prefix}{n}"), "App"))
        .collect()
}

fn entry(name: &str) -> Entry {
    Entry::item(id(name))
}

fn id(name: &str) -> ItemId {
    match name.split_once(':') {
        Some(_) => ItemId::new(name),
        None => ItemId::new(format!("app:{name}")),
    }
}

fn new_folder(id_: &str, name: &str, pages: &[&[&str]]) -> Entry {
    let page = |page: &&[&str]| page.iter().map(|name| id(name)).collect();
    Entry::Folder(Folder {
        id: FolderId::new(id_),
        name: name.into(),
        pages: pages.iter().map(page).collect(),
    })
}

fn fixed(snapshot: &Snapshot, layout: &Layout) -> Layout {
    let grid = GridSpec::default();
    let layout = repair(layout, snapshot, &grid, "Pasta").unwrap();
    snapshot.check_items(&layout).unwrap();
    assert_eq!(problems(snapshot, &layout, &grid), []);
    layout
}

#[test]
fn a_layout_that_is_right_comes_back_the_same() {
    let snapshot = Snapshot::from_raw(&common::sample());

    assert_eq!(fixed(&snapshot, snapshot.layout()), *snapshot.layout());
}

#[test]
fn ignores_inventions_and_repeats_and_puts_the_forgotten_at_the_end() {
    let snapshot = Snapshot::from_raw(&state(vec![apps("d", 1), apps("a", 4)]));
    let layout = Layout {
        dock: vec![entry("a3"), entry("invented")],
        pages: vec![vec![entry("a1"), entry("a3"), entry("a1")]],
    };

    assert_eq!(
        fixed(&snapshot, &layout),
        Layout {
            dock: vec![entry("a3")],
            pages: vec![vec![entry("a1"), entry("d0"), entry("a0"), entry("a2")]],
        }
    );
}

#[test]
fn what_does_not_fit_in_the_dock_goes_to_the_first_screen() {
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![],
        apps("a", 6),
        vec![widget("W", "a0", "w", "small")],
    ]));
    let layout = Layout {
        dock: vec![
            entry("widget:W"),
            entry("a0"),
            entry("a1"),
            entry("a2"),
            entry("a3"),
            entry("a4"),
        ],
        pages: vec![vec![entry("a5")]],
    };

    assert_eq!(
        fixed(&snapshot, &layout),
        Layout {
            dock: vec![entry("a0"), entry("a1"), entry("a2"), entry("a3")],
            pages: vec![vec![entry("a5"), entry("widget:W"), entry("a4")]],
        }
    );
}

#[test]
fn folders_get_a_name_an_id_and_the_right_pages() {
    let mut second = vec![widget("W", "a0", "w", "small")];
    second.extend(apps("a", 13));
    let snapshot = Snapshot::from_raw(&state(vec![vec![], second]));
    let names: Vec<String> = (0..11).map(|n| format!("a{n}")).collect();
    let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
    names.insert(2, "widget:W");
    let layout = Layout {
        dock: vec![],
        pages: vec![vec![
            new_folder("new:1", " ", &[&names]),
            new_folder("new:1", "Outra", &[&["a11"], &["a12"]]),
        ]],
    };

    let layout = fixed(&snapshot, &layout);

    let folders: Vec<&Folder> = layout.folders().collect();
    let sizes = |folder: &Folder| folder.pages.iter().map(Vec::len).collect::<Vec<_>>();
    assert_eq!(folders[0].name, "Pasta");
    assert_eq!(sizes(folders[0]), [9, 2]);
    assert_eq!(folders[1].name, "Outra");
    assert_eq!(sizes(folders[1]), [1, 1]);
    assert_ne!(folders[0].id, folders[1].id);
    assert_eq!(layout.pages[0][2], entry("widget:W"));
}

#[test]
fn what_does_not_fit_in_a_folder_stays_out_of_it() {
    let mut lists = vec![vec![]];
    lists.extend(apps("a", 137).chunks(24).map(<[Value]>::to_vec));
    let snapshot = Snapshot::from_raw(&state(lists));
    let names: Vec<String> = (0..137).map(|n| format!("a{n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let layout = Layout {
        dock: vec![],
        pages: vec![vec![new_folder("new:1", "Cheia", &[&names])]],
    };

    let layout = fixed(&snapshot, &layout);

    let folder = layout.folders().next().unwrap();
    assert_eq!(folder.pages.len(), 15);
    assert_eq!(layout.pages[0][1..], [entry("a135"), entry("a136")]);
}

#[test]
fn a_crowded_screen_gives_the_rest_to_the_next_with_room() {
    let snapshot = Snapshot::from_raw(&state(vec![vec![], apps("a", 24), apps("b", 5)]));
    let mut layout = snapshot.layout().clone();
    let extra: Vec<Entry> = layout.pages[1].drain(..3).collect();
    layout.pages[0].splice(0..0, extra);

    let layout = fixed(&snapshot, &layout);

    assert_eq!(layout.pages[0].len(), 24);
    assert_eq!(layout.pages[0][0], entry("b0"));
    assert_eq!(
        layout.pages[1],
        [
            entry("b3"),
            entry("b4"),
            entry("a21"),
            entry("a22"),
            entry("a23")
        ]
    );
}

#[test]
fn nothing_joins_a_widget_of_unknown_size() {
    let mut first = vec![widget("New", "a0", "w", "gigantic")];
    first.extend(apps("a", 2));
    let snapshot = Snapshot::from_raw(&state(vec![vec![], first, apps("b", 2)]));
    let layout = Layout {
        dock: vec![],
        pages: vec![vec![
            entry("b0"),
            entry("widget:New"),
            entry("a1"),
            entry("a0"),
            entry("b1"),
        ]],
    };

    assert_eq!(
        fixed(&snapshot, &layout).pages,
        [
            vec![entry("widget:New"), entry("a1")],
            vec![entry("b0"), entry("a0"), entry("b1")],
        ]
    );
}

/// Where the layout left no room for it, the last icons are the ones that go on.
#[test]
fn a_forgotten_widget_stays_on_its_screen_even_when_it_is_full() {
    let mut first = vec![widget("W", "a0", "w", "medium")];
    first.extend(apps("a", 16));
    let snapshot = Snapshot::from_raw(&state(vec![vec![], first, apps("b", 10)]));
    let full = (0..16).map(|n| format!("a{n}"));
    let full = full.chain((0..8).map(|n| format!("b{n}")));
    let layout = Layout {
        dock: vec![],
        pages: vec![
            full.map(|name| entry(&name)).collect(),
            vec![entry("b8"), entry("b9")],
        ],
    };

    let layout = fixed(&snapshot, &layout);

    assert!(layout.pages[0].contains(&entry("widget:W")));
    assert_eq!(layout.pages[0].len(), 17);
    assert_eq!(layout.pages[1].len(), 10);
}

#[test]
fn too_many_screens_are_folded_into_the_first_ones() {
    let snapshot = Snapshot::from_raw(&state(vec![vec![], apps("a", 20)]));
    let layout = Layout {
        dock: vec![],
        pages: (0..20).map(|n| vec![entry(&format!("a{n}"))]).collect(),
    };

    let layout = fixed(&snapshot, &layout);

    assert_eq!(layout.pages.len(), 15);
    assert_eq!(layout.pages[0].len(), 6);
}

#[test]
fn says_when_there_is_no_room() {
    let snapshot = Snapshot::from_raw(&state(vec![vec![], apps("a", 4)]));
    let grid = GridSpec {
        columns: 1,
        rows: 1,
        dock_capacity: 1,
        max_pages: 1,
        ..GridSpec::default()
    };
    let layout = Layout {
        dock: vec![entry("a0")],
        pages: vec![vec![entry("a3")], vec![entry("a2")]],
    };

    assert_eq!(
        repair(&layout, &snapshot, &grid, "Pasta"),
        Err(CoreError::NoRoom)
    );
}

/// A home screen with widgets of every size, one of them unknown, and two folders.
fn varied() -> Snapshot {
    let mut first = vec![
        widget("S", "a0", "w", "small"),
        widget("M", "a0", "w", "medium"),
        widget("U", "a0", "w", "gigantic"),
    ];
    first.extend(apps("a", 5));
    let mut second = vec![
        widget("L", "a0", "w", "large"),
        folder("Pasta", vec![apps("f", 9), apps("g", 2)]),
        folder("", vec![apps("h", 2)]),
    ];
    second.extend(apps("b", 4));
    Snapshot::from_raw(&state(vec![apps("d", 4), first, second]))
}

fn any_entry() -> impl Strategy<Value = Entry> {
    let mut ids: Vec<ItemId> = varied().layout().item_ids().cloned().collect();
    ids.push(ItemId::new("app:invented"));
    let any_id = proptest::sample::select(ids);
    let any_page = proptest::collection::vec(any_id.clone(), 0..12);
    let any_folder = (
        proptest::sample::select(vec!["folder:Pasta", "folder:", "new:1", "new:2"]),
        proptest::sample::select(vec!["Pasta", "", "Nova"]),
        proptest::collection::vec(any_page, 0..4),
    );
    prop_oneof![
        3 => any_id.prop_map(Entry::item),
        1 => any_folder.prop_map(|(id, name, pages)| Entry::Folder(Folder {
            id: FolderId::new(id),
            name: name.into(),
            pages,
        })),
    ]
}

proptest! {
    #[test]
    fn any_layout_becomes_one_that_fits(
        dock in proptest::collection::vec(any_entry(), 0..7),
        pages in proptest::collection::vec(proptest::collection::vec(any_entry(), 0..30), 0..20),
    ) {
        let snapshot = varied();
        let grid = GridSpec::default();

        let repaired = repair(&Layout { dock, pages }, &snapshot, &grid, "Pasta").unwrap();

        prop_assert!(snapshot.check_items(&repaired).is_ok());
        prop_assert_eq!(problems(&snapshot, &repaired, &grid), vec![]);
        prop_assert_eq!(&repair(&repaired, &snapshot, &grid, "Pasta").unwrap(), &repaired);
    }
}

//! Changes made by hand.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, folder, state, widget};
use griddo_core::{
    check::{Problem, problems},
    draft::Draft,
    edit::{Edit, EditError, Picked, Place, apply},
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, FolderId, Layout},
    snapshot::Snapshot,
};
use plist::Value;
use pretty_assertions::assert_eq;
use proptest::prelude::*;

/// Dock: d0 d1. Screens: a0 a1 a2 | [Pasta: f0 f1 f2] b0 | W c0.
fn small() -> Snapshot {
    let named = |name: &str| app(name, name);
    Snapshot::from_raw(&state(vec![
        vec![named("d0"), named("d1")],
        vec![named("a0"), named("a1"), named("a2")],
        vec![
            folder("Pasta", vec![vec![named("f0"), named("f1"), named("f2")]]),
            named("b0"),
        ],
        vec![widget("W", "c0", "w", "small"), named("c0")],
    ]))
}

/// The layout as text, such as `d0 d1 | a0 a1 a2 | Pasta(f0 f1 f2) b0 | widget:W c0`.
fn draw(layout: &Layout) -> String {
    let name = |id: &ItemId| id.as_str().trim_start_matches("app:").to_owned();
    let entry = |entry: &Entry| match entry {
        Entry::Item { id } => name(id),
        Entry::Folder(folder) => {
            let page = |page: &Vec<ItemId>| page.iter().map(name).collect::<Vec<_>>().join(" ");
            let pages: Vec<String> = folder.pages.iter().map(page).collect();
            format!("{}({})", folder.name, pages.join(" / "))
        }
    };
    let list = |entries: &Vec<Entry>| entries.iter().map(entry).collect::<Vec<_>>().join(" ");
    let lists: Vec<String> = [&layout.dock]
        .into_iter()
        .chain(&layout.pages)
        .map(list)
        .collect();
    lists.join(" | ")
}

fn item(name: &str) -> Picked {
    let id = ItemId::new(format!("app:{name}"));
    Picked::Item { id }
}

fn items(names: &[&str]) -> Vec<ItemId> {
    let id = |name: &&str| ItemId::new(format!("app:{name}"));
    names.iter().map(id).collect()
}

fn pasta() -> FolderId {
    FolderId::new("folder:Pasta")
}

fn after(edit: &Edit) -> Result<String, EditError> {
    let snapshot = small();
    let layout = apply(edit, snapshot.layout(), &snapshot, &GridSpec::default())?;
    snapshot.check_items(&layout).unwrap();
    Ok(draw(&layout))
}

fn move_to(picked: Vec<Picked>, to: Place) -> Edit {
    Edit::Move { picked, to }
}

#[test]
fn moves_an_app_within_a_screen_counting_without_it() {
    let to = Place::Screen {
        screen: 0,
        index: 2,
    };

    assert_eq!(
        after(&move_to(vec![item("a0")], to)).unwrap(),
        "d0 d1 | a1 a2 a0 | Pasta(f0 f1 f2) b0 | widget:W c0"
    );
}

#[test]
fn moves_several_things_at_once_in_the_order_they_were_picked() {
    let picked = vec![
        item("c0"),
        Picked::Folder { id: pasta() },
        item("d1"),
        item("c0"),
    ];
    let to = Place::Screen {
        screen: 0,
        index: 1,
    };

    assert_eq!(
        after(&move_to(picked, to)).unwrap(),
        "d0 | a0 c0 Pasta(f0 f1 f2) d1 a1 a2 | b0 | widget:W"
    );
}

#[test]
fn an_item_picked_together_with_its_folder_stays_in_the_folder() {
    let picked = vec![item("f1"), Picked::Folder { id: pasta() }];

    assert_eq!(
        after(&move_to(picked, Place::Dock { index: 0 })).unwrap(),
        "Pasta(f0 f1 f2) d0 d1 | a0 a1 a2 | b0 | widget:W c0"
    );
}

#[test]
fn a_screen_and_a_folder_disappear_when_the_last_thing_leaves() {
    let picked = vec![item("f0"), item("f1"), item("f2"), item("b0")];

    assert_eq!(
        after(&move_to(picked, Place::Dock { index: 9 })).unwrap(),
        "d0 d1 f0 f1 f2 b0 | a0 a1 a2 | widget:W c0"
    );
}

#[test]
fn screen_numbers_are_those_from_before_the_change() {
    // The first screen becomes empty, and the third is still the third.
    let picked = vec![item("a0"), item("a1"), item("a2")];
    let to = Place::Screen {
        screen: 2,
        index: 0,
    };

    assert_eq!(
        after(&move_to(picked, to)).unwrap(),
        "d0 d1 | Pasta(f0 f1 f2) b0 | a0 a1 a2 widget:W c0"
    );
}

#[test]
fn opens_a_new_screen() {
    let to = Place::NewScreen { before: 1 };

    assert_eq!(
        after(&move_to(vec![item("d0"), item("b0")], to)).unwrap(),
        "d1 | a0 a1 a2 | d0 b0 | Pasta(f0 f1 f2) | widget:W c0"
    );
}

#[test]
fn a_full_folder_page_pushes_the_last_ones_to_the_next() {
    let snapshot = small();
    let grid = GridSpec {
        folder_columns: 3,
        folder_rows: 1,
        ..GridSpec::default()
    };
    let to = Place::Folder {
        folder: pasta(),
        page: 0,
        index: 1,
    };
    let edit = move_to(vec![item("a0"), item("a1")], to);

    let layout = apply(&edit, snapshot.layout(), &snapshot, &grid).unwrap();

    assert_eq!(
        draw(&layout),
        "d0 d1 | a2 | Pasta(f0 a0 a1 / f1 f2) b0 | widget:W c0"
    );
}

#[test]
fn moving_the_only_item_of_a_folder_inside_it_keeps_the_folder() {
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![],
        vec![folder("Pasta", vec![vec![app("f0", "f0")]])],
    ]));
    let to = Place::Folder {
        folder: pasta(),
        page: 0,
        index: 0,
    };
    let edit = move_to(vec![item("f0")], to);

    let layout = apply(&edit, snapshot.layout(), &snapshot, &GridSpec::default()).unwrap();

    assert_eq!(draw(&layout), " | Pasta(f0)");
}

#[test]
fn a_folder_dropped_on_another_is_emptied_into_it() {
    let snapshot = small();
    let create = Edit::CreateFolder {
        name: "Nova".into(),
        items: items(&["a1", "a2"]),
    };
    let grid = GridSpec::default();
    let layout = apply(&create, snapshot.layout(), &snapshot, &grid).unwrap();
    let nova = layout.folders().next().unwrap().id.clone();
    let to = Place::Folder {
        folder: pasta(),
        page: 0,
        index: 1,
    };
    let picked = vec![
        Picked::Folder { id: nova },
        Picked::Folder { id: pasta() },
        item("f2"),
    ];

    let layout = apply(&move_to(picked, to), &layout, &snapshot, &grid).unwrap();

    assert_eq!(
        draw(&layout),
        "d0 d1 | a0 | Pasta(f0 a1 a2 f2 f1) b0 | widget:W c0"
    );
}

#[test]
fn a_new_folder_takes_the_place_of_the_first_item() {
    let create = |names: &[&str]| {
        after(&Edit::CreateFolder {
            name: "Nova".into(),
            items: items(names),
        })
    };

    assert_eq!(
        create(&["a2", "a0", "b0"]).unwrap(),
        "d0 d1 | a1 Nova(a2 a0 b0) | Pasta(f0 f1 f2) | widget:W c0"
    );
    assert_eq!(
        create(&["d1", "a0"]).unwrap(),
        "d0 Nova(d1 a0) | a1 a2 | Pasta(f0 f1 f2) b0 | widget:W c0"
    );
    // There are no folders inside folders, so it goes right after.
    assert_eq!(
        create(&["f1", "a0"]).unwrap(),
        "d0 d1 | a1 a2 | Pasta(f0 f2) Nova(f1 a0) b0 | widget:W c0"
    );
    assert_eq!(
        create(&["f0", "f1", "f2"]).unwrap(),
        "d0 d1 | a0 a1 a2 | Nova(f0 f1 f2) b0 | widget:W c0"
    );
}

#[test]
fn new_folders_never_share_an_id() {
    let mut draft = Draft::new(small(), GridSpec::default());
    for name in ["a0", "a1", "a2"] {
        let items = items(&[name]);
        let name = "Nova".into();
        draft.apply(&Edit::CreateFolder { name, items }).unwrap();
    }

    let mut ids: Vec<&FolderId> = draft.layout().folders().map(|folder| &folder.id).collect();
    ids.sort();
    ids.dedup();

    assert_eq!(ids.len(), 4);
}

#[test]
fn renames_and_dissolves_folders() {
    let rename = Edit::RenameFolder {
        folder: pasta(),
        name: "Outra".into(),
    };
    let dissolve = Edit::DissolveFolder { folder: pasta() };

    assert_eq!(
        after(&rename).unwrap(),
        "d0 d1 | a0 a1 a2 | Outra(f0 f1 f2) b0 | widget:W c0"
    );
    assert_eq!(
        after(&dissolve).unwrap(),
        "d0 d1 | a0 a1 a2 | f0 f1 f2 b0 | widget:W c0"
    );
}

#[test]
fn moves_whole_screens() {
    assert_eq!(
        after(&Edit::MoveScreen { from: 0, to: 2 }).unwrap(),
        "d0 d1 | Pasta(f0 f1 f2) b0 | widget:W c0 | a0 a1 a2"
    );
}

#[test]
fn what_does_not_fit_goes_to_the_next_screens() {
    let apps = |prefix: &str, count: usize| -> Vec<Value> {
        (0..count)
            .map(|n| app(&format!("{prefix}{n}"), "App"))
            .collect()
    };
    let snapshot = Snapshot::from_raw(&state(vec![apps("d", 3), apps("a", 24), apps("b", 23)]));
    let grid = GridSpec::default();
    let mut draft = Draft::new(snapshot, grid);
    let to = Place::Screen {
        screen: 0,
        index: 0,
    };
    let picked = vec![item("d0"), item("d1"), item("d2")];
    draft.apply(&move_to(picked, to)).unwrap();
    assert!(matches!(
        draft.problems()[..],
        [Problem::ScreenTooFull { screen: 0, .. }]
    ));

    draft.apply(&Edit::SpillScreen { screen: 0 }).unwrap();

    assert_eq!(draft.problems(), []);
    let pages = &draft.layout().pages;
    let sizes: Vec<usize> = pages.iter().map(Vec::len).collect();
    assert_eq!(sizes, [24, 24, 2]);
    assert_eq!(pages[1][0], Entry::item(ItemId::new("app:a21")));
    assert_eq!(pages[2][0], Entry::item(ItemId::new("app:b21")));
}

#[test]
fn refuses_what_makes_no_sense() {
    let into_folder = Place::Folder {
        folder: pasta(),
        page: 0,
        index: 0,
    };
    let widget = ItemId::new("widget:W");
    let picked_widget = || vec![Picked::Item { id: widget.clone() }];
    let dock = || Place::Dock { index: 0 };
    let outside = || EditError::WidgetOutsideScreen(widget.clone());

    assert_eq!(after(&move_to(picked_widget(), dock())), Err(outside()));
    assert_eq!(
        after(&move_to(picked_widget(), into_folder.clone())),
        Err(outside())
    );
    assert_eq!(
        after(&Edit::CreateFolder {
            name: "Nova".into(),
            items: vec![widget.clone()],
        }),
        Err(outside())
    );
    assert_eq!(
        after(&move_to(vec![], dock())),
        Err(EditError::NothingPicked)
    );
    assert_eq!(
        after(&move_to(vec![Picked::Folder { id: pasta() }], into_folder)),
        Err(EditError::NothingPicked)
    );
    assert_eq!(
        after(&move_to(vec![item("nope")], dock())),
        Err(EditError::UnknownItem(ItemId::new("app:nope")))
    );
    assert_eq!(
        after(&Edit::MoveScreen { from: 9, to: 0 }),
        Err(EditError::UnknownScreen(9))
    );
}

#[test]
fn steps_can_be_undone_and_repeated() {
    let mut draft = Draft::new(small(), GridSpec::default());
    let original = draw(draft.layout());
    assert!(!draft.is_changed());

    draft
        .apply(&move_to(vec![item("a0")], Place::Dock { index: 0 }))
        .unwrap();
    let moved = draw(draft.layout());
    draft
        .apply(&Edit::DissolveFolder { folder: pasta() })
        .unwrap();
    assert!(draft.is_changed());

    assert!(draft.undo());
    assert_eq!(draw(draft.layout()), moved);
    assert!(draft.undo());
    assert_eq!(draw(draft.layout()), original);
    assert!(!draft.undo());
    assert!(draft.redo());
    assert_eq!(draw(draft.layout()), moved);

    // A new step after an undo throws away what had been undone.
    draft.apply(&Edit::MoveScreen { from: 0, to: 1 }).unwrap();
    assert!(!draft.can_redo());
}

#[test]
fn a_refused_or_useless_change_is_not_a_step() {
    let mut draft = Draft::new(small(), GridSpec::default());

    draft
        .apply(&Edit::MoveScreen { from: 9, to: 0 })
        .unwrap_err();
    draft.apply(&Edit::MoveScreen { from: 1, to: 1 }).unwrap();

    assert!(!draft.can_undo());
}

#[test]
fn a_whole_new_layout_is_refused_when_it_loses_an_item() {
    let mut draft = Draft::new(small(), GridSpec::default());
    let mut layout = draft.layout().clone();
    layout.dock.pop();

    assert!(draft.replace(&layout).is_err());
    assert!(!draft.is_changed());
}

const APPS: &[&str] = &["d0", "d1", "a0", "a1", "a2", "f0", "f1", "f2", "b0", "c0"];

fn any_edit() -> impl Strategy<Value = Edit> {
    let any_item = proptest::sample::select(APPS).prop_map(item);
    let any_folder = prop_oneof![Just(pasta()), Just(FolderId::new("new:1"))];
    let picked = prop_oneof![
        4 => any_item,
        1 => any_folder.clone().prop_map(|id| Picked::Folder { id }),
        1 => Just(Picked::Item { id: ItemId::new("widget:W") }),
    ];
    let place = prop_oneof![
        (0..5_usize).prop_map(|index| Place::Dock { index }),
        (0..4_usize, 0..5_usize).prop_map(|(screen, index)| Place::Screen { screen, index }),
        (0..5_usize).prop_map(|before| Place::NewScreen { before }),
        (any_folder.clone(), 0..3_usize, 0..5_usize).prop_map(|(folder, page, index)| {
            Place::Folder {
                folder,
                page,
                index,
            }
        }),
    ];
    let some_items = proptest::sample::subsequence(APPS, 1..5);
    prop_oneof![
        5 => (proptest::collection::vec(picked, 1..5), place)
            .prop_map(|(picked, to)| Edit::Move { picked, to }),
        2 => some_items.prop_map(|names| Edit::CreateFolder {
            name: "Nova".into(),
            items: items(&names),
        }),
        1 => any_folder.prop_map(|folder| Edit::DissolveFolder { folder }),
        1 => (0..4_usize, 0..4_usize).prop_map(|(from, to)| Edit::MoveScreen { from, to }),
        1 => (0..4_usize).prop_map(|screen| Edit::SpillScreen { screen }),
    ]
}

proptest! {
    #[test]
    fn no_sequence_of_changes_loses_or_repeats_an_item(
        edits in proptest::collection::vec(any_edit(), 1..30)
    ) {
        let grid = GridSpec { columns: 2, rows: 3, ..GridSpec::default() };
        let snapshot = small();
        let mut layout = snapshot.layout().clone();
        for edit in &edits {
            if let Ok(next) = apply(edit, &layout, &snapshot, &grid) {
                prop_assert!(snapshot.check_items(&next).is_ok());
                prop_assert_eq!(&next, &next.normalized());
                layout = next;
            }
            if let Edit::SpillScreen { screen } = edit {
                let full = problems(&snapshot, &layout, &grid)
                    .into_iter()
                    .any(|problem| matches!(
                        problem,
                        Problem::ScreenTooFull { screen: full, .. }
                            | Problem::ScreenDoesNotFit { screen: full, .. }
                            if full == *screen
                    ));
                prop_assert!(!full);
            }
        }
    }
}

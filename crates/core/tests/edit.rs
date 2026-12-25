//! Changes made by hand.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, folder, state, widget};
use griddo_core::{
    draft::Draft,
    edit::{Edit, EditError, Picked, Place, apply},
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, FolderId, Layout},
    order::as_listed,
    snapshot::Snapshot,
};
use plist::Value;
use pretty_assertions::{assert_eq, assert_ne};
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
fn a_preview_keeps_what_the_change_leaves_empty() {
    // So the numbers go on meaning the same while the person drags.
    let draft = Draft::new(small(), GridSpec::default());
    let to = |screen, index| Place::Screen { screen, index };
    let screen = move_to(vec![item("a0"), item("a1"), item("a2")], to(2, 9));
    let folder = move_to(vec![item("f0"), item("f1"), item("f2")], to(1, 9));

    let without_a_screen = draft.preview(&screen).unwrap();
    let without_a_folder = draft.preview(&folder).unwrap();

    assert_eq!(
        draw(&without_a_screen),
        "d0 d1 |  | Pasta(f0 f1 f2) b0 | widget:W c0 a0 a1 a2"
    );
    assert_eq!(
        draw(&without_a_folder),
        "d0 d1 | a0 a1 a2 | Pasta() b0 f0 f1 f2 | widget:W c0"
    );
    assert_eq!(draft.layout(), small().layout());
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

fn nudge(picked: Picked, by: i32) -> Edit {
    Edit::Nudge { picked, by }
}

#[test]
fn goes_a_few_places_on_and_then_to_the_next_screen() {
    let folder = || Picked::Folder { id: pasta() };
    let last = "widget:W c0";
    let same = "d0 d1 | a0 a1 a2 | Pasta(f0 f1 f2) b0";
    let expected = [
        (item("a0"), 1, "d0 d1 | a1 a0 a2 | Pasta(f0 f1 f2) b0"),
        (item("a2"), -2, "d0 d1 | a2 a0 a1 | Pasta(f0 f1 f2) b0"),
        (item("a1"), 4, "d0 d1 | a0 a2 | a1 Pasta(f0 f1 f2) b0"),
        (folder(), -1, "d0 d1 | a0 a1 a2 Pasta(f0 f1 f2) | b0"),
        (item("d0"), 1, "d1 d0 | a0 a1 a2 | Pasta(f0 f1 f2) b0"),
        // There is nothing before the first screen, after the last one or past an end of the dock.
        (item("a0"), -1, same),
        (item("c0"), i32::MAX, same),
        (item("d0"), i32::MIN, same),
        (item("d1"), 1, same),
        (item("a0"), 0, same),
    ];

    for (picked, by, expected) in expected {
        let edit = nudge(picked, by);
        let expected = format!("{expected} | {last}");
        assert_eq!(after(&edit), Ok(expected), "{edit:?}");
    }
    assert_eq!(
        after(&nudge(item("nope"), 1)),
        Err(EditError::UnknownItem(ItemId::new("app:nope")))
    );
}

#[test]
fn goes_a_few_places_on_inside_a_folder_and_then_to_its_next_page() {
    let named = |name: &str| app(name, name);
    let pages = [["f0", "f1"], ["f2", "f3"]];
    let pages = pages.map(|page| page.map(named).into()).into();
    let snapshot = Snapshot::from_raw(&state(vec![vec![], vec![folder("Pasta", pages)]]));
    let after = |name, by, places| {
        let grid = GridSpec {
            folder_columns: 1,
            folder_rows: places,
            ..GridSpec::default()
        };
        draw(&apply(&nudge(item(name), by), snapshot.layout(), &snapshot, &grid).unwrap())
    };

    let same = " | Pasta(f0 f1 / f2 f3)";
    assert_eq!(after("f0", 1, 9), " | Pasta(f1 f0 / f2 f3)");
    assert_eq!(after("f1", 1, 9), " | Pasta(f0 / f1 f2 f3)");
    assert_eq!(after("f2", -1, 9), " | Pasta(f0 f1 f2 / f3)");
    // The page is full, so the last one there gives its place.
    assert_eq!(after("f2", -1, 2), " | Pasta(f0 f2 / f1 f3)");
    assert_eq!(after("f0", -1, 9), same);
    assert_eq!(after("f3", 3, 9), same);
}

/// One screen with widgets, by the first letter of their size, and with apps, by any other name.
fn screen_of(names: &str) -> Draft {
    let page = names.split(' ').map(|name| match &name[..1] {
        "S" => widget(name, "a", "kind", "small"),
        "M" => widget(name, "a", "kind", "medium"),
        "L" => widget(name, "a", "kind", "large"),
        _ => app(name, "App"),
    });
    let snapshot = Snapshot::from_raw(&state(vec![vec![], page.collect()]));
    Draft::new(snapshot, GridSpec::default())
}

#[test]
fn what_would_come_back_to_its_place_goes_further() {
    let wide = || Picked::Item {
        id: ItemId::new("widget:M"),
    };
    let goes = |names, picked, by| {
        let mut draft = screen_of(names);
        draft.apply(&nudge(picked, by)).unwrap();
        let drawn = draw(draft.layout()).replace("widget:", "");
        drawn.trim_start_matches(" | ").to_owned()
    };

    // The iPhone would put the same app back in the gap before the widget.
    let (before, after) = ("a b c d e f g h M i j", "a b c d e f g i M h j");
    assert_eq!(goes(before, item("h"), 1), after);
    // A widget only starts at every other row, and the gap before it is not left empty.
    let (above, below) = ("M a b c d e f g h i", "a b c d e f g h M i");
    assert_eq!(goes(above, wide(), 1), below);
    assert_eq!(goes(above, wide(), 4), below);
    assert_eq!(goes(below, wide(), -1), above);
}

/// A dock and screens with this many apps, called `d0`, `a0`, `b0` and so on.
/// Up and down ask for a row, and a widget is one thing that takes many places.
#[test]
fn a_row_up_or_down_counts_the_places_that_a_widget_takes() {
    let goes = |names, picked, by| {
        let mut draft = screen_of(names);
        draft.apply(&nudge(picked, by)).unwrap();
        let drawn = draw(draft.layout()).replace("widget:", "");
        drawn.trim_start_matches(" | ").to_owned()
    };
    let wide = Picked::Item {
        id: ItemId::new("widget:M"),
    };

    // `c` is right below `a`, and the large widget is right below the wide one.
    assert_eq!(goes("S a b c d", item("c"), -4), "S c a b d");
    assert_eq!(goes("M L", wide, 4), "L M");
}

fn full_of<const N: usize>(counts: [(&str, usize); N]) -> Draft {
    let apps = counts.map(|(prefix, count)| -> Vec<Value> {
        let name = |number| format!("{prefix}{number}");
        (0..count).map(|n| app(&name(n), "App")).collect()
    });
    let snapshot = Snapshot::from_raw(&state(apps.into()));
    Draft::new(snapshot, GridSpec::default())
}

#[test]
fn a_change_that_would_not_fit_is_refused() {
    let mut draft = full_of([("d", 4), ("a", 24), ("b", 1)]);
    let mut refuse = |edit: Edit| draft.apply(&edit).unwrap_err().code();
    let screen = Place::Screen {
        screen: 0,
        index: 0,
    };
    let dock = Place::Dock { index: 0 };
    let without_name = Edit::CreateFolder {
        name: " ".into(),
        items: items(&["a0"]),
    };

    let codes = [
        refuse(move_to(vec![item("b0")], screen)),
        refuse(move_to(vec![item("b0")], dock)),
        refuse(without_name),
    ];

    let expected = [
        "edit.screenTooFull",
        "edit.dockTooFull",
        "edit.folderWithoutName",
    ];
    assert_eq!(codes, expected);
    assert!(!draft.is_changed() && !draft.can_undo());
}

#[test]
fn what_does_not_fit_can_go_to_the_next_screen_with_room() {
    let mut draft = full_of([("d", 1), ("a", 24), ("b", 24), ("c", 1)]);
    let original = draft.layout().clone();
    let screen = Place::Screen {
        screen: 0,
        index: 0,
    };

    draft
        .apply_making_room(&move_to(vec![item("d0")], screen), "Pasta")
        .unwrap();

    assert_eq!(draft.problems(), []);
    let pages = &draft.layout().pages;
    let sizes: Vec<usize> = pages.iter().map(Vec::len).collect();
    assert_eq!(sizes, [24, 24, 2]);
    assert_eq!(pages[0][0], Entry::item(ItemId::new("app:d0")));
    assert_eq!(pages[1], original.pages[1]);
    assert_eq!(pages[2][1], Entry::item(ItemId::new("app:a23")));
    assert!(draft.undo());
    assert_eq!(*draft.layout(), original);
}

#[test]
fn what_was_picked_stays_on_the_screen_that_was_asked_for() {
    let mut draft = full_of([("d", 1), ("a", 24), ("b", 24), ("c", 1)]);
    let screen = Place::Screen {
        screen: 0,
        index: 9999,
    };

    draft
        .apply_making_room(&move_to(vec![item("b0"), item("b1")], screen), "Pasta")
        .unwrap();

    let place_of = |name: &str| {
        let entry = Entry::item(ItemId::new(format!("app:{name}")));
        let mut pages = draft.layout().pages.iter();
        pages.position(|page| page.contains(&entry))
    };
    assert_eq!((place_of("b0"), place_of("b1")), (Some(0), Some(0)));
    // The last ones of the screen made room.
    assert_eq!(
        (place_of("a21"), place_of("a22"), place_of("a23")),
        (Some(0), Some(1), Some(1))
    );
    assert_eq!(draft.problems(), []);
}

/// "Move to screen 1" asks for the end of the screen, and a step back from the next one does too.
#[test]
fn what_was_moved_to_the_end_of_a_full_screen_stays_there() {
    let end = Place::Screen {
        screen: 0,
        index: usize::MAX,
    };
    for edit in [move_to(vec![item("b0")], end), nudge(item("b0"), -1)] {
        let mut draft = full_of([("d", 1), ("a", 24), ("b", 2)]);
        draft.apply(&edit).unwrap_err();

        draft.apply_making_room(&edit, "Pasta").unwrap();

        let moved = Entry::item(ItemId::new("app:b0"));
        assert!(draft.layout().pages[0].contains(&moved), "{edit:?}");
    }
}

#[test]
fn a_widget_moved_to_a_full_screen_stays_there() {
    let full = (0..24).map(|n| app(&format!("x{n}"), "x")).collect();
    let mut other = vec![app("a", "a"), app("b", "b")];
    other.push(widget("W", "r", "R", "medium"));
    let read = state(vec![vec![], full, other]);
    let mut draft = Draft::new(Snapshot::from_raw(&read), GridSpec::default());
    let to = |id: &str, screen, index| {
        let id = ItemId::new(id);
        move_to(vec![Picked::Item { id }], Place::Screen { screen, index })
    };
    draft.apply(&to("app:b", 1, 0)).unwrap();
    let earlier = draft.layout().clone();

    let edit = to("widget:W", 0, 9999);
    draft.apply_making_room(&edit, "Pasta").unwrap();

    // Without a change, going back would take away the earlier one.
    assert_ne!(*draft.layout(), earlier);
    let widget = Entry::item(ItemId::new("widget:W"));
    assert!(draft.layout().pages[0].contains(&widget));
}

#[test]
fn what_was_moved_to_a_full_dock_stays_there() {
    let mut draft = full_of([("d", 4), ("a", 3)]);
    let edit = move_to(vec![item("a1")], Place::Dock { index: 4 });

    draft.apply_making_room(&edit, "Pasta").unwrap();

    let expected = "d0 d1 d2 a1 | a0 a2 d3";
    assert_eq!(draw(draft.layout()), expected);
}

#[test]
fn a_widget_of_unknown_size_does_not_leave_its_screen_to_make_room() {
    let page = vec![
        app("a0", "A"),
        widget("W", "a", "kind", "huge"),
        app("a1", "A"),
    ];
    let read = state(vec![vec![], page, vec![app("b0", "B")]]);
    let mut draft = Draft::new(Snapshot::from_raw(&read), GridSpec::default());
    let to = Place::Screen {
        screen: 0,
        index: 1,
    };

    let edit = move_to(vec![item("a0")], to);
    draft.apply_making_room(&edit, "Pasta").unwrap();

    assert_eq!(draw(draft.layout()), " | widget:W a1 | b0 a0");
}

#[test]
fn an_app_makes_room_for_another_and_the_widget_stays() {
    let mut first: Vec<_> = (0..16).map(|n| app(&format!("a{n}"), "A")).collect();
    first.push(widget("W", "a", "kind", "medium"));
    let read = state(vec![vec![], first, vec![app("b0", "B"), app("b1", "B")]]);
    let mut draft = Draft::new(Snapshot::from_raw(&read), GridSpec::default());
    let start = Place::Screen {
        screen: 0,
        index: 0,
    };

    let edit = move_to(vec![item("b0")], start);
    draft.apply_making_room(&edit, "Pasta").unwrap();

    let first = &draft.layout().pages[0];
    assert_eq!(first.len(), 17);
    assert!(first.contains(&Entry::item(ItemId::new("widget:W"))));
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

/// A small widget with an app beside it, and then a wide widget and another app.
fn with_a_gap() -> Draft {
    let widgets = [("S", "small"), ("M", "medium")];
    let [small, medium] = widgets.map(|(id, size)| widget(id, "a", "kind", size));
    let page = vec![small, app("a", "App"), medium, app("b", "App")];
    let snapshot = Snapshot::from_raw(&state(vec![vec![app("d", "App")], page]));
    Draft::new(snapshot, GridSpec::default())
}

#[test]
fn a_draft_lists_each_screen_as_the_iphone_will() {
    let mut draft = with_a_gap();

    // The place of `b` on the list says that it comes after the wide widget, but it fits before.
    assert_eq!(draw(draft.layout()), "d | widget:S a b widget:M");
    assert!(!draft.is_changed());

    let to = Place::Screen {
        screen: 0,
        index: 9,
    };
    draft.apply(&move_to(vec![item("d")], to)).unwrap();
    assert_eq!(draw(draft.layout()), " | widget:S a b d widget:M");
    assert!(draft.is_changed());
}

#[test]
fn a_change_that_moves_nothing_on_the_screen_is_not_a_step() {
    let mut draft = with_a_gap();
    let to = Place::Screen {
        screen: 0,
        index: 9,
    };

    draft.apply(&move_to(vec![item("b")], to)).unwrap();

    assert!(!draft.is_changed() && !draft.can_undo());
}

/// Four apps, a row of empty places and a wide widget, as if the person had moved it down by hand.
fn with_an_empty_row() -> Draft {
    let mut page = ["a", "b", "c", "d"].map(|name| app(name, name)).to_vec();
    page.push(widget("M", "a", "kind", "medium"));
    let snapshot = Snapshot::from_raw(&state(vec![vec![], page]));
    Draft::new(snapshot, GridSpec::default())
}

#[test]
fn closing_the_empty_places_is_a_change_when_the_person_asks_for_it() {
    let mut draft = with_an_empty_row();
    let closed = draft.layout().clone();
    assert_eq!(draw(&closed), " | widget:M a b c d");
    assert!(!draft.is_changed());

    draft.ask_for(&closed).unwrap();
    assert!(draft.is_changed());
    assert!(!draft.is_on_the_iphone(&closed));
    assert!(draft.undo() && !draft.is_changed());
    assert!(draft.redo() && draft.is_changed());

    // Any other way to the same layout is about the order, and there is nothing to change in it.
    assert!(draft.closes_gaps());
    draft.replace(&closed).unwrap();
    assert!(!draft.is_changed() && !draft.closes_gaps());
}

#[test]
fn asking_for_what_the_iphone_already_shows_is_not_a_change() {
    let mut draft = with_an_empty_row();
    let now = draft.snapshot().layout().clone();
    assert!(draft.is_on_the_iphone(&now));

    draft.ask_for(&now).unwrap();

    assert!(!draft.is_changed());
}

#[test]
fn a_screen_with_a_widget_of_an_unknown_size_keeps_its_order() {
    let widgets = [("S", "small"), ("N", "new"), ("M", "medium")];
    let [small, new, medium] = widgets.map(|(id, size)| widget(id, "a", "kind", size));
    let page = vec![small, new, medium, app("a", "App"), app("b", "App")];
    let snapshot = Snapshot::from_raw(&state(vec![vec![], page]));
    let mut draft = Draft::new(snapshot, GridSpec::default());

    assert_eq!(draw(draft.layout()), " | widget:S widget:N widget:M a b");
    let dock = Place::Dock { index: 0 };
    draft.apply(&move_to(vec![item("a")], dock)).unwrap();
    assert_eq!(draw(draft.layout()), "a | widget:S widget:N widget:M b");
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
        2 => (proptest::sample::select(APPS), -4..5).prop_map(|(name, by)| nudge(item(name), by)),
    ]
}

/// Some screens with apps and widgets of every size.
fn any_screens() -> impl Strategy<Value = Draft> {
    let thing = prop_oneof![
        4 => Just(""),
        2 => Just("small"),
        1 => Just("medium"),
        1 => Just("large"),
    ];
    let screens = proptest::collection::vec(proptest::collection::vec(thing, 1..9), 2..4);
    screens.prop_filter_map("it does not fit", |screens| {
        let mut count = 0;
        let mut thing = |size: &str| {
            count += 1;
            let name = format!("n{count}");
            match size {
                "" => app(&name, "App"),
                size => widget(&name, "a", "kind", size),
            }
        };
        let mut lists = vec![vec![]];
        for sizes in &screens {
            lists.push(sizes.iter().map(|size| thing(size)).collect());
        }
        let draft = Draft::new(Snapshot::from_raw(&state(lists)), GridSpec::default());
        draft.problems().is_empty().then_some(draft)
    })
}

/// The screen where an item is, and its position there.
fn place_of(draft: &Draft, id: &ItemId) -> (usize, usize) {
    let screens = draft.layout().pages.iter().enumerate();
    let mut places = screens.filter_map(|(screen, page)| {
        let is_there = |entry: &Entry| entry.item_ids().any(|item| item == id);
        Some((screen, page.iter().position(is_there)?))
    });
    places.next().unwrap()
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
        }
    }

    /// Nobody can get anything stuck by holding the key.
    #[test]
    fn one_place_at_a_time_everything_gets_to_the_last_screen(
        mut draft in any_screens(), which in any::<proptest::sample::Index>(),
    ) {
        let first = draft.layout().pages[0].iter().flat_map(Entry::item_ids);
        let id = which.get(&first.cloned().collect::<Vec<_>>()).clone();
        let mut place = place_of(&draft, &id);
        loop {
            let before = draft.layout().clone();
            let on = nudge(Picked::Item { id: id.clone() }, 1);
            if let Err(error) = draft.apply(&on) {
                // The next screen has no room for it, which the person is told.
                prop_assert!(matches!(error, EditError::DoesNotFit(_)));
                break;
            }
            if *draft.layout() == before {
                prop_assert_eq!(place.0, draft.layout().pages.len() - 1);
                break;
            }
            let next = place_of(&draft, &id);
            // A screen that becomes empty goes away, and the others count one less.
            let gone = before.pages.len() - draft.layout().pages.len();
            prop_assert!((next.0 + gone, next.1) > place, "from {place:?} to {next:?}");
            place = next;
        }
    }

    #[test]
    fn no_sequence_of_changes_leaves_a_draft_that_does_not_fit(
        edits in proptest::collection::vec((any_edit(), any::<bool>()), 1..30)
    ) {
        let grid = GridSpec { columns: 2, rows: 3, dock_capacity: 2, ..GridSpec::default() };
        let mut draft = Draft::new(small(), grid);
        for (edit, make_room) in &edits {
            // A refused change leaves the draft as it was, which is checked too.
            drop(if *make_room {
                draft.apply_making_room(edit, "Pasta")
            } else {
                draft.apply(edit)
            });
            prop_assert_eq!(draft.problems(), []);
            prop_assert!(draft.snapshot().check_items(draft.layout()).is_ok());
            let listed = as_listed(draft.layout(), draft.snapshot(), draft.grid());
            prop_assert_eq!(draft.layout(), &listed);
        }
    }
}

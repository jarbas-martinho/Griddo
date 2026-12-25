//! Layouts that travel between two reads, and what changed on the way.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, chosen_as, folder, sample, stack, state, text, widget};
use griddo_core::{
    carry::carry_over,
    compare::{Change, Spot, changes, outcome},
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, Folder, FolderId, Layout},
    snapshot::Snapshot,
};
use plist::Value;
use pretty_assertions::assert_eq;
use proptest::prelude::*;

fn id(name: &str) -> ItemId {
    ItemId::new(name)
}

fn entry(name: &str) -> Entry {
    Entry::item(id(name))
}

fn restore(backup: &Snapshot, now: &Snapshot) -> griddo_core::carry::Carried {
    let (layout, grid) = (backup.layout(), GridSpec::default());
    carry_over(layout, backup, layout, now, &grid, "Pasta").unwrap()
}

#[test]
fn restoring_a_backup_with_nothing_removed_gives_the_same_layout() {
    let backup = Snapshot::from_raw(&sample());
    let mut shuffled = backup.layout().clone();
    shuffled.pages.reverse();
    let now = Snapshot::from_raw(&backup.compose(&shuffled).unwrap());

    let restored = restore(&backup, &now);

    assert_eq!(restored.layout, *backup.layout());
    assert_eq!(restored.gone, []);
    assert_eq!(restored.added, []);
}

#[test]
fn leaves_out_what_was_removed_and_adds_what_is_new_at_the_end() {
    let backup = Snapshot::from_raw(&state(vec![
        vec![app("dock", "Dock")],
        vec![app("removed", "Removido"), app("a", "A")],
        vec![folder("Pasta", vec![vec![app("also.removed", "Também")]])],
        vec![app("b", "B")],
    ]));
    let now = Snapshot::from_raw(&state(vec![
        vec![app("b", "B")],
        vec![app("new", "Novo"), app("a", "A"), app("dock", "Dock")],
    ]));

    let restored = restore(&backup, &now);

    assert_eq!(
        restored.layout,
        Layout {
            dock: vec![entry("app:dock")],
            pages: vec![vec![entry("app:a")], vec![entry("app:b"), entry("app:new")]],
        }
    );
    assert_eq!(restored.gone, [id("app:removed"), id("app:also.removed")]);
    assert_eq!(restored.added, [id("app:new")]);
}

#[test]
fn a_widget_with_a_new_id_is_still_the_same_widget() {
    let screens = |one: &str, two: &str| {
        Snapshot::from_raw(&state(vec![
            vec![],
            vec![widget(one, "com.a", "clock", "small"), app("a", "A")],
            vec![widget(two, "com.a", "clock", "small")],
        ]))
    };
    let backup = screens("old-1", "old-2");
    let now = screens("new-1", "new-2");

    let restored = restore(&backup, &now);

    assert_eq!(restored.layout, *now.layout());
    assert_eq!(restored.gone, []);
    assert_eq!(outcome(backup.layout(), &backup, &now).differences, []);
}

#[test]
fn equal_widgets_with_new_ids_are_told_apart_by_what_was_chosen_in_them() {
    let read = |widgets: [(&str, &str); 2]| {
        let page = |(id, choice)| {
            let widget = widget(id, "com.example.tempo", "Cidade", "small");
            vec![chosen_as(widget, choice)]
        };
        let [first, second] = widgets.map(page);
        Snapshot::from_raw(&state(vec![vec![], first, second]))
    };
    let backup = read([("A", "one"), ("B", "other")]);
    let now = read([("C", "other"), ("D", "one")]);

    let restored = restore(&backup, &now);

    let expected = [vec![entry("widget:D")], vec![entry("widget:C")]];
    assert_eq!(restored.layout.pages, expected);
}

#[test]
fn going_back_only_moves_the_one_of_two_equal_widgets_that_had_moved() {
    let twin = |id| widget(id, "com.a", "clock", "small");
    let backup = Snapshot::from_raw(&state(vec![
        vec![],
        vec![twin("old 1"), app("a", "A")],
        vec![twin("old 2"), app("b", "B")],
        vec![app("c", "C")],
    ]));
    let now = Snapshot::from_raw(&state(vec![
        vec![],
        vec![app("a", "A")],
        vec![twin("new 2"), app("b", "B")],
        vec![twin("new 1"), app("c", "C")],
    ]));

    let restored = restore(&backup, &now);

    let first = &restored.layout.pages[0];
    assert_eq!(*first, [entry("widget:new 1"), entry("app:a")]);
    assert_eq!(restored.layout.pages[1], now.layout().pages[1]);
}

#[test]
fn a_widget_put_on_the_iphone_meanwhile_stays_on_its_screen() {
    let apps = |letter: &str| -> Vec<Value> {
        let names = (0..4).map(|n| format!("{letter}{n}"));
        names.map(|name| app(&name, letter)).collect()
    };
    let before = Snapshot::from_raw(&state(vec![vec![], apps("a"), apps("b"), apps("c")]));
    let first = [vec![widget("W", "r", "R", "medium")], apps("a")].concat();
    let now = Snapshot::from_raw(&state(vec![vec![], first, apps("b"), apps("c")]));
    let mut draft = before.layout().clone();
    draft.pages[1].reverse();

    let grid = GridSpec::default();
    let carried = carry_over(&draft, &before, before.layout(), &now, &grid, "Pasta").unwrap();

    assert!(carried.layout.pages[0].contains(&entry("widget:W")));
    assert_eq!(carried.added, [id("widget:W")]);
}

#[test]
fn a_stack_that_came_down_to_one_widget_is_still_where_the_draft_has_it() {
    let read = |widget| {
        let first = vec![widget, app("a", "A")];
        Snapshot::from_raw(&state(vec![vec![], first, vec![app("b", "B")]]))
    };
    let before = read(stack("W", "medium", &[("c", "clock"), ("d", "date")]));
    // Measured on an iPhone: the widget that is left takes the identifier of the stack.
    let now = read(widget("W", "d", "date", "medium"));
    let mut draft = before.layout().clone();
    let moved = draft.pages[0].remove(0);
    draft.pages[1].insert(0, moved);

    let grid = GridSpec::default();
    let carried = carry_over(&draft, &before, before.layout(), &now, &grid, "Pasta").unwrap();

    let last = vec![entry("widget:W"), entry("app:b")];
    assert_eq!(carried.layout.pages, [vec![entry("app:a")], last]);
    assert_eq!(carried.added, []);
    // The widget that left does not come back.
    assert_eq!(carried.gone, [id("widget:W")]);
}

#[test]
fn a_widget_that_no_longer_exists_is_reported_and_not_created() {
    let backup = Snapshot::from_raw(&state(vec![
        vec![],
        vec![widget("W", "com.a", "clock", "small"), app("a", "A")],
    ]));
    let now = Snapshot::from_raw(&state(vec![vec![], vec![app("a", "A")]]));

    let restored = restore(&backup, &now);

    assert_eq!(restored.gone, [id("widget:W")]);
    assert_eq!(restored.layout, *now.layout());
}

/// A folder as the iPhones that give them an identifier send it.
fn folder_with_id(id: &str, name: &str, apps: &[&str]) -> plist::Value {
    let apps = apps.iter().map(|name| app(name, name)).collect();
    let mut folder = folder(name, vec![apps]);
    let fields = folder.as_dictionary_mut().unwrap();
    fields.insert("displayIdentifier".into(), text(id));
    folder
}

fn folder_ids(layout: &Layout) -> Vec<&str> {
    let folders = layout.folders();
    folders.map(|folder| folder.id.as_str()).collect()
}

#[test]
fn a_folder_with_a_new_id_is_still_the_same_folder() {
    let backup = Snapshot::from_raw(&state(vec![
        vec![],
        vec![
            folder_with_id("old-1", "Jogos", &["a", "b", "c"]),
            folder_with_id("old-2", "Jogos", &["d", "e"]),
        ],
    ]));
    let now = Snapshot::from_raw(&state(vec![
        vec![],
        vec![
            folder_with_id("new-1", "Jogos", &["d", "e"]),
            folder_with_id("new-2", "Jogos", &["a", "b", "c"]),
        ],
    ]));

    let restored = restore(&backup, &now).layout;

    assert_eq!(folder_ids(&restored), ["folder:new-2", "folder:new-1"]);
    let at = Spot::Screen { screen: 0 };
    assert_eq!(changes(now.layout(), &restored), [Change::Reordered { at }]);
}

#[test]
fn a_folder_that_kept_only_its_name_is_still_the_same_folder() {
    let backup = Snapshot::from_raw(&state(vec![
        vec![],
        vec![folder_with_id("old", "Jogos", &["a", "b", "c"])],
    ]));
    let now = Snapshot::from_raw(&state(vec![
        vec![],
        vec![
            app("a", "a"),
            app("b", "b"),
            folder_with_id("new", "Jogos", &["c", "x", "y", "z"]),
        ],
    ]));

    let restored = restore(&backup, &now).layout;

    assert_eq!(folder_ids(&restored), ["folder:new"]);
}

#[test]
fn a_folder_created_in_griddo_is_recognized_after_the_write() {
    let before = Snapshot::from_raw(&state(vec![
        vec![],
        vec![app("a", "A"), app("b", "B"), app("c", "C")],
    ]));
    let asked = Layout {
        dock: Vec::new(),
        pages: vec![vec![
            entry("app:c"),
            Entry::Folder(Folder {
                id: FolderId::new("new:1"),
                name: "Nova".into(),
                pages: vec![vec![id("app:a"), id("app:b")]],
            }),
        ]],
    };
    let after = Snapshot::from_raw(&before.compose(&asked).unwrap());

    let grid = GridSpec::default();
    let carried = carry_over(&asked, &before, &asked, &after, &grid, "Pasta").unwrap();

    assert_eq!(carried.layout, *after.layout());
}

#[test]
fn lists_what_changed() {
    let before = Snapshot::from_raw(&state(vec![
        vec![app("d", "D")],
        vec![app("a", "A"), app("b", "B"), app("c", "C")],
        vec![
            folder("Velha", vec![vec![app("v", "V")]]),
            folder("Fica", vec![vec![app("f", "F"), app("g", "G")]]),
        ],
    ]));
    let after = Layout {
        dock: vec![entry("app:v"), entry("app:d")],
        pages: vec![
            vec![entry("app:c"), entry("app:b")],
            vec![Entry::Folder(Folder {
                id: FolderId::new("new:1"),
                name: "Nova".into(),
                pages: vec![vec![id("app:a")]],
            })],
            vec![Entry::Folder(Folder {
                id: FolderId::new("folder:Fica"),
                name: "Outro nome".into(),
                pages: vec![vec![id("app:g"), id("app:f")]],
            })],
        ],
    };
    let nova = Spot::Folder {
        folder: FolderId::new("new:1"),
        name: "Nova".into(),
    };

    assert_eq!(
        changes(before.layout(), &after),
        [
            Change::ItemMoved {
                item: id("app:v"),
                from: Spot::Folder {
                    folder: FolderId::new("folder:Velha"),
                    name: "Velha".into(),
                },
                to: Spot::Dock,
            },
            Change::FolderCreated {
                folder: FolderId::new("new:1"),
                name: "Nova".into(),
                at: Spot::Screen { screen: 1 },
            },
            Change::ItemMoved {
                item: id("app:a"),
                from: Spot::Screen { screen: 0 },
                to: nova,
            },
            Change::FolderMoved {
                folder: FolderId::new("folder:Fica"),
                name: "Outro nome".into(),
                from: Spot::Screen { screen: 1 },
                to: Spot::Screen { screen: 2 },
            },
            Change::FolderRenamed {
                folder: FolderId::new("folder:Fica"),
                from: "Fica".into(),
                to: "Outro nome".into(),
            },
            Change::FolderRemoved {
                folder: FolderId::new("folder:Velha"),
                name: "Velha".into(),
            },
            Change::Reordered {
                at: Spot::Screen { screen: 0 },
            },
            Change::Reordered {
                at: Spot::Folder {
                    folder: FolderId::new("folder:Fica"),
                    name: "Outro nome".into(),
                },
            },
        ]
    );
}

#[test]
fn recognizes_a_write_that_worked() {
    let before = Snapshot::from_raw(&sample());
    let mut asked = before.layout().clone();
    let moved = asked.pages[0].remove(2);
    asked.pages[2].push(moved);
    asked.pages[2].push(Entry::Folder(Folder {
        id: FolderId::new("new:1"),
        name: "Jogos".into(),
        pages: vec![vec![id("app:com.google.Maps")]],
    }));
    asked.pages[0].retain(|entry| *entry != self::entry("app:com.google.Maps"));
    let after = Snapshot::from_raw(&before.compose(&asked).unwrap());

    assert!(outcome(&asked, &before, &after).is_as_asked());
}

#[test]
fn recognizes_a_write_that_the_iphone_changed() {
    let before = Snapshot::from_raw(&state(vec![
        vec![],
        vec![app("a", "A"), app("b", "B")],
        vec![app("c", "C")],
    ]));
    let mut asked = before.layout().clone();
    asked.pages.reverse();
    let after = Snapshot::from_raw(&state(vec![
        vec![],
        vec![app("c", "C"), app("a", "A")],
        vec![app("x", "X")],
    ]));

    let outcome = outcome(&asked, &before, &after);

    assert_eq!(outcome.missing, [id("app:b")]);
    assert_eq!(outcome.unexpected, []);
    assert_eq!(outcome.came_back, [id("app:x")]);
    assert_eq!(
        outcome.differences,
        [Change::ItemMoved {
            item: id("app:a"),
            from: Spot::Screen { screen: 1 },
            to: Spot::Screen { screen: 0 },
        }]
    );
}

/// Any arrangement of six apps in the dock, two screens and two folders.
fn any_layout() -> impl Strategy<Value = Layout> {
    let names = ["a", "b", "c", "d", "e", "f"];
    let order = Just(names.to_vec()).prop_shuffle();
    let spots = proptest::collection::vec(0..7_usize, names.len());
    (order, spots, any::<bool>()).prop_map(|(names, spots, folders_together)| {
        let mut lists: Vec<Vec<ItemId>> = vec![Vec::new(); 7];
        for (name, spot) in names.into_iter().zip(spots) {
            lists[spot].push(id(name));
        }
        let mut lists = lists.into_iter();
        let mut next = || lists.next().unwrap_or_default();
        let [dock, one, two] = [next(), next(), next()];
        let mut folder = |name: &str| {
            Entry::Folder(Folder {
                id: FolderId::new(name),
                name: name.into(),
                pages: vec![next(), next()],
            })
        };
        let folders = [folder("um"), folder("dois")];
        let entries = |ids: Vec<ItemId>| ids.into_iter().map(Entry::item).collect::<Vec<_>>();
        let mut pages = vec![entries(one), entries(two)];
        let [first, second] = folders;
        pages[0].push(first);
        pages[usize::from(!folders_together)].push(second);
        Layout {
            dock: entries(dock),
            pages,
        }
        .normalized()
    })
}

proptest! {
    #[test]
    fn only_equal_layouts_have_no_changes(one in any_layout(), other in any_layout()) {
        prop_assert_eq!(changes(&one, &one), vec![]);
        prop_assert_eq!(changes(&one, &other).is_empty(), one == other);
    }
}

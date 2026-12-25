//! What the iPhone would refuse.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, folder, state, widget};
use griddo_core::{
    check::{Problem, problems},
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, Folder, FolderId, Layout},
    snapshot::Snapshot,
};
use plist::Value;
use pretty_assertions::assert_eq;

fn apps(prefix: &str, count: usize) -> Vec<Value> {
    (0..count)
        .map(|n| app(&format!("com.{prefix}.app{n}"), &format!("{prefix} {n}")))
        .collect()
}

fn check(snapshot: &Snapshot, layout: &Layout) -> Vec<Problem> {
    problems(snapshot, layout, &GridSpec::default())
}

fn id(name: &str) -> ItemId {
    ItemId::new(name)
}

#[test]
fn what_came_from_the_iphone_has_no_problems() {
    let snapshot = Snapshot::from_raw(&common::sample());

    assert_eq!(check(&snapshot, snapshot.layout()), []);
}

#[test]
fn a_full_dock_takes_no_more() {
    let snapshot = Snapshot::from_raw(&state(vec![apps("dock", 4), apps("page", 2)]));
    let mut layout = snapshot.layout().clone();
    let moved = layout.pages[0].remove(0);
    layout.dock.push(moved);

    assert_eq!(
        check(&snapshot, &layout),
        [Problem::DockTooFull {
            count: 5,
            capacity: 4
        }]
    );
}

#[test]
fn widgets_stay_out_of_the_dock_and_of_folders() {
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![],
        vec![
            widget("A", "com.a", "w", "small"),
            widget("B", "com.b", "w", "small"),
            folder("Pasta", vec![apps("in", 2)]),
        ],
    ]));
    let mut layout = snapshot.layout().clone();
    let first = layout.pages[0].remove(0);
    layout.dock.push(first);
    layout.pages[0].remove(0);
    if let Entry::Folder(folder) = &mut layout.pages[0][0] {
        folder.pages[0].push(id("widget:B"));
    }

    assert_eq!(
        check(&snapshot, &layout),
        [
            Problem::WidgetInDock {
                item: id("widget:A")
            },
            Problem::WidgetInFolder {
                folder: FolderId::new("folder:Pasta"),
                item: id("widget:B")
            },
        ]
    );
}

#[test]
fn a_screen_with_too_much_on_it_is_reported_with_its_number() {
    let snapshot = Snapshot::from_raw(&state(vec![vec![], apps("one", 24), apps("two", 3)]));
    let mut layout = snapshot.layout().clone();
    let moved = layout.pages[1].remove(0);
    layout.pages[0].push(moved);

    assert_eq!(
        check(&snapshot, &layout),
        [Problem::ScreenTooFull {
            screen: 0,
            slots: 25,
            capacity: 24
        }]
    );
}

#[test]
fn a_widget_needs_its_places_together() {
    let [large, small] = ["large", "small"].map(|size| widget(size, "com.a", "w", size));
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![],
        vec![large, app("com.one", "One")],
        vec![small, app("com.two", "Two")],
    ]));
    let mut layout = snapshot.layout().clone();
    let [one, small] = [layout.pages[0].remove(1), layout.pages[1].remove(0)];
    layout.pages[0].push(small);
    layout.pages[1].push(one);
    // The large widget leaves four places on such a screen, all of them on the last row.
    let grid = GridSpec {
        rows: 5,
        ..GridSpec::default()
    };

    assert_eq!(
        problems(&snapshot, &layout, &grid),
        [Problem::ScreenDoesNotFit {
            screen: 0,
            items: vec![id("widget:small")]
        }]
    );
}

#[test]
fn a_screen_with_a_widget_of_unknown_size_can_only_lose_items() {
    let mut first = vec![widget("New", "com.a", "w", "gigantic")];
    first.extend(apps("one", 2));
    let snapshot = Snapshot::from_raw(&state(vec![vec![], first, apps("two", 1)]));
    let mut less = snapshot.layout().clone();
    let moved = less.pages[0].remove(1);
    less.pages[1].push(moved);
    let mut more = snapshot.layout().clone();
    let moved = more.pages.pop().unwrap().remove(0);
    more.pages[0].push(moved);

    assert_eq!(check(&snapshot, &less), []);
    assert_eq!(
        check(&snapshot, &more),
        [Problem::UnknownSize {
            screen: 0,
            item: id("widget:New")
        }]
    );
}

#[test]
fn a_screen_the_iphone_already_showed_is_accepted_even_beyond_the_limits() {
    // An iPhone with other limits than the defaults, or one that did not report them.
    let snapshot = Snapshot::from_raw(&state(vec![apps("dock", 6), apps("one", 30)]));
    let mut layout = snapshot.layout().clone();

    assert_eq!(check(&snapshot, &layout), []);

    layout.pages[0].remove(3);
    layout.dock.remove(0);
    assert_eq!(check(&snapshot, &layout), []);
}

#[test]
fn folders_have_limits_of_their_own() {
    let snapshot = Snapshot::from_raw(&state(vec![vec![], apps("one", 12)]));
    let items: Vec<ItemId> = snapshot.layout().item_ids().cloned().collect();
    let grid = GridSpec {
        folder_max_pages: 1,
        ..GridSpec::default()
    };
    let layout = Layout {
        dock: vec![],
        pages: vec![vec![Entry::Folder(Folder {
            id: FolderId::new("new:1"),
            name: "  ".into(),
            pages: vec![items[..10].to_vec(), items[10..].to_vec()],
        })]],
    };

    let folder = FolderId::new("new:1");
    assert_eq!(
        problems(&snapshot, &layout, &grid),
        [
            Problem::FolderWithoutName {
                folder: folder.clone()
            },
            Problem::TooManyFolderPages {
                folder: folder.clone(),
                count: 2,
                capacity: 1
            },
            Problem::FolderPageTooFull {
                folder,
                page: 0,
                count: 10,
                capacity: 9
            },
        ]
    );
}

#[test]
fn there_is_a_limit_of_screens() {
    let snapshot = Snapshot::from_raw(&state(vec![vec![], apps("one", 3)]));
    let layout = Layout {
        dock: vec![],
        pages: snapshot
            .layout()
            .item_ids()
            .map(|id| vec![Entry::item(id.clone())])
            .collect(),
    };
    let grid = GridSpec {
        max_pages: 2,
        ..GridSpec::default()
    };

    assert_eq!(
        problems(&snapshot, &layout, &grid),
        [Problem::TooManyScreens {
            count: 3,
            capacity: 2
        }]
    );
}

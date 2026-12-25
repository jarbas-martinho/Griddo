//! Changing the layout before anything goes to the iPhone.

#![allow(clippy::unwrap_used)]

mod common;

use common::{Desk, app, move_to_last_screen, screens_of};
use griddo_core::{
    edit::{Edit, Picked, Place},
    grid::{Cell, Span},
    layout::{Entry, FolderId},
    organize::{OrganizeOptions, Wishes},
    topics::Language,
};
use griddo_service::Settings;
use pretty_assertions::assert_eq;

const WAZE: &str = "com.waze.iphone";

#[tokio::test]
async fn each_change_can_be_undone_and_redone() {
    let desk = Desk::new();
    let home = desk.connect().await;

    let edit = move_to_last_screen(&home, WAZE);
    let changed = desk.service.edit(edit, false).await.unwrap();
    let undone = desk.service.undo().await.unwrap();
    let redone = desk.service.redo().await.unwrap();

    assert_eq!(screens_of(&changed.layout, WAZE), [4]);
    assert!(changed.changed && changed.can_undo && !changed.can_redo);
    assert_eq!(undone.layout, home.draft.layout);
    assert!(!undone.changed && !undone.can_undo && undone.can_redo);
    assert_eq!(redone, changed);
}

#[tokio::test]
async fn starting_over_can_be_undone_too() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    let changed = desk.service.edit(edit, false).await.unwrap();

    let reset = desk.service.reset().await.unwrap();
    let undone = desk.service.undo().await.unwrap();

    assert_eq!(reset.layout, home.draft.layout);
    assert_eq!(undone.layout, changed.layout);
}

#[tokio::test]
async fn a_refused_change_says_why_and_changes_nothing() {
    let desk = Desk::new();
    let home = desk.connect().await;

    let folder = FolderId::new("folder:Nenhuma");
    let edit = Edit::DissolveFolder { folder };
    let failure = desk.service.edit(edit, false).await;

    assert_eq!(failure.unwrap_err().code, "edit.unknownFolder");
    let refreshed = desk.service.refresh().await.unwrap();
    assert_eq!(refreshed.draft, home.draft);
}

#[tokio::test]
async fn a_change_can_be_seen_before_it_is_made() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    let refused = Edit::Move {
        picked: vec![Picked::Item { id: app(WAZE) }],
        to: Place::Dock { index: 0 },
    };

    let preview = desk.service.preview(edit.clone()).await.unwrap();
    let failure = desk.service.preview(refused).await.unwrap_err();
    let still = desk.service.refresh().await.unwrap();
    let made = desk.service.edit(edit, false).await.unwrap();

    assert_eq!((preview.layout, preview.cells), (made.layout, made.cells));
    assert_eq!(failure.code, "edit.dockTooFull");
    assert_eq!(still.draft, home.draft);
}

#[tokio::test]
async fn a_full_screen_takes_one_more_when_the_person_asks_to_make_room() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let to_the_first_screen = |entry: &Entry| match entry {
        Entry::Item { id } if id.as_str().starts_with("app:") => Some(Edit::Move {
            picked: vec![Picked::Item { id: id.clone() }],
            to: Place::Screen {
                screen: 0,
                index: 0,
            },
        }),
        _ => None,
    };
    let elsewhere = home.draft.layout.pages[1..].iter().flatten();
    for edit in elsewhere.filter_map(to_the_first_screen) {
        let Err(refused) = desk.service.edit(edit.clone(), false).await else {
            continue;
        };
        assert_eq!(refused.code, "edit.screenTooFull");
        let made = desk.service.edit(edit, true).await.unwrap();
        assert!(made.changed);
        assert!(desk.service.propose().await.is_ok());
        return;
    }
    panic!("the first screen was never full");
}

#[tokio::test]
async fn says_where_each_thing_goes_on_the_screen() {
    let desk = Desk::new();

    let home = desk.connect().await;

    let first = &home.draft.cells[0];
    let widget = Span::new(2, 2);
    let expected = [(0, 0, widget), (2, 0, widget), (0, 2, Span::ICON)];
    let expected = expected.map(|(column, row, span)| Some(Cell { column, row, span }));
    assert_eq!(first[..3], expected);
    let layout = &home.draft.layout;
    for (cells, page) in home.draft.cells.iter().zip(&layout.pages) {
        assert_eq!(cells.len(), page.len());
    }
}

#[tokio::test]
async fn organizes_by_the_rules_in_the_chosen_language() {
    let desk = Desk::new();
    let settings = Settings {
        language: Some(Language::EnUs),
        ..Settings::default()
    };
    desk.service.save_settings(settings).await.unwrap();
    let home = desk.connect().await;

    let wishes = desk.service.guess_wishes().await.unwrap();
    assert!(wishes.dock.contains(&app("net.whatsapp.WhatsApp")));
    let options = OrganizeOptions::default();
    let draft = desk.service.organize(wishes, options).await.unwrap();

    let names: Vec<&str> = draft.layout.folders().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"Games"), "{names:?}");
    assert!(desk.service.propose().await.is_ok());
    let undone = desk.service.undo().await.unwrap();
    assert_eq!(undone.layout, home.draft.layout);
}

#[tokio::test]
async fn organizing_keeps_the_folders_of_the_draft_when_the_person_wants() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let old = home.draft.layout.folders().next().unwrap().clone();
    let rename = Edit::RenameFolder {
        folder: old.id.clone(),
        name: "Só meu".into(),
    };
    desk.service.edit(rename, false).await.unwrap();
    let create = Edit::CreateFolder {
        name: "Passeio".into(),
        items: vec![app(WAZE), app("com.example.xadrezmestre")],
    };
    desk.service.edit(create, false).await.unwrap();

    let options = OrganizeOptions {
        keep_folders: true,
        ..OrganizeOptions::default()
    };
    let draft = desk.service.organize(Wishes::default(), options).await;

    let layout = draft.unwrap().layout;
    let named = |name| layout.folders().find(|folder| folder.name == name).unwrap();
    assert_eq!(named("Só meu").id, old.id);
    let items = named("Passeio").pages.concat();
    assert_eq!(items[..2], [app(WAZE), app("com.example.xadrezmestre")]);
}

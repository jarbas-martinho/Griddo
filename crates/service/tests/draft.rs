//! Changing the layout before anything goes to the iPhone.

#![allow(clippy::unwrap_used)]

mod common;

use common::{Desk, app, move_to_last_screen, screens_of};
use griddo_core::{
    edit::Edit,
    grid::{Cell, Span},
    layout::FolderId,
    organize::OrganizeOptions,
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
    let changed = desk.service.edit(edit).await.unwrap();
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
    let changed = desk.service.edit(edit).await.unwrap();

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
    let failure = desk.service.edit(Edit::DissolveFolder { folder }).await;

    assert_eq!(failure.unwrap_err().code, "edit.unknownFolder");
    let refreshed = desk.service.refresh().await.unwrap();
    assert_eq!(refreshed.draft, home.draft);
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
    assert_eq!(draft.problems, []);
    let undone = desk.service.undo().await.unwrap();
    assert_eq!(undone.layout, home.draft.layout);
}

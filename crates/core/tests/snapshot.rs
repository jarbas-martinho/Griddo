//! Reading the home screen and building it back.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, dict, folder, sample, stack, state, text, web_clip, widget};
use griddo_core::{
    CoreError,
    device::InstalledApp,
    item::{GridSize, ItemId, ItemKind},
    layout::{Entry, Folder, FolderId, Layout},
    snapshot::Snapshot,
    topics::Language,
};
use plist::Value;
use pretty_assertions::assert_eq;

fn ids(layout: &Layout) -> Vec<String> {
    layout.item_ids().map(ToString::to_string).collect()
}

#[test]
fn a_widget_has_the_names_of_its_apps() {
    let several = [
        ("com.apple.reminders", "list"),
        ("com.example.notes", "note"),
        ("com.example.Clock", "hour"),
    ];
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![app("com.apple.reminders", "Meus lembretes")],
        vec![
            widget("W-1", "com.apple.mobilecal", "month", "small"),
            stack("W-2", "medium", &several),
        ],
    ]));
    let notes = dict([
        ("CFBundleIdentifier", text("com.example.notes")),
        ("CFBundleDisplayName", text("Bloco")),
    ]);
    let apps = [InstalledApp::from_attributes(notes.as_dictionary().unwrap()).unwrap()];
    let name = |id: &str, language| {
        let item = snapshot.item(&ItemId::new(id)).unwrap();
        snapshot.name_of(item, &apps, language)
    };

    // The calendar is on no screen, and the iPhone does not list the apps that it came with.
    assert_eq!(name("widget:W-1", Language::PtBr), "Calendário");
    assert_eq!(name("widget:W-1", Language::EnUs), "Calendar");
    let several = name("widget:W-2", Language::EnUs);
    assert_eq!(several, "Meus lembretes, Bloco, Clock");
}

#[test]
fn rebuilding_an_untouched_layout_gives_back_the_same_bytes() {
    let raw = sample();
    let snapshot = Snapshot::from_raw(&raw);

    let rebuilt = snapshot.compose(snapshot.layout()).unwrap();

    assert_eq!(rebuilt, raw);
    assert_eq!(
        rebuilt.to_plist_bytes().unwrap(),
        raw.to_plist_bytes().unwrap()
    );
}

#[test]
fn tells_apps_web_clips_widgets_and_stacks_apart() {
    let snapshot = Snapshot::from_raw(&sample());
    let kind = |id: &str| snapshot.item(&ItemId::new(id)).unwrap().kind();

    assert_eq!(kind("app:com.apple.mobilemail"), ItemKind::App);
    assert_eq!(kind("clip:C-1"), ItemKind::WebClip);
    assert_eq!(kind("widget:W-1"), ItemKind::Widget);
    assert_eq!(kind("widget:W-2"), ItemKind::WidgetStack);
}

#[test]
fn only_apps_and_web_clips_have_an_icon_to_ask_for() {
    let snapshot = Snapshot::from_raw(&sample());
    let icon = |id: &str| snapshot.item(&ItemId::new(id)).unwrap().icon_identifier();

    let mail = "com.apple.mobilemail";
    assert_eq!(icon("app:com.apple.mobilemail"), Some(mail));
    assert_eq!(icon("clip:C-1"), Some("C-1"));
    assert_eq!(icon("widget:W-1"), None);
}

#[test]
fn an_offloaded_app_comes_without_a_bundle_id_and_is_still_an_app() {
    let offloaded = dict([
        ("displayIdentifier", text("com.example.notes")),
        ("displayName", text("Notas")),
    ]);

    let snapshot = Snapshot::from_raw(&state(vec![vec![], vec![offloaded]]));

    let id = ItemId::new("app:com.example.notes");
    let item = snapshot.item(&id).unwrap();
    assert_eq!(item.kind(), ItemKind::App);
    assert_eq!(item.bundle_id(), Some("com.example.notes"));
}

#[test]
fn a_widget_with_an_empty_icon_list_is_not_a_folder() {
    let raw = state(vec![
        vec![],
        vec![stack("W", "medium", &[("com.a", "one"), ("com.b", "two")])],
    ]);

    let snapshot = Snapshot::from_raw(&raw);

    assert_eq!(snapshot.layout().folders().count(), 0);
    let item = snapshot.item(&ItemId::new("widget:W")).unwrap();
    assert_eq!(item.size(), &GridSize::Medium);
    assert_eq!(item.owners(), ["com.a", "com.b"]);
}

#[test]
fn a_widget_listed_as_a_single_element_keeps_its_owner() {
    let raw = state(vec![
        vec![],
        vec![stack("W", "small", &[("com.apple.weather", "today")])],
    ]);

    let snapshot = Snapshot::from_raw(&raw);

    let item = snapshot.item(&ItemId::new("widget:W")).unwrap();
    assert_eq!(item.kind(), ItemKind::Widget);
    assert_eq!(item.owners(), ["com.apple.weather"]);
    assert_eq!(item.bundle_id(), None);
}

#[test]
fn unknown_items_are_kept_and_go_back_untouched() {
    let strange = dict([("futureField", text("value")), ("gridSize", text("huge"))]);
    let raw = state(vec![
        vec![],
        vec![strange.clone(), text("just text"), app("com.a", "A")],
    ]);
    let snapshot = Snapshot::from_raw(&raw);

    assert_eq!(snapshot.compose(snapshot.layout()).unwrap(), raw);
    let unknown: Vec<_> = snapshot
        .items()
        .filter(|item| item.kind() == ItemKind::Unknown)
        .collect();
    assert_eq!(unknown.len(), 2);
    assert!(unknown.iter().any(|item| item.raw() == &strange));
}

#[test]
fn identical_widgets_get_different_ids() {
    let twin = || {
        dict([
            ("containerBundleIdentifier", text("com.a")),
            ("elementType", text("widget")),
            ("gridSize", text("small")),
            ("widgetIdentifier", text("w")),
        ])
    };
    let raw = state(vec![vec![], vec![twin(), twin()]]);

    let snapshot = Snapshot::from_raw(&raw);

    let ids = ids(snapshot.layout());
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    assert!(ids[1].ends_with("#2"));
    assert_eq!(snapshot.compose(snapshot.layout()).unwrap(), raw);
}

#[test]
fn ids_do_not_change_when_only_the_icon_date_changes() {
    let mut later = app("com.a", "A");
    let clip = |name| web_clip("", name, "https://example.com");
    later.as_dictionary_mut().unwrap().insert(
        "iconModDate".into(),
        common::modified("2027-01-01T00:00:00Z"),
    );

    let before = Snapshot::from_raw(&state(vec![vec![], vec![app("com.a", "A"), clip("C")]]));
    let after = Snapshot::from_raw(&state(vec![vec![], vec![later, clip("C")]]));

    assert_eq!(ids(before.layout()), ids(after.layout()));
}

#[test]
fn moving_an_app_reuses_the_value_that_came_from_the_iphone() {
    let raw = sample();
    let snapshot = Snapshot::from_raw(&raw);
    let mut layout = snapshot.layout().clone();
    let alone = layout.pages.pop().unwrap().remove(0);
    layout.pages[0].push(alone);

    let rebuilt = snapshot.compose(&layout).unwrap();

    assert_eq!(rebuilt.pages().len(), 2);
    assert_eq!(rebuilt.pages()[0].last(), raw.pages()[2].first());
}

#[test]
fn a_new_folder_has_exactly_the_three_fields_of_a_folder() {
    let raw = state(vec![vec![], vec![app("com.a", "A"), app("com.b", "B")]]);
    let snapshot = Snapshot::from_raw(&raw);
    let layout = Layout {
        dock: vec![],
        pages: vec![vec![Entry::Folder(Folder {
            id: FolderId::new("new:1"),
            name: "Letras".into(),
            pages: vec![vec![ItemId::new("app:com.b"), ItemId::new("app:com.a")]],
        })]],
    };

    let rebuilt = snapshot.compose(&layout).unwrap();

    assert_eq!(
        rebuilt.pages()[0],
        [folder(
            "Letras",
            vec![vec![app("com.b", "B"), app("com.a", "A")]]
        )]
    );
}

#[test]
fn renaming_a_folder_keeps_the_fields_griddo_does_not_know() {
    let mut original = folder("Antigo", vec![vec![app("com.a", "A")]]);
    original
        .as_dictionary_mut()
        .unwrap()
        .insert("futureField".into(), Value::Boolean(true));
    let snapshot = Snapshot::from_raw(&state(vec![vec![], vec![original]]));
    let mut layout = snapshot.layout().clone();
    if let Entry::Folder(folder) = &mut layout.pages[0][0] {
        folder.name = "Novo".into();
    }

    let rebuilt = snapshot.compose(&layout).unwrap();

    let fields = rebuilt.pages()[0][0].as_dictionary().unwrap();
    assert_eq!(fields.get("displayName"), Some(&text("Novo")));
    assert_eq!(fields.get("futureField"), Some(&Value::Boolean(true)));
}

#[test]
fn refuses_a_layout_that_loses_repeats_or_invents_items() {
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![app("com.dock", "Dock")],
        vec![app("com.a", "A"), app("com.b", "B")],
    ]));
    let layout = Layout {
        dock: vec![Entry::item(ItemId::new("app:com.dock"))],
        pages: vec![vec![
            Entry::item(ItemId::new("app:com.a")),
            Entry::item(ItemId::new("app:com.a")),
            Entry::item(ItemId::new("app:com.ghost")),
        ]],
    };

    let error = snapshot.compose(&layout).unwrap_err();

    assert_eq!(
        error,
        CoreError::ItemsDoNotMatch {
            missing: vec![ItemId::new("app:com.b")],
            repeated: vec![ItemId::new("app:com.a")],
            unknown: vec![ItemId::new("app:com.ghost")],
        }
    );
}

#[test]
fn drops_empty_screens_and_folders_when_building() {
    let snapshot = Snapshot::from_raw(&state(vec![vec![], vec![app("com.a", "A")]]));
    let mut layout = snapshot.layout().clone();
    layout.pages.insert(0, vec![]);
    layout.pages.push(vec![Entry::Folder(Folder {
        id: FolderId::new("new:1"),
        name: "Vazia".into(),
        pages: vec![vec![]],
    })]);

    let rebuilt = snapshot.compose(&layout).unwrap();

    assert_eq!(rebuilt.pages(), [vec![app("com.a", "A")]]);
}

#[test]
fn the_signature_of_a_widget_survives_a_new_identifier() {
    let read = |id| {
        let raw = state(vec![vec![], vec![widget(id, "com.a", "w", "small")]]);
        Snapshot::from_raw(&raw)
    };
    let signature = |snapshot: &Snapshot| {
        let item = snapshot.items().next().unwrap();
        item.signature().to_owned()
    };

    assert_eq!(signature(&read("before")), signature(&read("after")));
}

#[test]
fn a_name_that_looks_like_a_numbered_id_does_not_repeat_one() {
    let names = ["Jogos", "Jogos", "Jogos#2"];
    let folders = names.map(|name| folder(name, vec![vec![app(name, name)]]));
    let snapshot = Snapshot::from_raw(&state(vec![vec![], folders.to_vec()]));

    let folders = snapshot.layout().folders();
    let ids: Vec<&str> = folders.map(|folder| folder.id.as_str()).collect();

    assert_eq!(ids, ["folder:Jogos", "folder:Jogos#2", "folder:Jogos#2#2"]);
}

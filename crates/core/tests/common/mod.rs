//! Home screens shaped like the ones an iPhone sends, with made-up content.

#![allow(dead_code, clippy::expect_used)]

use griddo_core::raw::RawIconState;
use plist::{Date, Dictionary, Value};

pub fn dict<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Dictionary(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect::<Dictionary>(),
    )
}

pub fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

pub fn app(bundle_id: &str, name: &str) -> Value {
    dict([
        ("bundleIdentifier", text(bundle_id)),
        ("displayIdentifier", text(bundle_id)),
        ("displayName", text(name)),
        ("iconModDate", modified("2026-11-02T10:20:30Z")),
    ])
}

pub fn web_clip(id: &str, name: &str, url: &str) -> Value {
    dict([
        ("displayIdentifier", text(id)),
        ("displayName", text(name)),
        ("webClipURL", text(url)),
    ])
}

pub fn widget(id: &str, owner: &str, identifier: &str, size: &str) -> Value {
    dict([
        ("containerBundleIdentifier", text(owner)),
        ("displayIdentifier", text(id)),
        ("elementType", text("widget")),
        ("gridSize", text(size)),
        ("iconType", text("custom")),
        ("widgetIdentifier", text(identifier)),
    ])
}

/// The same widget, or stack, after the person chose something in it.
pub fn chosen(widget: Value) -> Value {
    chosen_as(widget, "A city")
}

pub fn chosen_as(widget: Value, choice: &str) -> Value {
    let mut fields = widget.into_dictionary().unwrap();
    fields.insert("userSelectedElementIdentifier".into(), text(choice));
    Value::Dictionary(fields)
}

pub fn stack(id: &str, size: &str, widgets: &[(&str, &str)]) -> Value {
    let elements = widgets
        .iter()
        .map(|(owner, identifier)| {
            dict([
                ("containerBundleIdentifier", text(owner)),
                ("elementType", text("widget")),
                ("widgetIdentifier", text(identifier)),
            ])
        })
        .collect();
    dict([
        ("displayIdentifier", text(id)),
        ("elements", Value::Array(elements)),
        ("gridSize", text(size)),
        ("iconLists", Value::Array(Vec::new())),
        ("iconType", text("custom")),
    ])
}

pub fn folder(name: &str, pages: Vec<Vec<Value>>) -> Value {
    dict([
        ("displayName", text(name)),
        (
            "iconLists",
            Value::Array(pages.into_iter().map(Value::Array).collect()),
        ),
        ("listType", text("folder")),
    ])
}

pub fn modified(date: &str) -> Value {
    Value::Date(Date::from_xml_format(date).expect("valid date"))
}

pub fn state(lists: Vec<Vec<Value>>) -> RawIconState {
    RawIconState::from_value(Value::Array(lists.into_iter().map(Value::Array).collect()))
        .expect("valid home screen")
}

/// A dock, a screen with widgets, a screen with folders and one screen with a single app.
pub fn sample() -> RawIconState {
    state(vec![
        vec![
            app("com.apple.mobilephone", "Telefone"),
            app("com.apple.mobilesafari", "Safari"),
            app("net.whatsapp.WhatsApp", "WhatsApp"),
            app("com.apple.camera", "Câmera"),
        ],
        vec![
            widget("W-1", "com.apple.weather", "com.apple.weather", "small"),
            stack(
                "W-2",
                "small",
                &[
                    ("com.apple.mobilecal", "com.apple.CalendarWidget.UpNext"),
                    ("com.apple.reminders", "com.apple.reminders.widget"),
                ],
            ),
            app("com.apple.mobilemail", "Mail"),
            app("com.google.Maps", "Google Maps"),
            web_clip("C-1", "Intranet", "https://intranet.example.com"),
        ],
        vec![
            folder(
                "Bancos",
                vec![vec![
                    app("com.nu.production", "Nubank"),
                    app("br.com.bb.android", "BB"),
                ]],
            ),
            folder(
                "Jogos",
                vec![
                    (0..9)
                        .map(|n| app(&format!("com.example.game{n}"), &format!("Jogo {n}")))
                        .collect(),
                    vec![app("com.example.game9", "Jogo 9")],
                ],
            ),
            app("com.example.notes", "Notas"),
        ],
        vec![app("com.example.alone", "Sozinho")],
    ])
}

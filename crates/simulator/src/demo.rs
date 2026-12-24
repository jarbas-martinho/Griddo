//! The iPhone of the demonstration mode. Its owner, documents and shops are made up.

use griddo_core::{
    device::{AppSource, DataSizes, DeviceInfo, InstalledApp},
    raw::RawIconState,
};
use plist::{Dictionary, Value};
use serde::Deserialize;

const DATA: &str = include_str!("../data/iphone.json");
const MEGABYTE: u64 = 1_000_000;

#[derive(Deserialize)]
struct File {
    info: DeviceInfo,
    apps: Vec<App>,
    dock: Vec<Place>,
    screens: Vec<Vec<Place>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct App {
    name: String,
    id: String,
    #[serde(default)]
    system: bool,
    #[serde(default)]
    offloaded: bool,
    genre: Option<u32>,
    app_mb: Option<u64>,
    data_mb: Option<u64>,
    last_used_days: Option<u32>,
}

/// Apps are written by name, which is easier to read and to change.
#[derive(Deserialize)]
#[serde(untagged)]
enum Place {
    App(String),
    Folder {
        folder: String,
        pages: Vec<Vec<String>>,
    },
    Widget {
        widget: String,
        of: String,
        kind: String,
    },
    Stack {
        stack: String,
        of: Vec<(String, String)>,
    },
    WebClip {
        clip: String,
        url: String,
    },
}

pub(crate) struct Demo {
    pub(crate) info: DeviceInfo,
    pub(crate) screens: RawIconState,
    pub(crate) apps: Vec<InstalledApp>,
    pub(crate) data_sizes: DataSizes,
    /// Days since each app was last used. `None` means never.
    pub(crate) last_used: Vec<(String, Option<u32>)>,
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
pub(crate) fn load() -> Demo {
    let file: File = serde_json::from_str(DATA).expect("valid demonstration data");
    let id_of = |name: &str| -> String {
        let app = file.apps.iter().find(|app| app.name == name);
        app.expect("an app of the demonstration").id.clone()
    };
    let list = |places: &[Place]| -> Value {
        let values = places.iter().enumerate();
        Value::Array(
            values
                .map(|(index, place)| place.to_value(index, &file.apps, &id_of))
                .collect(),
        )
    };
    let mut lists = vec![list(&file.dock)];
    lists.extend(file.screens.iter().map(|screen| list(screen)));
    let screens = RawIconState::from_value(Value::Array(lists)).expect("valid screens");
    let bytes = |megabytes: Option<u64>| megabytes.map(|megabytes| megabytes * MEGABYTE);
    let of_the_person = || file.apps.iter().filter(|app| !app.system);
    Demo {
        screens,
        apps: file
            .apps
            .iter()
            .map(|app| InstalledApp {
                bundle_id: app.id.clone(),
                name: app.name.clone(),
                version: None,
                source: if app.system {
                    AppSource::System
                } else {
                    AppSource::User
                },
                offloaded: app.offloaded,
                app_bytes: bytes(app.app_mb),
                genres: app.genre.into_iter().collect(),
            })
            .collect(),
        data_sizes: of_the_person()
            .filter_map(|app| Some((app.id.clone(), bytes(app.data_mb)?)))
            .collect(),
        last_used: of_the_person()
            .map(|app| (app.id.clone(), app.last_used_days))
            .collect(),
        info: file.info,
    }
}

impl Place {
    /// The same fields that an iPhone sends for each kind of item.
    fn to_value(&self, index: usize, apps: &[App], id_of: &impl Fn(&str) -> String) -> Value {
        match self {
            Self::App(name) => app_value(name, apps),
            Self::Folder { folder, pages } => dictionary([
                ("displayName", string(folder)),
                ("listType", string("folder")),
                (
                    "iconLists",
                    Value::Array(
                        pages
                            .iter()
                            .map(|page| page.iter().map(|name| app_value(name, apps)).collect())
                            .map(Value::Array)
                            .collect(),
                    ),
                ),
            ]),
            Self::Widget { widget, of, kind } => dictionary([
                ("containerBundleIdentifier", string(&id_of(of))),
                ("displayIdentifier", string(&format!("WIDGET-{kind}"))),
                ("elementType", string("widget")),
                ("gridSize", string(widget)),
                ("iconType", string("custom")),
                ("widgetIdentifier", string(kind)),
            ]),
            Self::Stack { stack, of } => {
                let element = |(owner, kind): &(String, String)| {
                    dictionary([
                        ("containerBundleIdentifier", string(&id_of(owner))),
                        ("elementType", string("widget")),
                        ("widgetIdentifier", string(kind)),
                    ])
                };
                dictionary([
                    ("displayIdentifier", string(&format!("STACK-{index}"))),
                    ("elements", Value::Array(of.iter().map(element).collect())),
                    ("gridSize", string(stack)),
                    ("iconType", string("custom")),
                ])
            }
            Self::WebClip { clip, url } => dictionary([
                ("displayIdentifier", string(&format!("CLIP-{index}"))),
                ("displayName", string(clip)),
                ("webClipURL", string(url)),
            ]),
        }
    }
}

/// Offloaded apps come without a bundle id, as on a real iPhone.
fn app_value(name: &str, apps: &[App]) -> Value {
    let app = apps.iter().find(|app| app.name == name);
    let id = app.map_or(name, |app| &app.id);
    let mut fields = vec![
        ("displayIdentifier", string(id)),
        ("displayName", string(name)),
    ];
    if app.is_some_and(|app| !app.offloaded) {
        fields.push(("bundleIdentifier", string(id)));
    }
    dictionary(fields)
}

fn dictionary<'a>(fields: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
    let fields = fields.into_iter();
    let fields: Dictionary = fields.map(|(key, value)| (key.to_owned(), value)).collect();
    Value::Dictionary(fields)
}

fn string(text: &str) -> Value {
    Value::String(text.to_owned())
}

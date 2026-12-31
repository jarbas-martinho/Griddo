//! The iPhone of the demonstration mode. Its owner, documents and shops are made up.

use std::collections::BTreeMap;

use griddo_core::{
    device::{AppSource, Condition, DataSizes, DeviceInfo, Diagnostics, InstalledApp},
    health::{AppSize, History, Measurement},
    raw::RawIconState,
};
use plist::{Dictionary, Value};
use serde::Deserialize;
use time::{Duration, OffsetDateTime};

const DATA: &str = include_str!("../data/iphone.json");
const MEGABYTE: u64 = 1_000_000;

#[derive(Deserialize)]
struct File {
    info: DeviceInfo,
    condition: Condition,
    diagnostics: Diagnostics,
    before: Before,
    apps: Vec<App>,
    dock: Vec<Place>,
    screens: Vec<Vec<Place>>,
}

/// What the iPhone was like on other days.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    space: Vec<OldSpace>,
    /// What changed since the last of those days, by the name of the app.
    grew: BTreeMap<String, Grew>,
    /// Names of the apps that were not there.
    new: Vec<String>,
    /// Identifiers of the ones that are not here any more.
    removed: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OldSpace {
    days_ago: i64,
    free_mb: u64,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Grew {
    app_mb: i64,
    data_mb: i64,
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
        /// What its owner chose in it.
        #[serde(default)]
        choice: Option<String>,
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

/// The app of Claude, which is among the ones of the demonstration.
pub(crate) const CLAUDE: &str = "com.anthropic.claude";

/// A widget with a name that no other one has, as long as the `name` is new.
pub(crate) fn widget(
    name: &str,
    owner: &str,
    kind: &str,
    size: &str,
    choice: Option<&str>,
) -> Value {
    let choice = choice.map(string);
    let own = [
        ("displayIdentifier", identifier(name)),
        ("gridSize", string(size)),
    ];
    let fields = own
        .into_iter()
        .chain(widget_of(owner, kind))
        .chain(custom());
    dictionary(fields.chain(choice.map(|choice| ("userSelectedElementIdentifier", choice))))
}

pub(crate) struct Demo {
    pub(crate) info: DeviceInfo,
    pub(crate) condition: Condition,
    pub(crate) diagnostics: Option<Diagnostics>,
    pub(crate) screens: RawIconState,
    /// Icons of the apps that are on no screen.
    pub(crate) library: Vec<Value>,
    /// What the person installed. The iPhone does not list what is part of iOS.
    pub(crate) apps: Vec<InstalledApp>,
    pub(crate) data_sizes: DataSizes,
    /// Days since each app was last used. `None` means never.
    pub(crate) last_used: Vec<(String, Option<u32>)>,
    before: Before,
}

impl Demo {
    pub(crate) fn history(&self, now: OffsetDateTime) -> History {
        let ago = |bytes: Option<u64>, grew: i64| {
            bytes.map(|bytes| bytes.saturating_add_signed(-grew * MEGABYTE.cast_signed()))
        };
        let old = self.apps.iter();
        let old = old.filter(|app| !self.before.new.contains(&app.name));
        let mut apps: BTreeMap<String, AppSize> = old
            .map(|app| {
                let none = Grew::default();
                let grew = self.before.grew.get(&app.name).unwrap_or(&none);
                let data = self.data_sizes.get(&app.bundle_id).copied();
                let size = AppSize {
                    app: ago(app.app_bytes, grew.app_mb),
                    data: ago(data, grew.data_mb),
                    offloaded: app.offloaded,
                };
                (app.bundle_id.clone(), size)
            })
            .collect();
        let removed = self.before.removed.iter();
        apps.extend(removed.map(|id| (id.clone(), AppSize::default())));
        let mut history = History::default();
        for space in &self.before.space {
            history.add(Measurement {
                at: now - Duration::days(space.days_ago),
                total: self.condition.total_bytes,
                free: Some(space.free_mb * MEGABYTE),
                apps: apps.clone(),
            });
        }
        history
    }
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
    let places = file.screens.iter().chain([&file.dock]).flatten();
    let shown: Vec<&String> = places.flat_map(Place::apps).collect();
    let hidden = file.apps.iter().filter(|app| !shown.contains(&&app.name));
    Demo {
        screens,
        library: hidden.map(|app| app_value(&app.name, &file.apps)).collect(),
        apps: of_the_person()
            .map(|app| InstalledApp {
                offloaded: app.offloaded,
                app_bytes: bytes(app.app_mb),
                genres: app.genre.into_iter().collect(),
                ..installed(&app.id, &app.name)
            })
            .collect(),
        data_sizes: of_the_person()
            .filter_map(|app| Some((app.id.clone(), bytes(app.data_mb)?)))
            .collect(),
        last_used: of_the_person()
            .map(|app| (app.id.clone(), app.last_used_days))
            .collect(),
        info: file.info,
        condition: file.condition,
        diagnostics: Some(file.diagnostics),
        before: file.before,
    }
}

/// An app about which nothing else is known.
pub(crate) fn installed(bundle_id: &str, name: &str) -> InstalledApp {
    InstalledApp {
        bundle_id: bundle_id.to_owned(),
        name: name.to_owned(),
        version: None,
        source: AppSource::User,
        offloaded: false,
        app_bytes: None,
        genres: Vec::new(),
    }
}

impl Place {
    /// Names of the apps with an icon here.
    fn apps(&self) -> Vec<&String> {
        match self {
            Self::App(name) => vec![name],
            Self::Folder { pages, .. } => pages.iter().flatten().collect(),
            Self::Widget { .. } | Self::Stack { .. } | Self::WebClip { .. } => Vec::new(),
        }
    }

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
            Self::Widget {
                widget,
                of,
                kind,
                choice,
            } => self::widget(kind, &id_of(of), kind, widget, choice.as_deref()),
            Self::Stack { stack, of } => {
                let element = |(owner, kind): &(String, String)| {
                    let own_id = ("uniqueIdentifier", identifier(&format!("{index}/{kind}")));
                    dictionary(widget_of(&id_of(owner), kind).into_iter().chain([own_id]))
                };
                dictionary(
                    [
                        ("displayIdentifier", identifier(&format!("stack/{index}"))),
                        ("elements", Value::Array(of.iter().map(element).collect())),
                        ("gridSize", string(stack)),
                    ]
                    .into_iter()
                    .chain(custom()),
                )
            }
            Self::WebClip { clip, url } => dictionary([
                ("displayIdentifier", string(&format!("CLIP-{index}"))),
                ("displayName", string(clip)),
                ("webClipURL", string(url)),
            ]),
        }
    }
}

/// What says which widget it is, alone or inside a stack.
fn widget_of(owner: &str, kind: &str) -> [(&'static str, Value); 4] {
    [
        ("bundleIdentifier", string(&format!("{owner}.widget"))),
        ("containerBundleIdentifier", string(owner)),
        ("elementType", string("widget")),
        ("widgetIdentifier", string(kind)),
    ]
}

/// What a widget and a stack have in common.
fn custom() -> [(&'static str, Value); 4] {
    [
        ("allowsExternalSuggestions", Value::Boolean(true)),
        ("allowsSuggestions", Value::Boolean(true)),
        ("iconLists", Value::Array(Vec::new())),
        ("iconType", string("custom")),
    ]
}

/// Looks like the identifiers of an iPhone, and is always the same for the same text.
fn identifier(text: &str) -> Value {
    let hash = |start: u64| {
        text.bytes().fold(start, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    };
    let (start, end) = (hash(0xcbf2_9ce4_8422_2325), hash(0x6c62_272e_07bb_0142));
    string(&format!(
        "{:08X}-{:04X}-{:04X}-{:04X}-{:012X}",
        start >> 32,
        start >> 16 & 0xffff,
        start & 0xffff,
        end >> 48,
        end & 0xffff_ffff_ffff
    ))
}

fn app_value(name: &str, apps: &[App]) -> Value {
    let app = apps.iter().find(|app| app.name == name);
    let id = app.map_or(name, |app| &app.id);
    icon(id, name, app.is_some_and(|app| app.offloaded))
}

/// The icon of an app. Offloaded apps come without a bundle id, as on a real iPhone.
pub(crate) fn icon(bundle_id: &str, name: &str, offloaded: bool) -> Value {
    let mut fields = vec![
        ("displayIdentifier", string(bundle_id)),
        ("displayName", string(name)),
    ];
    if !offloaded {
        fields.push(("bundleIdentifier", string(bundle_id)));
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

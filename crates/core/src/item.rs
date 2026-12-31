//! The things that live on a home screen: apps, web clips and widgets.

use std::fmt;

use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Fields that change on their own and say nothing about which item this is.
const VOLATILE_KEYS: &[&str] = &["iconModDate"];

/// The field where a widget tells what the person chose in it.
pub(crate) const CHOICE_KEY: &str = "userSelectedElementIdentifier";

/// Name of one item inside one read of the home screen.
///
/// It stays the same between two reads while the item stays on the iPhone.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ItemId(String);

impl ItemId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id that an installed app has once it is on a screen.
    pub fn of_app(bundle_id: &str) -> Self {
        Self(format!("app:{bundle_id}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// What an item is, as far as moving it around is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ItemKind {
    /// An installed app.
    App,
    /// A site saved to the home screen.
    WebClip,
    /// A single widget.
    Widget,
    /// Several widgets in the same place.
    WidgetStack,
    /// Something this version does not know. It is kept and moved, never changed.
    Unknown,
}

impl ItemKind {
    /// Widgets cannot go into the dock or into folders.
    pub fn is_widget(self) -> bool {
        matches!(self, Self::Widget | Self::WidgetStack)
    }
}

/// Space an item takes, by the name the iPhone gives it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "string"))]
pub enum GridSize {
    /// One place, like any app.
    Icon,
    Small,
    Medium,
    Large,
    ExtraLarge,
    /// A size created after this version.
    Other(String),
}

impl GridSize {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Icon => "icon",
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::ExtraLarge => "extraLarge",
            Self::Other(name) => name,
        }
    }
}

impl From<String> for GridSize {
    fn from(name: String) -> Self {
        match name.as_str() {
            "icon" => Self::Icon,
            "small" => Self::Small,
            "medium" => Self::Medium,
            "large" => Self::Large,
            "extraLarge" => Self::ExtraLarge,
            _ => Self::Other(name),
        }
    }
}

impl From<GridSize> for String {
    fn from(size: GridSize) -> Self {
        size.as_str().to_owned()
    }
}

/// One item with the exact value that came from the iPhone.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    id: ItemId,
    kind: ItemKind,
    size: GridSize,
    title: String,
    owners: Vec<String>,
    signature: String,
    raw: Value,
}

impl Item {
    /// Describes a value that is not a folder. The caller makes the id unique.
    pub(crate) fn from_raw(raw: Value) -> Self {
        let Some(fields) = raw.as_dictionary() else {
            return Self::unknown(raw);
        };
        let kind = kind_of(fields);
        let size = size_of(fields, kind);
        let own_id = text(fields, "displayIdentifier").or_else(|| text(fields, "uniqueIdentifier"));
        let (prefix, identifier, owners, signature) = match kind {
            ItemKind::App => {
                let bundle_id = text(fields, "bundleIdentifier").or(own_id);
                let owners: Vec<String> = bundle_id.map(str::to_owned).into_iter().collect();
                let signature = format!("app:{}", bundle_id.unwrap_or_default());
                ("app", bundle_id, owners, signature)
            }
            ItemKind::WebClip => {
                let signature = format!(
                    "clip:{}:{}",
                    text(fields, "displayName").unwrap_or_default(),
                    text(fields, "webClipURL").unwrap_or_default()
                );
                ("clip", own_id, Vec::new(), signature)
            }
            ItemKind::Widget | ItemKind::WidgetStack => {
                let widgets = widgets_of(fields);
                let mut parts: Vec<String> = widgets.iter().map(widget_signature).collect();
                parts.sort();
                let what = if kind == ItemKind::Widget {
                    "widget"
                } else {
                    "stack"
                };
                let signature = format!("{what}:{}:[{}]", size.as_str(), parts.join(","));
                // A stack that is left with one widget becomes that widget, under the same name.
                ("widget", own_id, owners_of(&widgets), signature)
            }
            ItemKind::Unknown => return Self::unknown(raw),
        };
        let id = match identifier {
            Some(identifier) => format!("{prefix}:{identifier}"),
            None => format!("{prefix}:{}", content_hash(&raw)),
        };
        let title = text(fields, "displayName")
            .or(owners.first().map(String::as_str))
            .unwrap_or_default()
            .to_owned();
        Self {
            id: ItemId::new(id),
            kind,
            size,
            title,
            owners,
            signature,
            raw,
        }
    }

    fn unknown(raw: Value) -> Self {
        let hash = content_hash(&raw);
        let title = raw
            .as_dictionary()
            .and_then(|fields| text(fields, "displayName"))
            .unwrap_or_default()
            .to_owned();
        let size = raw
            .as_dictionary()
            .map_or(GridSize::Icon, |fields| size_of(fields, ItemKind::Unknown));
        Self {
            id: ItemId::new(format!("other:{hash}")),
            kind: ItemKind::Unknown,
            size,
            title,
            owners: Vec::new(),
            signature: format!("other:{hash}"),
            raw,
        }
    }

    pub(crate) fn with_id(mut self, id: ItemId) -> Self {
        self.id = id;
        self
    }

    pub fn id(&self) -> &ItemId {
        &self.id
    }

    pub fn kind(&self) -> ItemKind {
        self.kind
    }

    pub fn size(&self) -> &GridSize {
        &self.size
    }

    /// Name shown under the icon, or the bundle id when the iPhone sends no name.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Bundle id, when the item is an app.
    pub fn bundle_id(&self) -> Option<&str> {
        match self.kind {
            ItemKind::App => self.owners.first().map(String::as_str),
            _ => None,
        }
    }

    /// What to ask the iPhone for to get the icon. Only apps and web clips have one.
    pub fn icon_identifier(&self) -> Option<&str> {
        match self.kind {
            ItemKind::App | ItemKind::WebClip => {
                text(self.raw.as_dictionary()?, "displayIdentifier").or(self.bundle_id())
            }
            ItemKind::Widget | ItemKind::WidgetStack | ItemKind::Unknown => None,
        }
    }

    /// Apps that this item needs: itself for an app, the owners for widgets.
    pub fn owners(&self) -> &[String] {
        &self.owners
    }

    /// Whether the person chose something in this widget, such as a city.
    ///
    /// In a stack, the same field only says which widget is on top.
    pub fn has_choice(&self) -> bool {
        self.choice().is_some()
    }

    pub(crate) fn choice(&self) -> Option<&Value> {
        let fields = self.raw.as_dictionary()?;
        let fields = (self.kind == ItemKind::Widget).then_some(fields)?;
        fields.get(CHOICE_KEY)
    }

    /// The id from before the number that tells it from the others with the same one.
    pub(crate) fn own_id(&self) -> ItemId {
        Self::from_raw(self.raw.clone()).id
    }

    /// Says what the item is without the identifiers that the iPhone may renew on a write.
    pub fn signature(&self) -> &str {
        &self.signature
    }

    /// The value as it came from the iPhone.
    pub fn raw(&self) -> &Value {
        &self.raw
    }
}

/// Whether the value is a folder. Widgets may carry `iconLists` too, so that is not enough.
pub(crate) fn is_folder(value: &Value) -> bool {
    value
        .as_dictionary()
        .and_then(|fields| text(fields, "listType"))
        == Some("folder")
}

pub(crate) fn text<'a>(fields: &'a Dictionary, key: &str) -> Option<&'a str> {
    fields
        .get(key)
        .and_then(Value::as_string)
        .filter(|value| !value.is_empty())
}

fn kind_of(fields: &Dictionary) -> ItemKind {
    let elements = fields.get("elements").and_then(Value::as_array);
    if elements.is_some_and(|elements| elements.len() > 1) {
        ItemKind::WidgetStack
    } else if fields.contains_key("elementType")
        || elements.is_some()
        || text(fields, "iconType") == Some("custom")
    {
        ItemKind::Widget
    } else if fields.contains_key("webClipURL") {
        ItemKind::WebClip
    } else if text(fields, "bundleIdentifier").is_some()
        || text(fields, "displayIdentifier").is_some()
    {
        ItemKind::App
    } else {
        ItemKind::Unknown
    }
}

fn size_of(fields: &Dictionary, kind: ItemKind) -> GridSize {
    match text(fields, "gridSize") {
        Some(name) => GridSize::from(name.to_owned()),
        // A widget always takes more than one place, so an unnamed size is not an icon.
        None if kind.is_widget() => GridSize::Other("unknown".into()),
        None => GridSize::Icon,
    }
}

/// The widgets inside an item: its elements, or the item itself when it has none.
fn widgets_of(fields: &Dictionary) -> Vec<Dictionary> {
    let elements: Vec<Dictionary> = fields
        .get("elements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
        .cloned()
        .collect();
    if elements.is_empty() {
        vec![fields.clone()]
    } else {
        elements
    }
}

pub(crate) fn owner_of(widget: &Dictionary) -> Option<&str> {
    text(widget, "containerBundleIdentifier").or_else(|| text(widget, "bundleIdentifier"))
}

fn owners_of(widgets: &[Dictionary]) -> Vec<String> {
    let mut owners: Vec<String> = Vec::new();
    for owner in widgets.iter().filter_map(owner_of) {
        if !owners.iter().any(|known| known == owner) {
            owners.push(owner.to_owned());
        }
    }
    owners
}

pub(crate) fn widget_signature(widget: &Dictionary) -> String {
    format!(
        "{}/{}",
        owner_of(widget).unwrap_or_default(),
        text(widget, "widgetIdentifier")
            .or_else(|| text(widget, "elementType"))
            .unwrap_or_default()
    )
}

/// Short fingerprint of a value that ignores key order and volatile fields.
///
/// It tells values apart. It is not made to resist someone who wants two of them to match.
pub(crate) fn content_hash(value: &Value) -> String {
    let mut hasher = Sha256::new();
    hash_value(value, &mut hasher);
    hasher
        .finalize()
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn hash_value(value: &Value, hasher: &mut Sha256) {
    match value {
        Value::Array(items) => {
            hasher.update(b"[");
            for item in items {
                hash_value(item, hasher);
            }
            hasher.update(b"]");
        }
        Value::Dictionary(fields) => {
            let mut fields: Vec<_> = fields
                .iter()
                .filter(|(key, _)| !VOLATILE_KEYS.contains(&key.as_str()))
                .collect();
            fields.sort_by_key(|(key, _)| *key);
            hasher.update(b"{");
            for (key, value) in fields {
                hash_bytes(b'k', key.as_bytes(), hasher);
                hash_value(value, hasher);
            }
            hasher.update(b"}");
        }
        Value::String(text) => hash_bytes(b's', text.as_bytes(), hasher),
        Value::Data(bytes) => hash_bytes(b'd', bytes, hasher),
        other => hash_bytes(b'v', format!("{other:?}").as_bytes(), hasher),
    }
}

fn hash_bytes(tag: u8, bytes: &[u8], hasher: &mut Sha256) {
    hasher.update([tag]);
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

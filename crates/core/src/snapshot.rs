//! One read of the home screen, ready to be rearranged.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use plist::{Dictionary, Value};

use crate::{
    device::{AppSource, InstalledApp},
    error::CoreError,
    item::{self, Item, ItemId},
    layout::{Entry, Folder, FolderId, Layout},
    names,
    raw::RawIconState,
    topics::Language,
};

/// The items of one read and the layout they were in.
///
/// [`Snapshot::compose`] is the only way back to the format of the iPhone, and it refuses a
/// layout that does not hold exactly these items.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    items: BTreeMap<ItemId, Item>,
    /// Folders as they came, to keep the fields that Griddo does not know.
    folders: BTreeMap<FolderId, Dictionary>,
    layout: Layout,
}

impl Snapshot {
    /// Reads the items and the layout out of the raw state.
    pub fn from_raw(raw: &RawIconState) -> Self {
        let mut reader = Reader::default();
        let layout = Layout {
            dock: reader.entries(raw.dock()),
            pages: raw
                .pages()
                .iter()
                .map(|page| reader.entries(page))
                .collect(),
        };
        Self {
            items: reader.items,
            folders: reader.folders,
            layout,
        }
    }

    /// The layout at the moment of the read.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn item(&self, id: &ItemId) -> Option<&Item> {
        self.items.get(id)
    }

    /// All the items, ordered by id.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.items.values()
    }

    /// The name to show for an item. A widget comes without one, so it gets those of its apps. The
    /// language is for the apps of iOS that are on no screen, which the iPhone does not name.
    pub fn name_of(&self, item: &Item, apps: &[InstalledApp], language: Language) -> String {
        if !item.kind().is_widget() {
            return item.title().to_owned();
        }
        let owners = item.owners().iter().map(String::as_str);
        self.names_of_apps(owners, apps, language)
    }

    /// The names of apps that have widgets, in one text.
    pub fn names_of_apps<'a>(
        &self,
        bundle_ids: impl IntoIterator<Item = &'a str>,
        apps: &[InstalledApp],
        language: Language,
    ) -> String {
        let names = bundle_ids.into_iter().map(|owner| {
            let app = apps.iter().find(|app| app.bundle_id == owner);
            let mut icons = self.items.values();
            let icon = icons.find(|icon| icon.bundle_id() == Some(owner));
            app.map(|app| app.name.as_str())
                .or(icon.map(Item::title))
                .or_else(|| names::of_ios_app(owner, language))
                .unwrap_or_else(|| names::end_of_identifier(owner))
        });
        names.collect::<Vec<_>>().join(", ")
    }

    /// Apps that the person installed and that are only in the App Library, on no screen.
    ///
    /// Any write puts them on the last screen, and only the person can take them off again, on
    /// the iPhone. The same happens to apps of iOS, which `apps` may not have.
    pub fn only_in_library<'a>(&self, apps: &'a [InstalledApp]) -> Vec<&'a InstalledApp> {
        let on_screens: BTreeSet<&str> = self.items().filter_map(Item::bundle_id).collect();
        let apps = apps.iter().filter(|app| app.source == AppSource::User);
        apps.filter(|app| !on_screens.contains(app.bundle_id.as_str()))
            .collect()
    }

    /// Whether the layout holds every item exactly once and nothing else.
    pub fn check_items(&self, layout: &Layout) -> Result<(), CoreError> {
        let mut seen = BTreeSet::new();
        let mut repeated = BTreeSet::new();
        let mut unknown = BTreeSet::new();
        for id in layout.item_ids() {
            if !self.items.contains_key(id) {
                unknown.insert(id.clone());
            } else if !seen.insert(id) {
                repeated.insert(id.clone());
            }
        }
        let missing: Vec<ItemId> = self
            .items
            .keys()
            .filter(|id| !seen.contains(id))
            .cloned()
            .collect();
        if missing.is_empty() && repeated.is_empty() && unknown.is_empty() {
            Ok(())
        } else {
            Err(CoreError::ItemsDoNotMatch {
                missing,
                repeated: repeated.into_iter().collect(),
                unknown: unknown.into_iter().collect(),
            })
        }
    }

    /// Builds what would be sent to the iPhone for this layout.
    ///
    /// Items go back exactly as they came. Only folders are created or renamed.
    pub fn compose(&self, layout: &Layout) -> Result<RawIconState, CoreError> {
        self.check_items(layout)?;
        let layout = layout.normalized();
        Ok(RawIconState::from_lists(
            self.values(&layout.dock),
            layout.pages.iter().map(|page| self.values(page)).collect(),
        ))
    }

    fn values(&self, entries: &[Entry]) -> Vec<Value> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item { id } => self.items.get(id).map(|item| item.raw().clone()),
                Entry::Folder(folder) => Some(self.folder_value(folder)),
            })
            .collect()
    }

    fn folder_value(&self, folder: &Folder) -> Value {
        let mut fields = self.folders.get(&folder.id).cloned().unwrap_or_default();
        let pages = folder
            .pages
            .iter()
            .map(|page| {
                let items = page.iter().filter_map(|id| self.items.get(id));
                Value::Array(items.map(|item| item.raw().clone()).collect())
            })
            .collect();
        fields.insert("displayName".into(), Value::String(folder.name.clone()));
        fields.insert("listType".into(), Value::String("folder".into()));
        fields.insert("iconLists".into(), Value::Array(pages));
        Value::Dictionary(fields)
    }
}

/// Gives every item and folder a unique id while walking the raw lists.
#[derive(Default)]
struct Reader {
    items: BTreeMap<ItemId, Item>,
    folders: BTreeMap<FolderId, Dictionary>,
    repeats: HashMap<String, usize>,
    given: HashSet<String>,
}

impl Reader {
    fn entries(&mut self, values: &[Value]) -> Vec<Entry> {
        values
            .iter()
            .map(|value| match value.as_dictionary() {
                Some(fields) if item::is_folder(value) => Entry::Folder(self.folder(fields)),
                _ => Entry::item(self.item(value)),
            })
            .collect()
    }

    fn folder(&mut self, fields: &Dictionary) -> Folder {
        let name = item::text(fields, "displayName")
            .unwrap_or_default()
            .to_owned();
        let identifier = item::text(fields, "displayIdentifier")
            .or_else(|| item::text(fields, "uniqueIdentifier"))
            .unwrap_or(&name);
        let id = FolderId::new(self.unique(&format!("folder:{identifier}")));
        let pages = fields
            .get("iconLists")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|page| {
                let items = page.as_array().map(Vec::as_slice).unwrap_or_default();
                items.iter().map(|value| self.item(value)).collect()
            })
            .collect();
        self.folders.insert(id.clone(), fields.clone());
        Folder { id, name, pages }
    }

    fn item(&mut self, value: &Value) -> ItemId {
        let item = Item::from_raw(value.clone());
        let id = ItemId::new(self.unique(item.id().as_str()));
        self.items.insert(id.clone(), item.with_id(id.clone()));
        id
    }

    /// Two identical widgets are legitimate, so the second one gets a number. A name may end like
    /// an id with a number, so the next ones are tried until one is free.
    fn unique(&mut self, id: &str) -> String {
        let count = self.repeats.entry(id.to_owned()).or_default();
        loop {
            *count += 1;
            let unique = match *count {
                1 => id.to_owned(),
                count => format!("{id}#{count}"),
            };
            if self.given.insert(unique.clone()) {
                return unique;
            }
        }
    }
}

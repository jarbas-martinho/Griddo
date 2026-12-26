//! Asking for a new arrangement of the screens.

use std::collections::{BTreeMap, BTreeSet};

use griddo_core::{
    CoreError,
    device::InstalledApp,
    grid::GridSpec,
    item::{GridSize, Item, ItemId, ItemKind},
    layout::{Entry, Folder, FolderId, Layout},
    matcher::AppFacts,
    organize::{ESSENTIAL_ROWS, OrganizeOptions, Style, Wishes},
    repair::repair,
    snapshot::Snapshot,
    topics::{Language, Topic},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::assistant::{AiError, Assistant, Question, Tokens, name_to_send};

/// What the AI has to know to suggest an arrangement.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub snapshot: &'a Snapshot,
    /// The arrangement on the screen of the computer, with the changes of the person so far.
    pub layout: &'a Layout,
    pub apps: &'a [InstalledApp],
    pub grid: &'a GridSpec,
    pub wishes: &'a Wishes,
    pub options: OrganizeOptions,
    /// What the person wrote, such as what they work with or what to change.
    pub words: &'a str,
    pub language: Language,
}

/// An arrangement that holds every item and fits the iPhone, whatever the AI answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub layout: Layout,
    /// What the AI did, in its own words.
    pub summary: String,
    /// Items that the AI left out. Widgets stayed on their screen, and the rest went to the end.
    pub forgotten: Vec<ItemId>,
    pub tokens: Tokens,
}

#[derive(Deserialize)]
struct Reply {
    dock: Vec<usize>,
    screens: Vec<Vec<Group>>,
    summary: String,
}

#[derive(Deserialize)]
struct Group {
    folder: String,
    items: Vec<usize>,
}

/// Asks the AI and puts its answer in order.
pub async fn organize(
    assistant: &dyn Assistant,
    request: &Request<'_>,
) -> Result<Suggestion, OrganizeError> {
    let answer = assistant.ask(&question(request)).await?;
    let reply: Reply = answer.read()?;
    let numbers = Numbers::new(request.layout);
    let mut builder = Builder {
        numbers: &numbers,
        grid: request.grid,
        seen: BTreeSet::new(),
        folders: request.layout.folders().collect(),
        created: 0,
    };
    let dock = builder.items(&reply.dock);
    let screens = reply.screens.iter();
    let suggested = Layout {
        dock: dock.into_iter().map(Entry::item).collect(),
        pages: screens.map(|groups| builder.screen(groups)).collect(),
    };
    let forgotten = numbers.ids.iter().copied();
    let forgotten = forgotten.filter(|id| !builder.seen.contains(id));
    let folder_name = Topic::other().name(request.language);
    Ok(Suggestion {
        layout: repair(&suggested, request.snapshot, request.grid, folder_name)?,
        summary: reply.summary.trim().to_owned(),
        forgotten: forgotten.cloned().collect(),
        tokens: answer.tokens,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum OrganizeError {
    #[error(transparent)]
    Ai(#[from] AiError),
    #[error(transparent)]
    Core(#[from] CoreError),
}

impl OrganizeError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Ai(error) => error.code(),
            Self::Core(error) => error.code(),
        }
    }
}

/// Everything that is sent. Items go by number, which is shorter and hides the bundle ids.
pub fn question(request: &Request<'_>) -> Question {
    let language = match request.language {
        Language::PtBr => "Brazilian Portuguese",
        Language::EnUs => "American English",
    };
    let OrganizeOptions {
        style,
        keep_folders,
        smallest_folder,
    } = request.options;
    let folders = if keep_folders {
        "Keep every folder that exists, with its name and its items. More items can go into it."
    } else {
        "Keep the folders that already make sense, with the names that the owner gave them."
    };
    let instructions = include_str!("../prompts/organize.md")
        .replace("{screens}", &screens(style, request.grid))
        .replace("{folders}", folders)
        .replace("{smallest}", &smallest_folder.to_string())
        .replace("{language}", language);
    Question {
        instructions,
        text: describe(request),
        pictures: Vec::new(),
        schema: schema(),
        is_about_people: false,
    }
}

/// What goes on each screen, as the rules without AI do it.
fn screens(style: Style, grid: &GridSpec) -> String {
    let daily = "The first screen is for what the owner opens every day.";
    match style {
        Style::Routine => format!(
            "{daily} The second is for work, when there is any. Everything else goes into \
             folders by subject on the next screens."
        ),
        Style::Subject => format!(
            "{daily} Everything else, work included, goes into folders by subject on the next \
             screens."
        ),
        Style::Minimal => format!(
            "Use as few screens as you can. The first screen starts with the {} apps that the \
             owner opens the most, out of folders. Everything else, work included, goes into \
             folders by subject right after them.",
            ESSENTIAL_ROWS * usize::from(grid.columns)
        ),
    }
}

fn schema() -> Value {
    let numbers = json!({ "type": "array", "items": { "type": "integer" } });
    let group = json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["folder", "items"],
        "properties": { "folder": { "type": "string" }, "items": numbers },
    });
    let screen = json!({ "type": "array", "items": group });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["dock", "screens", "summary"],
        "properties": {
            "dock": numbers,
            "screens": { "type": "array", "items": screen },
            "summary": { "type": "string" },
        },
    })
}

fn describe(request: &Request<'_>) -> String {
    let numbers = Numbers::new(request.layout);
    let (apps, grid) = (request.apps, request.grid);
    let mut lines = vec![
        "# Items\n".to_owned(),
        "number | name | kind | subject".to_owned(),
    ];
    for (number, id) in (1..).zip(&numbers.ids) {
        if let Some(item) = request.snapshot.item(id) {
            let name = request.snapshot.name_of(item, apps, request.language);
            let name = name_to_send(&name, item.owners());
            let (kind, subject) = (kind_of(item, grid), subject_of(item, apps));
            lines.push(format!("{number} | {name} | {kind} | {subject}"));
        }
    }

    lines.push("\n# Now\n".to_owned());
    let dock = numbers.entries(&request.layout.dock);
    lines.push(format!("Dock: {dock}"));
    for (number, entries) in (1..).zip(&request.layout.pages) {
        lines.push(format!("Screen {number}: {}", numbers.entries(entries)));
    }

    lines.push("\n# Limits\n".to_owned());
    lines.push(format!("Dock: {} places", grid.dock_capacity));
    lines.push(format!("Each screen: {} places", grid.page_slots()));
    lines.push(format!("Screens: {}", grid.max_pages));
    let (items, pages) = (grid.folder_page_slots(), grid.folder_max_pages);
    lines.push(format!("Each folder: {pages} pages of {items} items"));

    lines.push("\n# What the owner wants\n".to_owned());
    for (title, ids) in [
        ("Most used, for the dock", &request.wishes.dock),
        ("Opened every day", &request.wishes.daily),
        ("For work", &request.wishes.work),
    ] {
        let picked = numbers.of(ids);
        let picked = if ids.is_empty() { "not said" } else { &picked };
        lines.push(format!("{title}: {picked}"));
    }
    let words = request.words.trim();
    if !words.is_empty() {
        lines.push(format!("In their own words:\n{words}"));
    }
    lines.join("\n")
}

/// The number of each item in the conversation with the AI, starting at one.
struct Numbers<'a> {
    ids: Vec<&'a ItemId>,
    numbers: BTreeMap<&'a ItemId, usize>,
}

impl<'a> Numbers<'a> {
    fn new(layout: &'a Layout) -> Self {
        let ids: Vec<&ItemId> = layout.item_ids().collect();
        let numbers = ids.iter().copied().zip(1..).collect();
        Self { ids, numbers }
    }

    fn id(&self, number: usize) -> Option<&'a ItemId> {
        self.ids.get(number.checked_sub(1)?).copied()
    }

    fn of<'i>(&self, ids: impl IntoIterator<Item = &'i ItemId>) -> String {
        let numbers = ids.into_iter().filter_map(|id| self.numbers.get(id));
        let numbers: Vec<String> = numbers.map(ToString::to_string).collect();
        numbers.join(", ")
    }

    fn entries(&self, entries: &[Entry]) -> String {
        let entries = entries.iter().map(|entry| match entry {
            Entry::Item { id } => self.of([id]),
            Entry::Folder(folder) => {
                let inside = self.of(folder.pages.iter().flatten());
                format!("folder {:?} ({inside})", folder.name)
            }
        });
        entries.collect::<Vec<_>>().join(", ")
    }
}

fn kind_of(item: &Item, grid: &GridSpec) -> String {
    match item.kind() {
        ItemKind::App => "app".to_owned(),
        ItemKind::WebClip => "site".to_owned(),
        ItemKind::Widget | ItemKind::WidgetStack => match grid.span(item.size()) {
            Some(span) => format!("widget, {} places", span.slots()),
            None => "widget, keep alone on its screen".to_owned(),
        },
        ItemKind::Unknown if *item.size() == GridSize::Icon => "unknown".to_owned(),
        ItemKind::Unknown => "unknown, keep where it is".to_owned(),
    }
}

fn subject_of(item: &Item, apps: &[InstalledApp]) -> &'static str {
    match item.kind() {
        ItemKind::App => Topic::of(AppFacts::of_item(item, apps)).id(),
        _ => "",
    }
}

/// Builds a layout with the numbers of the answer that make sense. Repeated items stay in their
/// first place, and `repair` takes care of the rest.
struct Builder<'a> {
    numbers: &'a Numbers<'a>,
    grid: &'a GridSpec,
    seen: BTreeSet<&'a ItemId>,
    /// Folders of the iPhone that have not been used yet.
    folders: Vec<&'a Folder>,
    created: usize,
}

impl Builder<'_> {
    fn items(&mut self, listed: &[usize]) -> Vec<ItemId> {
        let mut items = Vec::new();
        for number in listed {
            if let Some(id) = self.numbers.id(*number)
                && self.seen.insert(id)
            {
                items.push(id.clone());
            }
        }
        items
    }

    fn group(&mut self, group: &Group) -> Vec<Entry> {
        let items = self.items(&group.items);
        let name = group.folder.trim();
        if name.is_empty() {
            return items.into_iter().map(Entry::item).collect();
        }
        let mut pages = self.grid.folder_pages(&items);
        let old = self.folders.iter().position(|folder| folder.name == name);
        let id = if let Some(index) = old {
            let old = self.folders.remove(index);
            if old.pages.concat() == items {
                pages.clone_from(&old.pages);
            }
            old.id.clone()
        } else {
            self.created += 1;
            FolderId::new(format!("ai:{}", self.created))
        };
        let name = name.to_owned();
        vec![Entry::Folder(Folder { id, name, pages })]
    }

    fn screen(&mut self, groups: &[Group]) -> Vec<Entry> {
        groups.iter().flat_map(|group| self.group(group)).collect()
    }
}

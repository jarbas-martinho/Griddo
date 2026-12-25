//! Suggestions of an AI, good and bad.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::Scripted;
use griddo_ai::{AiError, Request, Suggestion, organize, organize_question};
use griddo_core::{
    check::problems,
    device::{DeviceSession, InstalledApp},
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, Layout},
    organize::{OrganizeOptions, Style, Wishes},
    raw::RawIconState,
    snapshot::Snapshot,
    topics::Language,
};
use griddo_simulator::SimulatedIphone;
use plist::Value as Plist;
use pretty_assertions::assert_eq;
use serde_json::{Value, json};

struct Home {
    snapshot: Snapshot,
    apps: Vec<InstalledApp>,
    grid: GridSpec,
    wishes: Wishes,
    options: OrganizeOptions,
}

impl Home {
    async fn demo() -> Self {
        let iphone = SimulatedIphone::demo(Duration::ZERO);
        let snapshot = Snapshot::from_raw(&iphone.screens());
        Self {
            apps: iphone.apps().await.unwrap(),
            snapshot,
            grid: GridSpec::default(),
            wishes: Wishes::default(),
            options: OrganizeOptions::default(),
        }
    }

    /// Two apps in the dock, a widget and three apps on a screen, a folder on another.
    fn small() -> Self {
        let xml = include_str!("fixtures/small.plist");
        let screens = Plist::from_reader_xml(xml.as_bytes()).unwrap();
        let screens = RawIconState::from_value(screens).unwrap();
        Self {
            snapshot: Snapshot::from_raw(&screens),
            apps: Vec::new(),
            grid: GridSpec::default(),
            wishes: Wishes::default(),
            options: OrganizeOptions::default(),
        }
    }

    fn request<'a>(&'a self, words: &'a str) -> Request<'a> {
        Request {
            snapshot: &self.snapshot,
            layout: self.snapshot.layout(),
            apps: &self.apps,
            grid: &self.grid,
            wishes: &self.wishes,
            options: self.options,
            words,
            language: Language::PtBr,
        }
    }

    async fn suggest(&self, answer: &Value) -> Suggestion {
        let assistant = Scripted::new(answer);
        let suggestion = organize(&assistant, &self.request("")).await.unwrap();
        self.snapshot.check_items(&suggestion.layout).unwrap();
        let problems = problems(&self.snapshot, &suggestion.layout, &self.grid);
        assert_eq!(problems, []);
        suggestion
    }

    /// Screens as text, with the folders and the names of the items.
    fn drawn(&self, layout: &Layout) -> Vec<String> {
        let name = |id: &ItemId| {
            let item = self.snapshot.item(id).unwrap();
            self.snapshot.name_of(item, &self.apps, Language::PtBr)
        };
        let names = |ids: Vec<ItemId>| {
            let names: Vec<String> = ids.iter().map(name).collect();
            names.join(" ")
        };
        let list = |entries: &Vec<Entry>| {
            let entries = entries.iter().map(|entry| match entry {
                Entry::Item { id } => name(id),
                Entry::Folder(folder) => {
                    format!("{}({})", folder.name, names(folder.pages.concat()))
                }
            });
            entries.collect::<Vec<_>>().join(", ")
        };
        let screens = std::iter::once(&layout.dock).chain(&layout.pages);
        screens.map(list).collect()
    }
}

fn group(folder: &str, items: &[usize]) -> Value {
    json!({ "folder": folder, "items": items })
}

#[tokio::test]
async fn follows_a_good_answer_to_the_letter() {
    let home = Home::small();
    let answer = json!({
        "dock": [2, 5],
        "screens": [
            [group("", &[3, 4]), group("Bancos", &[7, 8])],
            [group("Lazer", &[1, 6]), group("", &[9])],
        ],
        "summary": " Deixei os bancos na primeira tela. ",
    });

    let suggestion = home.suggest(&answer).await;

    assert_eq!(
        home.drawn(&suggestion.layout),
        [
            "Zap, Fotos",
            "Calendário, Mapas, Bancos(Aurora Horizonte)",
            "Lazer(Telefone Jogo), Agenda",
        ]
    );
    let folders: Vec<&str> = suggestion.layout.folders().map(|f| f.id.as_str()).collect();
    assert_eq!(folders, ["folder:Bancos", "ai:1"]);
    assert_eq!(suggestion.summary, "Deixei os bancos na primeira tela.");
    assert_eq!(suggestion.forgotten, []);
    assert_eq!(suggestion.tokens.output, 20);
}

#[tokio::test]
async fn puts_a_bad_answer_in_order() {
    let home = Home::small();
    let answer = json!({
        "dock": [3, 1, 1, 0, 77],
        "screens": [[group("Tudo", &[3, 4, 5]), group("", &[1]), group("Vazia", &[])]],
        "summary": "",
    });

    let suggestion = home.suggest(&answer).await;

    assert_eq!(
        home.drawn(&suggestion.layout),
        [
            "Telefone",
            "Tudo(Mapas Fotos), Calendário, Zap, Jogo, Aurora, Horizonte, Agenda",
        ]
    );
    let forgotten = ["zap", "game", "aurora", "horizonte", "agenda"];
    let forgotten = forgotten.map(|id| ItemId::new(format!("app:{id}")));
    assert_eq!(suggestion.forgotten, forgotten);
}

#[tokio::test]
async fn an_empty_answer_loses_nothing() {
    let home = Home::demo().await;
    let answer = json!({ "dock": [], "screens": [], "summary": "" });

    let suggestion = home.suggest(&answer).await;

    let count = home.snapshot.items().count();
    assert_eq!(suggestion.forgotten.len(), count);
}

#[tokio::test]
async fn reads_json_with_words_around_it() {
    let home = Home::small();
    let answer = r#"Claro! ```json
        { "dock": [1], "screens": [], "summary": "ok" }
        ``` Espero ter ajudado."#;
    let assistant = Scripted::saying(answer);

    let suggestion = organize(&assistant, &home.request("")).await.unwrap();

    assert_eq!(suggestion.summary, "ok");
}

#[tokio::test]
async fn reports_what_went_wrong() {
    let home = Home::small();
    for (assistant, code) in [
        (Scripted::failing(AiError::WrongKey), "ai.wrongKey"),
        (Scripted::saying("não consegui"), "ai.badAnswer"),
        (Scripted::saying("{\"dock\": 1}"), "ai.badAnswer"),
    ] {
        let error = organize(&assistant, &home.request("")).await.unwrap_err();
        assert_eq!(error.code(), code);
    }
}

#[test]
fn tells_the_ai_what_it_needs() {
    let mut home = Home::small();
    home.wishes.dock = vec![ItemId::new("app:zap")];

    let question = organize_question(&home.request(" Trabalho com vendas. "));

    assert_eq!(
        question.text,
        r#"# Items

number | name | kind | subject
1 | Telefone | app | messages
2 | Zap | app | other
3 | Calendário | widget, 4 places | 
4 | Mapas | app | transport
5 | Fotos | app | photos
6 | Jogo | app | other
7 | Aurora | app | other
8 | Horizonte | app | other
9 | Agenda | app | other

# Now

Dock: 1, 2
Screen 1: 3, 4, 5, 6
Screen 2: folder "Bancos" (7, 8), 9

# Limits

Dock: 4 places
Each screen: 24 places
Screens: 15
Each folder: 15 pages of 9 items

# What the owner wants

Most used, for the dock: 2
Opened every day: not said
For work: not said
In their own words:
Trabalho com vendas."#
    );
    assert!(question.instructions.contains("Brazilian Portuguese"));
    assert!(!question.instructions.contains(['{', '}']));
}

#[test]
fn tells_the_ai_how_the_person_likes_the_screens() {
    let mut home = Home::small();
    let instructions = |home: &Home| organize_question(&home.request("")).instructions;

    assert!(instructions(&home).contains("The second is for work"));
    assert!(instructions(&home).contains("at least 2 items"));

    home.options = OrganizeOptions {
        style: Style::Subject,
        keep_folders: true,
        smallest_folder: 4,
    };
    let subject = instructions(&home);
    assert!(subject.contains("work included"), "{subject}");
    assert!(subject.contains("at least 4 items"), "{subject}");
    assert!(subject.contains("Keep every folder"), "{subject}");

    home.options.style = Style::Minimal;
    let minimal = instructions(&home);
    assert!(minimal.contains("as few screens"), "{minimal}");
    assert!(minimal.contains("8 apps"), "{minimal}");
    assert!(!minimal.contains(['{', '}']), "{minimal}");
}

#[tokio::test]
async fn sends_no_identifier() {
    let home = Home::demo().await;

    let question = organize_question(&home.request(""));

    let sent = format!("{}{}", question.instructions, question.text);
    for private in ["SIMULATED", "iPhone de", "com.apple", "com.example", "http"] {
        assert!(!sent.contains(private), "{private}");
    }
}

#[test]
fn sends_only_the_end_of_an_identifier_that_is_all_there_is() {
    let icon = |id: &str| json!({ "bundleIdentifier": id, "displayIdentifier": id });
    let widget = json!({
        "displayIdentifier": "W-1",
        "elementType": "widget",
        "gridSize": "small",
        "containerBundleIdentifier": "com.employer.phones",
    });
    let screens: Plist = serde_json::from_value(json!([
        [icon("com.employer.Holidays")],
        [icon("com.employer.phones"), widget],
    ]))
    .unwrap();
    let home = Home {
        snapshot: Snapshot::from_raw(&RawIconState::from_value(screens).unwrap()),
        ..Home::small()
    };

    let question = organize_question(&home.request(""));

    assert!(!question.text.contains("employer"), "{}", question.text);
    assert!(question.text.contains("1 | Holidays | app"));
    assert!(question.text.contains("3 | phones | widget"));
}

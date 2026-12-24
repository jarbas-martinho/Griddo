//! Organizing by rules.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::{app, folder, sample, state, web_clip, widget};
use griddo_core::{
    check::problems,
    device::{DeviceSession, InstalledApp},
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, Layout},
    matcher::AppFacts,
    organize::{OrganizeOptions, Style, Wishes, organize},
    snapshot::Snapshot,
    topics::{Language, Topic},
};
use griddo_simulator::SimulatedIphone;
use pretty_assertions::assert_eq;

/// The usual options, with the names of the folders in Portuguese.
fn organized(
    snapshot: &Snapshot,
    apps: &[InstalledApp],
    grid: &GridSpec,
    wishes: &Wishes,
) -> Layout {
    let options = OrganizeOptions::default();
    organize(snapshot, apps, grid, wishes, &options, Language::PtBr).unwrap()
}

/// Screens as text: `Folder(items)` for folders and titles for the rest.
fn drawn(snapshot: &Snapshot, layout: &Layout) -> Vec<String> {
    let title = |id: &ItemId| snapshot.item(id).unwrap().title().to_owned();
    let list = |entries: &[Entry]| {
        let entries = entries.iter().map(|entry| match entry {
            Entry::Item { id } => title(id),
            Entry::Folder(folder) => {
                let pages = folder.pages.iter();
                let pages: Vec<String> = pages
                    .map(|page| page.iter().map(title).collect::<Vec<_>>().join(" "))
                    .collect();
                format!("{}({})", folder.name, pages.join(" | "))
            }
        });
        entries.collect::<Vec<_>>().join(", ")
    };
    let screens = layout.pages.iter().map(|page| list(page));
    std::iter::once(list(&layout.dock)).chain(screens).collect()
}

fn ids(names: &[&str]) -> Vec<ItemId> {
    names.iter().map(|name| ItemId::new(*name)).collect()
}

fn check(snapshot: &Snapshot, layout: &Layout) {
    snapshot.check_items(layout).unwrap();
    assert_eq!(problems(snapshot, layout, &GridSpec::default()), []);
}

#[test]
fn puts_daily_apps_first_then_work_then_folders_by_subject() {
    let snapshot = Snapshot::from_raw(&sample());
    let wishes = Wishes {
        dock: ids(&["app:net.whatsapp.WhatsApp", "app:com.apple.camera"]),
        daily: ids(&["app:com.google.Maps", "app:net.whatsapp.WhatsApp"]),
        work: ids(&["clip:C-1", "app:com.apple.mobilemail"]),
    };

    let layout = organized(&snapshot, &[], &GridSpec::default(), &wishes);

    check(&snapshot, &layout);
    assert_eq!(
        drawn(&snapshot, &layout),
        [
            "WhatsApp, Câmera",
            "com.apple.weather, com.apple.mobilecal, Google Maps",
            "Intranet, Mail",
            "Outros(BB Jogo 0 Jogo 1 Jogo 2 Jogo 3 Jogo 4 Jogo 5 Jogo 6 Jogo 7 \
             | Jogo 8 Jogo 9 Notas Sozinho), Nubank, Telefone, Safari",
        ]
    );
}

#[test]
fn uses_the_genres_of_the_installed_apps() {
    let snapshot = Snapshot::from_raw(&sample());
    let games = (0..10).map(|n| InstalledApp {
        bundle_id: format!("com.example.game{n}"),
        name: format!("Jogo {n}"),
        version: None,
        source: griddo_core::device::AppSource::User,
        offloaded: false,
        app_bytes: None,
        genres: vec![6014],
    });
    let games: Vec<InstalledApp> = games.collect();

    let wishes = Wishes::default();
    let layout = organized(&snapshot, &games, &GridSpec::default(), &wishes);

    check(&snapshot, &layout);
    let mut folders = layout.folders();
    let folder = folders.find(|folder| folder.name == "Jogos").unwrap();
    assert_eq!(folder.id.as_str(), "folder:Jogos");
    let sizes: Vec<usize> = folder.pages.iter().map(Vec::len).collect();
    assert_eq!(sizes, [9, 1]);
}

#[test]
fn can_keep_the_folders_that_exist() {
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![],
        vec![
            folder("Família", vec![vec![app("a", "Álbum"), app("b", "Agenda")]]),
            folder("Finance", vec![vec![app("c", "Caderneta")]]),
            app("d", "Banco Aurora"),
            app("e", "Banco Horizonte"),
            app("com.spotify.client", "Spotify"),
        ],
    ]));
    let grid = GridSpec::default();
    let options = OrganizeOptions {
        keep_folders: true,
        ..OrganizeOptions::default()
    };
    let wishes = Wishes {
        daily: ids(&["app:b"]),
        ..Wishes::default()
    };

    let layout = organize(&snapshot, &[], &grid, &wishes, &options, Language::PtBr).unwrap();

    check(&snapshot, &layout);
    assert_eq!(
        drawn(&snapshot, &layout),
        [
            "",
            "Agenda",
            "Família(Álbum), Finance(Caderneta Banco Aurora Banco Horizonte), Spotify",
        ]
    );
}

/// Two screens with widgets, daily apps, work and games.
fn busy() -> (Snapshot, Wishes) {
    let daily = (0..10).map(|n| app(&format!("daily{n}"), &format!("Dia{n}")));
    let first = std::iter::once(widget("W-1", "a", "a", "small")).chain(daily);
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![app("net.whatsapp.WhatsApp", "WhatsApp")],
        first.collect(),
        vec![
            widget("W-2", "b", "b", "large"),
            app("w1", "Planilha"),
            app("w2", "Intranet"),
            app("com.spotify.client", "Spotify"),
            app("com.google.ios.youtube", "YouTube"),
            app("x", "Banco Aurora"),
        ],
    ]));
    let wishes = Wishes {
        dock: ids(&["app:net.whatsapp.WhatsApp"]),
        daily: (0..10)
            .map(|n| ItemId::new(format!("app:daily{n}")))
            .collect(),
        work: ids(&["app:w1", "app:w2"]),
    };
    (snapshot, wishes)
}

fn styled(snapshot: &Snapshot, wishes: &Wishes, style: Style) -> Layout {
    let options = OrganizeOptions {
        style,
        ..OrganizeOptions::default()
    };
    let grid = GridSpec::default();
    let layout = organize(snapshot, &[], &grid, wishes, &options, Language::PtBr).unwrap();
    check(snapshot, &layout);
    layout
}

#[test]
fn by_subject_puts_even_work_into_a_folder() {
    let (snapshot, wishes) = busy();

    let layout = styled(&snapshot, &wishes, Style::Subject);

    assert_eq!(
        drawn(&snapshot, &layout),
        [
            "WhatsApp",
            "a, Dia0, Dia1, Dia2, Dia3, Dia4, Dia5, Dia6, Dia7, Dia8, Dia9",
            "b, Trabalho(Planilha Intranet), Mídia(Spotify YouTube), Banco Aurora",
        ]
    );
}

#[test]
fn with_few_screens_only_two_rows_of_apps_stay_out_of_folders() {
    let (snapshot, wishes) = busy();

    let layout = styled(&snapshot, &wishes, Style::Minimal);

    assert_eq!(
        drawn(&snapshot, &layout),
        [
            "WhatsApp",
            "a, Dia0, Dia1, Dia2, Dia3, Dia4, Dia5, Dia6, Dia7, Trabalho(Planilha Intranet), \
             Mídia(Spotify YouTube), Outros(Dia8 Dia9), Banco Aurora",
            "b",
        ]
    );
}

#[tokio::test]
async fn every_style_changes_nothing_the_second_time() {
    let iphone = SimulatedIphone::demo(Duration::ZERO);
    let apps = iphone.apps().await.unwrap();
    let snapshot = Snapshot::from_raw(&iphone.screens());
    let grid = GridSpec::default();
    let wishes = Wishes::guess(&snapshot, &apps);
    let mut screens = Vec::new();
    for style in [Style::Routine, Style::Subject, Style::Minimal] {
        let options = OrganizeOptions {
            style,
            ..OrganizeOptions::default()
        };
        let again = |snapshot: &Snapshot| {
            organize(snapshot, &apps, &grid, &wishes, &options, Language::PtBr).unwrap()
        };

        let layout = again(&snapshot);

        check(&snapshot, &layout);
        let written = Snapshot::from_raw(&snapshot.compose(&layout).unwrap());
        assert_eq!(drawn(&written, &again(&written)), drawn(&snapshot, &layout));
        screens.push(layout.pages.len());
    }
    assert!(
        screens[2] <= screens[1] && screens[1] <= screens[0],
        "{screens:?}"
    );
}

#[test]
fn widgets_stay_on_their_screen_and_extra_apps_get_a_new_one() {
    let many = (0..30).map(|n| app(&format!("app{n}"), &format!("App {n}")));
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![],
        vec![widget("W-1", "a", "a", "medium")],
        many.collect(),
        vec![widget("W-2", "b", "b", "large"), web_clip("C", "Site", "u")],
    ]));
    let daily = (0..30).map(|n| ItemId::new(format!("app:app{n}")));
    let wishes = Wishes {
        daily: daily.collect(),
        ..Wishes::default()
    };

    let layout = organized(&snapshot, &[], &GridSpec::default(), &wishes);

    check(&snapshot, &layout);
    let screens = layout.pages.iter().map(Vec::len).collect::<Vec<_>>();
    assert_eq!(screens, [17, 14, 2]);
    assert_eq!(layout.pages[0][0], Entry::item(ItemId::new("widget:W-1")));
    assert_eq!(layout.pages[2][0], Entry::item(ItemId::new("widget:W-2")));
}

#[tokio::test]
async fn organizes_the_demonstration_and_changes_nothing_the_second_time() {
    let iphone = SimulatedIphone::demo(Duration::ZERO);
    let apps = iphone.apps().await.unwrap();
    let snapshot = Snapshot::from_raw(&iphone.screens());
    let grid = GridSpec::default();
    let wishes = Wishes::guess(&snapshot, &apps);

    let layout = organized(&snapshot, &apps, &grid, &wishes);

    check(&snapshot, &layout);
    assert!(layout.pages.len() <= 4, "{}", layout.pages.len());
    let again = Snapshot::from_raw(&snapshot.compose(&layout).unwrap());
    let second = organized(&again, &apps, &grid, &wishes);
    assert_eq!(drawn(&again, &second), drawn(&snapshot, &layout));
}

#[test]
fn guesses_that_the_dock_and_the_first_screen_are_the_favorites() {
    let slack = app("com.tinyspeck.chatlyio", "Slack");
    let snapshot = Snapshot::from_raw(&state(vec![
        vec![app("net.whatsapp.WhatsApp", "WhatsApp")],
        vec![
            widget("W-1", "a", "a", "small"),
            app("com.waze.iphone", "Waze"),
            folder("Trabalho", vec![vec![slack]]),
        ],
    ]));

    let wishes = Wishes::guess(&snapshot, &[]);

    assert_eq!(wishes.dock, ids(&["app:net.whatsapp.WhatsApp"]));
    assert_eq!(wishes.daily, ids(&["app:com.waze.iphone"]));
    assert_eq!(wishes.work, ids(&["app:com.tinyspeck.chatlyio"]));
}

#[test]
fn every_subject_has_a_short_name_in_both_languages() {
    let topic = |bundle_id, name, genres| {
        let app = AppFacts {
            bundle_id,
            name,
            genres,
        };
        Topic::of(app).id()
    };

    for topic in Topic::all() {
        for language in [Language::PtBr, Language::EnUs] {
            let length = topic.name(language).chars().count();
            assert!((2..=14).contains(&length), "{}", topic.name(language));
        }
    }
    assert_eq!(Topic::other().name(Language::PtBr), "Outros");
    assert_eq!(topic("com.waze.iphone", "Waze", &[6010]), "transport");
    assert_eq!(topic("com.example.x", "Banco Aurora", &[]), "finance");
    assert_eq!(topic("com.example.x", "Fazenda", &[6014]), "games");
    assert_eq!(topic("com.apple.Preferences", "Ajustes", &[]), "utilities");
    assert_eq!(topic("com.example.x", "?", &[]), "other");
}

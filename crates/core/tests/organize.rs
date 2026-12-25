//! Organizing by rules.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::{app, dict, folder, sample, state, text, web_clip, widget};
use griddo_core::{
    check::problems,
    device::{DeviceSession, InstalledApp},
    draft::Draft,
    error::CoreError,
    grid::GridSpec,
    item::{Item, ItemId},
    layout::{Entry, Layout},
    matcher::AppFacts,
    order::as_listed,
    organize::{self, OrganizeOptions, Style, Wishes},
    snapshot::Snapshot,
    topics::{Language, Topic},
};
use griddo_simulator::SimulatedIphone;
use plist::Value;
use pretty_assertions::assert_eq;
use proptest::prelude::*;

/// Organizes what nobody changed yet.
fn organize(
    snapshot: &Snapshot,
    apps: &[InstalledApp],
    grid: &GridSpec,
    wishes: &Wishes,
    options: &OrganizeOptions,
    language: Language,
) -> Result<Layout, CoreError> {
    let now = snapshot.layout();
    organize::organize(snapshot, now, apps, grid, wishes, options, language)
}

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

/// What the usual options suggest, in the order in which the iPhone would list it.
fn suggested(read: &Snapshot, wishes: &Wishes) -> Layout {
    let grid = GridSpec::default();
    let layout = organized(read, &[], &grid, wishes);
    check(read, &layout);
    as_listed(&layout, read, &grid)
}

fn apps(prefix: &str, count: usize) -> Vec<Value> {
    let names = (0..count).map(|n| format!("{prefix}{n}"));
    names.map(|name| app(&name, prefix)).collect()
}

fn numbered(prefix: &str, count: usize) -> Vec<ItemId> {
    let ids = (0..count).map(|n| format!("app:{prefix}{n}"));
    ids.map(ItemId::new).collect()
}

#[test]
fn widgets_stay_on_their_screen_when_the_daily_apps_do_not_fit_on_the_first() {
    let first = [vec![widget("M", "r", "R", "medium")], apps("day", 16)].concat();
    let second = [vec![widget("S", "r", "R", "small")], apps("work", 3)].concat();
    let read = Snapshot::from_raw(&state(vec![vec![], first, second, apps("rest", 2)]));
    // One more than there is room for.
    let wishes = Wishes {
        daily: [numbered("day", 16), numbered("rest", 1)].concat(),
        work: numbered("work", 3),
        ..Wishes::default()
    };

    let once = suggested(&read, &wishes);

    assert!(once.pages[1].contains(&Entry::item(ItemId::new("widget:S"))));
    let written = Snapshot::from_raw(&read.compose(&once).unwrap());
    assert_eq!(suggested(&written, &wishes), once);
}

#[test]
fn the_guessed_wishes_leave_the_first_screen_as_it_is() {
    let first = [apps("day", 16), vec![widget("M", "r", "R", "medium")]].concat();
    let read = Snapshot::from_raw(&state(vec![vec![], first, apps("rest", 5)]));

    let layout = suggested(&read, &Wishes::guess(&read, &[]));

    assert_eq!(layout.pages[0], read.layout().pages[0]);
}

#[test]
fn a_folder_that_lost_everything_to_the_wishes_takes_no_place() {
    let folder = folder("Trabalho", vec![apps("work", 1)]);
    let read = Snapshot::from_raw(&state(vec![vec![], vec![folder], apps("rest", 24)]));
    let wishes = Wishes {
        work: numbered("work", 1),
        ..Wishes::default()
    };
    let options = OrganizeOptions {
        keep_folders: true,
        smallest_folder: 99,
        ..OrganizeOptions::default()
    };

    let grid = GridSpec::default();
    let layout = organize(&read, &[], &grid, &wishes, &options, Language::PtBr).unwrap();

    let sizes: Vec<usize> = layout.pages.iter().map(Vec::len).collect();
    assert_eq!(sizes, [1, 24]);
}

#[test]
fn more_apps_of_a_subject_than_a_folder_holds_are_organized_too() {
    let mut lists = vec![vec![]];
    lists.extend(apps("zq", 170).chunks(24).map(<[Value]>::to_vec));
    lists[2].truncate(16);
    lists[2].push(widget("W", "a", "a", "medium"));
    let read = Snapshot::from_raw(&state(lists));
    let wishes = Wishes::default();

    let layout = suggested(&read, &wishes);

    let folder = layout.folders().next().unwrap();
    assert_eq!(folder.pages.concat().len(), 135);
    assert_eq!(screen_of_each_widget(&read, &layout), [1]);
    let again = Snapshot::from_raw(&read.compose(&layout).unwrap());
    let grid = GridSpec::default();
    for keep_folders in [false, true] {
        let options = OrganizeOptions {
            keep_folders,
            ..OrganizeOptions::default()
        };
        let layout = organize(&again, &[], &grid, &wishes, &options, Language::PtBr).unwrap();
        assert_eq!(&as_listed(&layout, &again, &grid), again.layout());
    }
}

#[test]
fn what_this_version_does_not_know_gets_a_screen_of_its_own() {
    let strange = dict([
        ("displayName", text("Novidade")),
        ("gridSize", text("huge")),
    ]);
    let read = Snapshot::from_raw(&state(vec![vec![], vec![strange], apps("rest", 3)]));
    let wishes = Wishes {
        daily: numbered("rest", 3),
        ..Wishes::default()
    };

    let layout = organized(&read, &[], &GridSpec::default(), &wishes);

    check(&read, &layout);
    let sizes: Vec<usize> = layout.pages.iter().map(Vec::len).collect();
    assert_eq!(sizes, [3, 1]);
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

/// Screens with widgets among apps, some of them below an empty place, and wishes with some apps.
fn any_day() -> impl Strategy<Value = (Snapshot, Wishes)> {
    let size = prop::sample::select(vec!["small", "medium", "large"]);
    let screen = prop::collection::vec(
        prop_oneof![1 => size.prop_map(Some), 4 => Just(None)],
        1..24,
    );
    let screens = prop::collection::vec(screen, 1..5);
    let picks = prop::collection::vec(0..60_usize, 0..40);
    (screens, picks.clone(), picks).prop_map(|(screens, daily, work)| {
        let mut count = 0;
        let mut lists = vec![vec![]];
        for screen in screens {
            let mut slots = 0;
            let mut list = Vec::new();
            for size in screen {
                count += 1;
                let more = match size {
                    None => 1,
                    Some("small") => 4,
                    Some("medium") => 8,
                    Some(_) => 16,
                };
                if slots + more > 24 {
                    continue;
                }
                slots += more;
                list.push(match size {
                    None => app(&format!("a{count}"), &format!("App {count}")),
                    Some(size) => widget(&format!("W{count}"), "w", "kind", size),
                });
            }
            lists.push(list);
        }
        let read = Snapshot::from_raw(&state(lists));
        let ids = read.layout().item_ids().cloned();
        let apps: Vec<_> = ids.filter(|id| id.as_str().starts_with("app:")).collect();
        let named = |picks: Vec<usize>| {
            let apps = picks.iter().filter_map(|pick| apps.get(*pick).cloned());
            apps.collect()
        };
        let wishes = Wishes {
            dock: vec![],
            daily: named(daily),
            work: named(work),
        };
        (read, wishes)
    })
}

fn screen_of_each_widget(read: &Snapshot, layout: &Layout) -> Vec<usize> {
    let widgets = read.items().filter(|item| item.kind().is_widget());
    let screen = |item: &Item| {
        let entry = Entry::item(item.id().clone());
        let mut pages = layout.pages.iter();
        pages.position(|page| page.contains(&entry)).unwrap()
    };
    widgets.map(screen).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn organizing_keeps_the_widgets_and_doing_it_again_changes_nothing((read, wishes) in any_day()) {
        let grid = GridSpec::default();
        let cells = Draft::new(read.clone(), grid.clone()).cells();
        prop_assume!(cells.iter().flatten().all(Option::is_some));
        for style in [Style::Routine, Style::Subject, Style::Minimal] {
            let options = OrganizeOptions { style, ..OrganizeOptions::default() };
            let again = |read: &Snapshot| {
                let layout = organize(read, &[], &grid, &wishes, &options, Language::PtBr).unwrap();
                as_listed(&layout, read, &grid)
            };

            let once = again(&read);

            check(&read, &once);
            let before = screen_of_each_widget(&read, read.layout());
            let after = screen_of_each_widget(&read, &once);
            let is_earlier = |(after, before): (&usize, &usize)| after <= before;
            prop_assert!(after.iter().zip(&before).all(is_earlier), "{before:?} {after:?}");
            let written = Snapshot::from_raw(&read.compose(&once).unwrap());
            prop_assert_eq!(drawn(&written, &again(&written)), drawn(&read, &once), "{:?}", style);
        }
    }
}

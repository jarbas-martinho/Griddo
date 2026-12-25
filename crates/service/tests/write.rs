//! Sending the draft to the iPhone and going back.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::{
    Desk, app, move_to_last_screen, screens_of, with_an_update, with_the_last_of_a_stack,
    without_item,
};
use griddo_core::{
    backup::{BackupId, BackupReason},
    compare::{Change, Spot},
    device::{DeviceId, DeviceSession},
    edit::{Edit, Picked, Place},
    item::{ItemId, ItemKind},
    layout::{Entry, Layout},
    raw::RawIconState,
    snapshot::Snapshot,
    write::WriteStep,
};
use griddo_service::{Event, Home, WriteOutcome};
use griddo_simulator::{Fault, SimulatedIphone};
use plist::Value;
use pretty_assertions::assert_eq;

const FLASHLIGHT: &str = "com.example.lanternapro";
const MAPS: &str = "com.apple.Maps";
const QR: &str = "com.example.leitordeqr";
const WAZE: &str = "com.waze.iphone";

/// An open iPhone with one app moved in the draft.
async fn desk_with_a_change() -> Desk {
    let desk = Desk::new();
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    desk.service.edit(edit, false).await.unwrap();
    desk
}

#[tokio::test]
async fn a_proposal_tells_everything_before_the_person_decides() {
    let desk = desk_with_a_change().await;

    let proposal = desk.service.propose().await.unwrap();

    assert_eq!(proposal.changes.len(), 1);
    assert_eq!(proposal.widgets.len(), 3);
    let coming_back = proposal.coming_back.iter();
    let mut names: Vec<&str> = coming_back.map(|app| app.name.as_str()).collect();
    names.sort_unstable();
    let expected = ["Clube de Vinhos", "Loja de Sapatos", "Quiz da Firma"];
    assert_eq!(names, expected);
}

#[tokio::test(start_paused = true)]
async fn the_screens_of_a_proposal_are_what_the_iphone_shows_in_the_end() {
    let desk = desk_with_a_change().await;
    let proposal = desk.service.propose().await.unwrap();

    let written = desk.service.write(proposal.fingerprint).await.unwrap();

    let known = |id: &ItemId| proposal.coming_back.iter().any(|app| app.id == *id);
    // An app of iOS comes back too, and nothing told about it before.
    let came_back = written.aftermath.came_back.into_iter();
    let surprises = came_back.filter(|id| !known(id));
    let surprises: Vec<Entry> = surprises.map(Entry::item).collect();
    assert_eq!(surprises.len(), 1);
    let mut now = written.home.now.layout;
    let last = now.pages.last_mut().unwrap();
    last.retain(|entry| !surprises.contains(entry));
    assert_eq!(proposal.after.layout, now);
}

#[tokio::test]
async fn what_comes_back_goes_on_to_a_new_screen_when_the_last_one_is_full() {
    let desk = Desk::new();
    for n in 0..30 {
        let id = format!("com.example.extra{n}");
        desk.iphone.add_to_library(&id, "Extra");
    }
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    desk.service.edit(edit, false).await.unwrap();

    let proposal = desk.service.propose().await.unwrap();

    let after = proposal.after;
    assert_eq!(proposal.coming_back.len(), 33);
    assert!(after.layout.pages.len() > home.now.layout.pages.len());
    assert!(after.cells.iter().flatten().all(Option::is_some));
    let last = after.layout.pages.last().unwrap().last();
    assert_eq!(last, Some(&Entry::item(app("com.example.extra29"))));
}

#[tokio::test]
async fn nothing_is_written_without_the_approval_of_that_very_proposal() {
    let desk = desk_with_a_change().await;
    let write = async |fingerprint: &str| {
        let failure = desk.service.write(fingerprint.to_owned()).await;
        assert_eq!(failure.unwrap_err().code, "write.notApproved");
    };

    write("").await;
    let proposal = desk.service.propose().await.unwrap();
    write("another").await;
    desk.service.undo().await.unwrap();
    desk.service.redo().await.unwrap();
    write(&proposal.fingerprint).await;

    assert_eq!(desk.iphone.writes(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_write_shows_what_the_iphone_has_now() {
    let desk = desk_with_a_change().await;
    let mut events = desk.service.events();
    let proposal = desk.service.propose().await.unwrap();

    let written = desk.service.write(proposal.fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Done);
    assert_eq!(written.backup.reason, BackupReason::Opened);
    let home = &written.home;
    let copy = home.copy.as_ref().unwrap();
    assert_eq!(copy.reason, BackupReason::AfterWrite);
    assert!(!home.draft.changed && !home.draft.can_undo);
    assert_eq!(screens_of(&home.draft.layout, WAZE), [4]);
    assert_eq!(written.aftermath.came_back.len(), 4);
    let is_shown = |id: &ItemId| home.items.iter().any(|item| item.id == *id);
    assert!(written.aftermath.came_back.iter().all(is_shown));
    let mut steps = Vec::new();
    while let Ok(Event::Write { step }) = events.try_recv() {
        steps.push(step);
    }
    let expected = [WriteStep::Reading, WriteStep::Copying, WriteStep::Writing];
    assert_eq!(steps[..3], expected);
    assert_eq!(steps[3], WriteStep::Checking { read: 1 });
}

#[tokio::test(start_paused = true)]
async fn tells_that_the_iphone_is_being_changed_until_the_write_ends() {
    let desk = Desk::with([SimulatedIphone::demo(Duration::from_millis(1)).into_shared()]);
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    desk.service.edit(edit, false).await.unwrap();
    let fingerprint = desk.service.propose().await.unwrap().fingerprint;
    desk.service.write(String::new()).await.unwrap_err();
    assert!(!desk.service.is_changing());

    let mut events = desk.service.events();
    let writing = desk.service.write(fingerprint);
    let looking = async {
        let first = events.recv().await.unwrap();
        (first, desk.service.is_changing())
    };
    let (written, (first, during)) = tokio::join!(writing, looking);

    written.unwrap();
    let step = WriteStep::Reading;
    assert_eq!((first, during), (Event::Write { step }, true));
    assert!(!desk.service.is_changing());
}

#[tokio::test(start_paused = true)]
async fn a_write_that_fails_ends_the_change_too() {
    let desk = desk_with_a_change().await;
    desk.iphone.add_fault(Fault::Locked);
    let fingerprint = desk.service.propose().await.unwrap().fingerprint;

    desk.service.write(fingerprint).await.unwrap_err();

    assert!(!desk.service.is_changing());
}

#[tokio::test(start_paused = true)]
async fn the_same_yes_is_good_after_unlocking_the_iphone() {
    let desk = desk_with_a_change().await;
    desk.iphone.add_fault(Fault::Locked);
    let fingerprint = desk.service.propose().await.unwrap().fingerprint;

    let failure = desk.service.write(fingerprint.clone()).await.unwrap_err();
    desk.iphone.clear_faults();
    let written = desk.service.write(fingerprint).await.unwrap();

    assert_eq!(failure.code, "device.locked");
    assert_eq!(written.outcome, WriteOutcome::Done);
}

#[tokio::test(start_paused = true)]
async fn the_same_yes_is_good_after_the_cable_goes_out_and_comes_back() {
    let desk = desk_with_a_change().await;
    let fingerprint = desk.service.propose().await.unwrap().fingerprint;

    desk.plug_again();
    let written = desk.service.write(fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Done);
    assert_eq!(desk.iphone.writes(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_write_without_an_answer_is_checked_and_never_sent_again() {
    let desk = desk_with_a_change().await;
    desk.iphone.add_fault(Fault::ComesBackAfterWrite);
    let fingerprint = desk.service.propose().await.unwrap().fingerprint;

    let written = desk.service.write(fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Done);
    assert_eq!(desk.iphone.writes(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_ignored_write_keeps_the_draft_with_every_step() {
    let desk = desk_with_a_change().await;
    let edit = place_on_the_first_screen(&app(MAPS), 0);
    desk.service.edit(edit, false).await.unwrap();
    desk.iphone.add_fault(Fault::IgnoresWrites);
    let proposal = desk.service.propose().await.unwrap();

    let written = desk.service.write(proposal.fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Ignored);
    assert!(written.home.draft.changed);
    assert_eq!(screens_of(&written.home.draft.layout, WAZE), [4]);
    let undone = desk.service.undo().await.unwrap();
    assert!(undone.changed && undone.can_undo);
    let undone = desk.service.undo().await.unwrap();
    assert!(!undone.changed && !undone.can_undo);
}

#[tokio::test(start_paused = true)]
async fn a_different_result_says_what_is_not_as_asked() {
    let desk = desk_with_a_change().await;
    desk.iphone.add_fault(Fault::MovesTheLastItem);
    let proposal = desk.service.propose().await.unwrap();

    let written = desk.service.write(proposal.fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Different);
    assert!(!written.differences.is_empty());
    assert_eq!(written.aftermath.missing, [] as [String; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_widget_that_the_iphone_puts_elsewhere_on_its_screen_is_told() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let Entry::Item { id } = home.draft.layout.pages[0][0].clone() else {
        panic!("the first screen starts with a widget");
    };
    let picked = vec![Picked::Item { id: id.clone() }];
    let (screen, index) = (0, 12);
    let to = Place::Screen { screen, index };
    let edit = Edit::Move { picked, to };
    desk.service.edit(edit, false).await.unwrap();
    desk.iphone.add_fault(Fault::PutsWidgetsFirst);
    let fingerprint = desk.service.propose().await.unwrap().fingerprint;

    let written = desk.service.write(fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Done);
    assert_eq!(written.aftermath.adjusted, [0]);
    assert_eq!(written.differences, []);
    assert_eq!(written.aftermath.reset, []);
    assert!(!written.home.draft.changed);
    let widgets = &written.home.draft.layout.pages[0][..2];
    assert!(widgets.contains(&Entry::item(id)));
}

#[tokio::test(start_paused = true)]
async fn a_widget_that_the_iphone_puts_back_where_it_was_is_not_asked_for_again() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let write = async |screen, name, index| {
        let edit = place_on(screen, &widget_named(&home, name), index);
        desk.service.edit(edit, false).await.unwrap();
        let proposal = desk.service.propose().await.unwrap();
        desk.service.write(proposal.fingerprint).await.unwrap()
    };
    write(0, "Tempo", 12).await;
    desk.iphone.add_fault(Fault::PutsWidgetsFirst);

    // The one of the other screen moves too, without being asked to.
    let written = write(3, "Blocos 3D", 8).await;

    assert_eq!(written.outcome, WriteOutcome::Done);
    assert_eq!(written.aftermath.adjusted, [0, 3]);
    assert!(!written.home.draft.changed);
}

#[tokio::test(start_paused = true)]
async fn a_widget_that_left_the_screens_is_told() {
    let desk = desk_with_a_change().await;
    desk.iphone.add_fault(Fault::LosesAWidget);
    let fingerprint = desk.service.propose().await.unwrap().fingerprint;

    let written = desk.service.write(fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Different);
    assert_eq!(written.aftermath.missing, ["Tempo"]);
    assert_eq!(written.aftermath.reset, []);
}

#[tokio::test(start_paused = true)]
async fn a_lost_widget_leaves_nothing_to_ask_for() {
    for nobody_saw in [false, true] {
        let desk = Desk::new();
        let home = desk.connect().await;
        let mut items = home.items.iter();
        let stack = items.find(|item| item.kind == ItemKind::WidgetStack);
        let place = async |index| {
            let edit = place_on_the_first_screen(&stack.unwrap().id, index);
            desk.service.edit(edit, false).await.unwrap();
        };
        place(12).await;
        let proposal = desk.service.propose().await.unwrap();
        desk.service.write(proposal.fingerprint).await.unwrap();
        place(6).await;
        // It loses another widget, and puts this one in a third place.
        desk.iphone.add_fault(Fault::LosesAWidget);
        desk.iphone.add_fault(Fault::PutsWidgetsFirst);

        let (home, missing) = if nobody_saw {
            let home = home_after_a_pulled_cable(&desk, Fault::DropsAfterWrite).await;
            let missing = home.aftermath.clone().unwrap().missing;
            (home, missing)
        } else {
            let proposal = desk.service.propose().await.unwrap();
            let written = desk.service.write(proposal.fingerprint).await.unwrap();
            (written.home, written.aftermath.missing)
        };

        assert_eq!(missing, ["Tempo"], "{nobody_saw}");
        assert!(!home.draft.changed, "{nobody_saw}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_widget_that_lost_what_was_chosen_in_it_is_told() {
    let desk = desk_with_a_change().await;
    desk.iphone.add_fault(Fault::ResetsWidgets);
    let fingerprint = desk.service.propose().await.unwrap().fingerprint;

    let written = desk.service.write(fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Done);
    let reset = &written.aftermath.reset;
    let mut items = written.home.items.iter();
    let weather = items.find(|item| item.id == reset[0]).unwrap();
    assert_eq!((weather.name.as_str(), reset.len()), ("Tempo", 1));
}

/// Writes the draft with the cable being pulled, before or after the screens arrive, and then reads
/// the iPhone again.
async fn home_after_a_pulled_cable(desk: &Desk, fault: Fault) -> Home {
    desk.iphone.add_fault(fault);
    let proposal = desk.service.propose().await.unwrap();
    let failure = desk.service.write(proposal.fingerprint).await.unwrap_err();
    assert_eq!(failure.code, "write.unconfirmed");
    desk.iphone.clear_faults();
    desk.iphone.set_connected(true);
    desk.service.refresh().await.unwrap()
}

#[tokio::test(start_paused = true)]
async fn after_a_pulled_cable_the_next_read_tells_whether_it_was_written() {
    for (fault, arrived) in [
        (Fault::DropsAfterWrite, true),
        (Fault::DropsBeforeWrite, false),
    ] {
        let desk = desk_with_a_change().await;

        let home = home_after_a_pulled_cable(&desk, fault).await;

        assert_eq!(home.draft.changed, !arrived);
        assert_eq!(screens_of(&home.draft.layout, WAZE), [4]);
        let came_back = home.aftermath.map(|aftermath| aftermath.came_back.len());
        assert_eq!(came_back, arrived.then_some(4));
    }
}

#[tokio::test(start_paused = true)]
async fn what_a_write_took_from_the_screens_is_told_even_when_nobody_saw_its_end() {
    let desk = desk_with_a_change().await;
    assert_eq!(desk.connect().await.aftermath, None);
    desk.iphone.add_fault(Fault::LosesAWidget);

    let home = home_after_a_pulled_cable(&desk, Fault::DropsAfterWrite).await;

    assert!(!home.draft.changed);
    assert_eq!(home.aftermath.unwrap().missing, ["Tempo"]);
    // It is told until another write ends in front of the person.
    let home = desk.connect().await;
    assert_eq!(home.aftermath.as_ref().unwrap().missing, ["Tempo"]);
    let edit = move_to_last_screen(&home, FLASHLIGHT);
    desk.service.edit(edit, false).await.unwrap();
    let proposal = desk.service.propose().await.unwrap();
    let written = desk.service.write(proposal.fingerprint).await.unwrap();
    assert_eq!(written.home.aftermath, None);
}

#[tokio::test(start_paused = true)]
async fn a_widget_that_forgot_its_city_in_a_write_that_nobody_saw_end_is_told_too() {
    let desk = desk_with_a_change().await;
    desk.iphone.add_fault(Fault::ResetsWidgets);

    let home = home_after_a_pulled_cable(&desk, Fault::DropsAfterWrite).await;

    let reset = home.aftermath.as_ref().unwrap().reset.clone();
    assert_eq!(reset, [widget_named(&home, "Tempo")]);
}

#[tokio::test(start_paused = true)]
async fn an_app_that_was_removed_since_is_not_something_that_a_write_took() {
    let desk = desk_with_a_change().await;
    home_after_a_pulled_cable(&desk, Fault::DropsAfterWrite).await;
    let plan = desk.service.plan_removal(vec![QR.into()], Vec::new()).await;
    let fingerprint = plan.unwrap().fingerprint;

    let removed = desk.service.remove(fingerprint).await.unwrap();

    let aftermath = removed.home.unwrap().aftermath.unwrap();
    assert_eq!(aftermath.missing, [] as [String; 0]);
}

/// An iPhone with two equal things, each on a screen of its own with an app, and one more app on a
/// third screen. In the draft, the first of the two goes to the beginning of the last screen.
async fn desk_with_the_first_of_two_equals_moved(twins: [Value; 2]) -> Desk {
    let [one, other] = twins;
    let screens = [
        vec![],
        vec![one, icon("a")],
        vec![other, icon("b")],
        vec![icon("c")],
    ];
    let screens = Value::Array(screens.into_iter().map(Value::Array).collect());
    let screens = RawIconState::from_value(screens).unwrap();
    let desk = Desk::with([SimulatedIphone::with_screens(screens).into_shared()]);
    let home = desk.service.connect(equals_id()).await.unwrap();
    let Entry::Item { id } = home.draft.layout.pages[0][0].clone() else {
        panic!("the first screen starts with one of them");
    };
    let picked = vec![Picked::Item { id }];
    let (screen, index) = (2, 0);
    let to = Place::Screen { screen, index };
    let edit = Edit::Move { picked, to };
    desk.service.edit(edit, false).await.unwrap();
    desk
}

fn equals_id() -> DeviceId {
    DeviceId::new("SIMULATED-0000")
}

fn icon(bundle_id: &str) -> Value {
    fields([
        ("bundleIdentifier", bundle_id),
        ("displayIdentifier", bundle_id),
        ("displayName", bundle_id),
    ])
}

fn widget(id: &str, city: &str) -> Value {
    fields([
        ("containerBundleIdentifier", "com.example.weather"),
        ("displayIdentifier", id),
        ("elementType", "widget"),
        ("gridSize", "small"),
        ("iconType", "custom"),
        ("userSelectedElementIdentifier", city),
        ("widgetIdentifier", "com.example.weather"),
    ])
}

/// The same thing with another value in one field.
fn with(mut item: Value, key: &str, value: &str) -> Value {
    let fields = item.as_dictionary_mut().unwrap();
    fields.insert(key.to_owned(), value.into());
    item
}

fn fields<const N: usize>(fields: [(&str, &str); N]) -> Value {
    let fields = fields.map(|(key, value)| (key.to_owned(), Value::from(value)));
    Value::Dictionary(fields.into_iter().collect())
}

#[tokio::test(start_paused = true)]
async fn equal_things_that_arrived_before_the_cable_was_pulled_are_not_a_change() {
    let widgets = [widget("1", "Rome"), widget("2", "Paris")];
    for (twins, renews) in [
        ([icon("twin"), icon("twin")], false),
        (widgets.clone(), false),
        (widgets, true),
    ] {
        let desk = desk_with_the_first_of_two_equals_moved(twins).await;
        if renews {
            desk.iphone.add_fault(Fault::RenewsWidgets);
        }

        let home = home_after_a_pulled_cable(&desk, Fault::DropsAfterWrite).await;

        assert!(!home.draft.changed);
        assert_eq!(home.draft.layout, home.now.layout);
    }
}

#[tokio::test(start_paused = true)]
async fn equal_widgets_that_arrived_do_not_change_places_when_something_else_did_not() {
    let widgets = [widget("1", "Rome"), widget("2", "Paris")];
    let desk = desk_with_the_first_of_two_equals_moved(widgets).await;
    desk.iphone.add_fault(Fault::RenewsWidgets);
    desk.iphone.add_fault(Fault::MovesTheLastItem);
    let proposal = desk.service.propose().await.unwrap();
    let written = desk.service.write(proposal.fingerprint).await.unwrap();
    assert_eq!(written.outcome, WriteOutcome::Different);

    let still_asked = desk.service.propose().await.unwrap().changes;

    let from = Spot::Screen { screen: 3 };
    let to = Spot::Screen { screen: 2 };
    let item = app("c");
    assert_eq!(still_asked, [Change::ItemMoved { item, from, to }]);
}

#[tokio::test(start_paused = true)]
async fn the_same_is_true_when_nobody_saw_the_end_of_the_write() {
    let widgets = [widget("1", "Rome"), widget("2", "Paris")];
    for twins in [widgets, [icon("twin"), icon("twin")]] {
        let desk = desk_with_the_first_of_two_equals_moved(twins).await;
        desk.iphone.add_fault(Fault::RenewsWidgets);
        desk.iphone.add_fault(Fault::MovesTheLastItem);
        home_after_a_pulled_cable(&desk, Fault::DropsAfterWrite).await;

        let still_asked = desk.service.propose().await.unwrap().changes;

        let from = Spot::Screen { screen: 3 };
        let to = Spot::Screen { screen: 2 };
        let item = app("c");
        assert_eq!(still_asked, [Change::ItemMoved { item, from, to }]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_copy_goes_to_the_draft_and_the_person_writes_it() {
    let desk = desk_with_a_change().await;
    let proposal = desk.service.propose().await.unwrap();
    let written = desk.service.write(proposal.fingerprint).await.unwrap();
    let writes = desk.iphone.writes();

    let restored = desk.service.restore(written.backup.id).await.unwrap();

    assert_eq!(desk.iphone.writes(), writes);
    assert_eq!(screens_of(&restored.draft.layout, WAZE), [0]);
    assert_eq!(restored.gone, [] as [String; 0]);
    let wine = app("com.example.clubedevinhos");
    assert!(restored.added.contains(&wine), "{:?}", restored.added);
    let undone = desk.service.undo().await.unwrap();
    assert_eq!(undone.layout, written.home.draft.layout);
}

#[tokio::test(start_paused = true)]
async fn a_copy_can_be_seen_before_it_goes_to_the_draft() {
    let desk = desk_with_a_change().await;
    let proposal = desk.service.propose().await.unwrap();
    let written = desk.service.write(proposal.fingerprint).await.unwrap();
    let id = written.backup.id;

    let look = desk.service.look_at_backup(id.clone()).await.unwrap();
    let draft = desk.service.refresh().await.unwrap().draft;
    let restored = desk.service.restore(id).await.unwrap();

    assert_eq!(draft, written.home.draft);
    assert_eq!(screens_of(&look.screens.layout, WAZE), [0]);
    assert_eq!(look.screens.layout, restored.draft.layout);
    assert_eq!(look.screens.cells, restored.draft.cells);
    assert_eq!((look.gone, look.added), (restored.gone, restored.added));
}

/// The id of the widget with this name.
fn widget_named(home: &Home, name: &str) -> ItemId {
    let mut items = home.items.iter();
    let widget = items.find(|item| item.kind == ItemKind::Widget && item.name == name);
    widget.unwrap().id.clone()
}

#[tokio::test]
async fn a_copy_tells_what_left_the_iphone_from_what_only_left_the_screens() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let copy = home.copy.as_ref().unwrap().id.clone();
    let weather = widget_named(&home, "Tempo");
    for id in [weather, app(MAPS), app(FLASHLIGHT)] {
        desk.iphone.set_screens(without_item(&desk.iphone, &id));
    }
    let plan = desk.service.plan_removal(vec![QR.into()], Vec::new()).await;
    let fingerprint = plan.unwrap().fingerprint;
    desk.service.remove(fingerprint).await.unwrap();

    let look = desk.service.look_at_backup(copy.clone()).await.unwrap();
    let restored = desk.service.restore(copy).await.unwrap();

    assert_eq!(look.gone, ["Leitor de QR"]);
    assert_eq!(look.away, ["Tempo", "Lanterna Pro", "Mapas"]);
    assert_eq!((look.gone, look.away), (restored.gone, restored.away));
}

/// The id of the only stack of the demonstration.
fn the_stack(home: &Home) -> ItemId {
    let mut items = home.items.iter();
    let stack = items.find(|item| item.kind == ItemKind::WidgetStack);
    stack.unwrap().id.clone()
}

#[tokio::test]
async fn a_copy_names_only_the_widget_that_left_a_stack() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let copy = home.copy.as_ref().unwrap().id.clone();
    let screens = with_the_last_of_a_stack(&desk.iphone, &the_stack(&home));
    desk.iphone.set_screens(screens);
    desk.service.refresh().await.unwrap();

    let look = desk.service.look_at_backup(copy).await.unwrap();

    assert_eq!(look.away, ["Calendário"]);
    assert_eq!(look.added, []);
}

#[tokio::test(start_paused = true)]
async fn only_the_widget_that_left_a_stack_is_told_and_not_when_its_app_was_removed() {
    // The calendar is part of iOS, so here an app that is not on the iPhone any more passes for it.
    for (calendar, told) in [
        ("com.apple.mobilecal", vec!["Calendário"]),
        ("com.example.calendar", vec![]),
    ] {
        let desk = Desk::new();
        let screens = String::from_utf8(desk.iphone.screens().to_plist_bytes().unwrap());
        let screens = screens.unwrap().replace("com.apple.mobilecal", calendar);
        let screens = RawIconState::from_plist_bytes(screens.as_bytes()).unwrap();
        desk.iphone.set_screens(screens);
        let home = desk.connect().await;
        let edit = move_to_last_screen(&home, WAZE);
        desk.service.edit(edit, false).await.unwrap();
        home_after_a_pulled_cable(&desk, Fault::DropsAfterWrite).await;
        let screens = with_the_last_of_a_stack(&desk.iphone, &the_stack(&home));
        desk.iphone.set_screens(screens);

        let home = desk.service.refresh().await.unwrap();

        assert_eq!(home.aftermath.unwrap().missing, told, "{calendar}");
    }
}

#[tokio::test]
async fn a_copy_says_when_the_iphone_is_already_like_it() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let copy = home.copy.unwrap().id;
    let is_same = async || {
        let look = desk.service.look_at_backup(copy.clone()).await;
        look.unwrap().same
    };

    assert!(is_same().await);
    // The draft is not what counts.
    let edit = move_to_last_screen(&desk.connect().await, WAZE);
    desk.service.edit(edit, false).await.unwrap();
    assert!(is_same().await);

    let mut lists = desk.iphone.screens().to_value().into_array().unwrap();
    lists.swap(1, 2);
    let swapped = RawIconState::from_value(Value::Array(lists)).unwrap();
    desk.iphone.set_screens(swapped);
    desk.service.refresh().await.unwrap();
    assert!(!is_same().await);
}

/// An iPhone with a widget over four apps, and the copy of its screens. Then the person pulls the
/// widget down and leaves a whole row empty over it.
async fn desk_with_an_empty_row() -> (Desk, BackupId) {
    let apps = ["a", "b", "c", "d"].map(icon);
    let medium = with(widget("1", "Rome"), "gridSize", "medium");
    let screens = |first: Vec<Value>| {
        let lists = [vec![], first].map(Value::Array);
        RawIconState::from_value(Value::Array(lists.to_vec())).unwrap()
    };
    let over = screens([vec![medium.clone()], apps.to_vec()].concat());
    let under = screens([apps.to_vec(), vec![medium]].concat());
    let desk = Desk::with([SimulatedIphone::with_screens(over).into_shared()]);
    let home = desk.service.connect(equals_id()).await.unwrap();
    desk.iphone.set_screens(under);
    desk.service.refresh().await.unwrap();
    (desk, home.copy.unwrap().id)
}

#[tokio::test(start_paused = true)]
async fn a_copy_without_the_empty_places_of_the_iphone_can_be_written() {
    let (desk, copy) = desk_with_an_empty_row().await;

    let look = desk.service.look_at_backup(copy.clone()).await.unwrap();
    let restored = desk.service.restore(copy.clone()).await.unwrap();
    let proposal = desk.service.propose().await.unwrap();
    let written = desk.service.write(proposal.fingerprint).await.unwrap();

    assert!(!look.same && restored.draft.changed);
    let at = Spot::Screen { screen: 0 };
    assert_eq!(proposal.changes, [Change::Reordered { at }]);
    assert_eq!(written.outcome, WriteOutcome::Done);
    assert!(!written.home.draft.changed);
    assert!(desk.service.look_at_backup(copy).await.unwrap().same);
}

#[tokio::test(start_paused = true)]
async fn a_change_of_empty_places_is_kept_until_the_iphone_has_it() {
    for (fault, arrived) in [
        (Fault::DropsAfterWrite, true),
        (Fault::DropsBeforeWrite, false),
    ] {
        let (desk, copy) = desk_with_an_empty_row().await;
        desk.service.restore(copy).await.unwrap();
        home_after_a_pulled_cable(&desk, fault).await;
        desk.iphone.set_screens(with_an_update(&desk.iphone, "a"));

        let home = desk.service.refresh().await.unwrap();

        assert_eq!(home.draft.changed, !arrived);
        assert_eq!(desk.service.propose().await.is_ok(), !arrived);
    }
}

#[tokio::test(start_paused = true)]
async fn a_change_that_is_taken_back_leaves_nothing_to_write() {
    for was_ignored in [false, true] {
        let (desk, _) = desk_with_an_empty_row().await;
        let place = async |index| {
            let edit = place_on_the_first_screen(&app("a"), index);
            desk.service.edit(edit, false).await.unwrap().changed
        };
        assert!(place(3).await);
        let home = if was_ignored {
            desk.iphone.add_fault(Fault::IgnoresWrites);
            let proposal = desk.service.propose().await.unwrap();
            let written = desk.service.write(proposal.fingerprint).await.unwrap();
            assert_eq!(written.outcome, WriteOutcome::Ignored);
            written.home
        } else {
            desk.iphone.set_screens(with_an_update(&desk.iphone, "b"));
            desk.service.refresh().await.unwrap()
        };
        assert!(home.draft.changed);

        // The empty places of the iPhone were never what the person was asking about.
        assert!(!place(0).await, "{was_ignored}");
    }
}

#[tokio::test]
async fn a_widget_that_changed_places_in_the_draft_is_kept_after_a_new_read() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let edit = place_on_the_first_screen(&widget_named(&home, "Tempo"), 12);
    let draft = desk.service.edit(edit, false).await.unwrap();
    assert!(draft.changed);

    desk.iphone.set_screens(with_an_update(&desk.iphone, WAZE));
    let home = desk.service.refresh().await.unwrap();

    assert!(home.draft.changed);
    assert_eq!(home.draft.layout, draft.layout);
}

fn place_on_the_first_screen(id: &ItemId, index: usize) -> Edit {
    place_on(0, id, index)
}

fn place_on(screen: usize, id: &ItemId, index: usize) -> Edit {
    let picked = vec![Picked::Item { id: id.clone() }];
    let to = Place::Screen { screen, index };
    Edit::Move { picked, to }
}

#[tokio::test]
async fn a_draft_that_was_never_sent_is_kept_when_its_widget_is_moved_on_the_iphone() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let id = widget_named(&home, "Tempo");
    let place = async |index| {
        let edit = place_on_the_first_screen(&id, index);
        desk.service.edit(edit, false).await.unwrap()
    };
    let read = Snapshot::from_raw(&desk.iphone.screens());
    let by_hand = read.compose(&place(4).await.layout).unwrap();
    desk.service.undo().await.unwrap();
    let draft = place(12).await;

    desk.iphone.set_screens(by_hand);
    let home = desk.service.refresh().await.unwrap();

    // The iPhone was not asked for anything yet, so this is not its answer.
    assert!(home.draft.changed);
    assert_eq!(home.draft.layout, draft.layout);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_left_to_ask_when_a_slow_iphone_puts_a_widget_elsewhere() {
    let desk = desk_with_a_change().await;
    let home = desk.service.refresh().await.unwrap();
    let edit = place_on_the_first_screen(&widget_named(&home, "Tempo"), 12);
    desk.service.edit(edit, false).await.unwrap();
    let proposal = desk.service.propose().await.unwrap();
    // More reads than the patience of a write.
    desk.iphone.add_fault(Fault::TakesReads(30));
    desk.iphone.add_fault(Fault::PutsWidgetsFirst);
    let written = desk.service.write(proposal.fingerprint).await.unwrap();
    assert_eq!(written.outcome, WriteOutcome::Ignored);
    assert!(written.home.draft.changed);

    for _ in 0..30 {
        desk.iphone.read_icon_state().await.unwrap();
    }
    let home = desk.service.refresh().await.unwrap();

    assert_ne!(home.now.layout, written.home.now.layout);
    assert!(!home.draft.changed);
}

#[tokio::test(start_paused = true)]
async fn what_was_changed_after_a_write_that_nobody_saw_end_is_still_asked_for() {
    let desk = desk_with_a_change().await;
    let home = desk.service.refresh().await.unwrap();
    let id = widget_named(&home, "Tempo");
    let proposal = desk.service.propose().await.unwrap();
    desk.iphone.add_fault(Fault::DropsAfterWrite);
    let failure = desk.service.write(proposal.fingerprint).await.unwrap_err();
    assert_eq!(failure.code, "write.unconfirmed");
    let edit = place_on_the_first_screen(&id, 12);
    assert!(desk.service.edit(edit, false).await.unwrap().changed);

    desk.iphone.clear_faults();
    desk.plug_again();
    let home = desk.connect().await;

    assert!(home.draft.changed);
    let first = |layout: &Layout| layout.pages[0].clone();
    assert_ne!(first(&home.draft.layout), first(&home.now.layout));
}

#[tokio::test]
async fn a_file_of_the_original_script_becomes_a_copy() {
    let desk = Desk::new();
    desk.connect().await;
    let file = desk.iphone.screens().to_plist_bytes().unwrap();

    let backup = desk.service.import_backup(file.into()).await.unwrap();

    assert_eq!(backup.reason, BackupReason::Imported);
    let list = desk.service.backups().await.unwrap();
    assert_eq!(list.backups.len(), 2);
    let folder = desk.folder.path().to_string_lossy();
    assert!(list.folder.starts_with(&*folder));
}

#[tokio::test]
async fn the_person_can_make_a_copy_at_any_time() {
    let desk = Desk::new();
    desk.connect().await;

    let backup = desk.service.save_backup().await.unwrap();

    assert_eq!(backup.reason, BackupReason::Asked);
}

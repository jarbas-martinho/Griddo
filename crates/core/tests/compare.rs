//! What an iPhone may do on its own after a write, and what it may not.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, chosen, chosen_as, folder, stack, state, widget};
use griddo_core::{
    compare::{Change, Outcome, Spot, answer, arrived, outcome},
    item::ItemId,
    snapshot::Snapshot,
};
use plist::Value;
use pretty_assertions::assert_eq;

/// What is seen when the screens that were asked for are followed by other things.
fn after(screens: Vec<Vec<Value>>) -> Outcome {
    let before = Snapshot::from_raw(&state(vec![vec![], vec![app("a", "A"), app("b", "B")]]));
    let mut lists = vec![Vec::new()];
    lists.extend(screens);
    let after = Snapshot::from_raw(&state(lists));
    outcome(before.layout(), &before, &after)
}

fn ids(ids: &[&str]) -> Vec<ItemId> {
    let ids = ids.iter().map(|id| ItemId::new(format!("app:{id}")));
    ids.collect()
}

/// Whether everything is as asked, the place of each widget too.
fn is_exact(outcome: &Outcome) -> bool {
    outcome.is_as_asked() && outcome.adjusted.is_empty()
}

#[test]
fn apps_of_the_library_may_come_after_everything_else() {
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|id| app(id, id));

    let same_screen = after(vec![vec![a.clone(), b.clone(), c.clone(), d.clone()]]);
    assert!(same_screen.is_as_asked());
    assert_eq!(same_screen.came_back, ids(&["c", "d"]));

    let new_screens = after(vec![vec![a, b, c], vec![d]]);
    assert!(new_screens.is_as_asked());
    assert_eq!(new_screens.came_back, ids(&["c", "d"]));
}

#[test]
fn apps_of_the_library_may_fill_the_gap_before_a_widget() {
    let [small, wide] = ["small", "medium"].map(|size| widget(size, "a", "kind", size));
    let [b, c] = ["b", "c"].map(|id| app(id, id));
    let in_a_gap = seen(
        vec![small.clone(), b.clone(), wide.clone()],
        vec![small.clone(), b.clone(), c.clone(), wide.clone()],
    );
    assert!(in_a_gap.is_as_asked());
    assert_eq!(in_a_gap.came_back, ids(&["c"]));

    // The other app was there first, so it would have the gap.
    let before_an_app = seen(
        vec![small.clone(), b.clone(), wide.clone()],
        vec![small, c, b, wide],
    );
    assert_eq!(before_an_app.unexpected, ids(&["c"]));
}

/// What is seen when the iPhone answers with `now` to a request for `page`.
fn seen(page: Vec<Value>, now: Vec<Value>) -> Outcome {
    seen_on_screens(vec![page], vec![now])
}

fn seen_on_screens(pages: Vec<Vec<Value>>, now: Vec<Vec<Value>>) -> Outcome {
    let [before, now] = [pages, now].map(|mut pages| {
        pages.insert(0, Vec::new());
        Snapshot::from_raw(&state(pages))
    });
    outcome(before.layout(), &before, &now)
}

/// A screen by letters: a small widget, a medium one, a folder and any other letter for an app.
fn page(things: &str) -> Vec<Value> {
    let thing = |letter| match letter {
        'S' => widget("small", "a", "kind", "small"),
        'M' => widget("medium", "a", "kind", "medium"),
        'F' => folder("Games", vec![vec![app("c", "c")]]),
        letter => app(&letter.to_string(), "App"),
    };
    things.chars().map(thing).collect()
}

#[test]
fn widgets_in_another_place_of_the_same_screen_are_told_apart() {
    let asked = |answer| seen(page("SaFMb"), page(answer));

    assert!(is_exact(&asked("SaFMb")));

    // An iPhone may even change the order of the widgets among themselves.
    for answer in ["SMaFb", "MaFSb"] {
        let moved = asked(answer);
        assert!(moved.is_as_asked(), "{answer}");
        assert_eq!(moved.adjusted, [0], "{answer}");
    }

    // What it never does by itself is to change the order of the icons.
    let different = asked("SFaMb");
    assert!(!different.is_as_asked());
    assert!(different.adjusted.is_empty());
}

/// What an iPhone that had the screens of `before` did with the ones that were `asked` for, when
/// it is read right after and when it is read a while later.
fn soon_and_later(before: &str, asked: &str, now: &str) -> [Option<Outcome>; 2] {
    let [before, asked, now] = [before, asked, now].map(|screens| {
        let pages = screens.split(' ').map(page);
        Snapshot::from_raw(&state([vec![vec![]], pages.collect()].concat()))
    });
    [answer, arrived].map(|tell| tell(asked.layout(), &before, &now))
}

#[test]
fn what_the_iphone_already_had_is_not_taken_for_what_was_asked_for() {
    let is_as_asked = |asked, now| {
        let [soon, later] = soon_and_later("SaMb cd", asked, now);
        assert_eq!(soon, later);
        soon.map(|found| found.is_as_asked())
    };

    // A widget that only changes places among the same icons.
    assert_eq!(is_as_asked("aSMb cd", "SaMb cd"), None);
    assert_eq!(is_as_asked("aSMb cd", "aSMb cd"), Some(true));
    // The iPhone put it in a third place, as it may do.
    assert_eq!(is_as_asked("aSMb cd", "MaSb cd"), Some(true));
    // An app that goes to the other screen says it all, wherever the widgets are.
    assert_eq!(is_as_asked("SaM cdb", "SaMb cd"), None);
    assert_eq!(is_as_asked("SaM cdb", "MaS cdb"), Some(true));
    // Neither one nor the other.
    assert_eq!(is_as_asked("SaM cdb", "SaM bcd"), Some(false));
}

#[test]
fn a_widget_that_is_where_it_was_may_have_been_put_there_by_the_iphone() {
    let told = |now| {
        let found = soon_and_later("Sab Mcd", "aSb Mcd", now);
        found.map(|found| found.unwrap().differences)
    };
    let at = Spot::Screen { screen: 0 };
    let same_place = vec![Change::Reordered { at }];

    // The other widget left its place or the screens. With time, that may be the work of someone.
    for now in ["Sab cMd", "Sab cd"] {
        assert_eq!(told(now), [vec![], same_place.clone()], "{now}");
    }
    // Only a write brings an app back from the App Library.
    for now in ["Sab Mcdx", "aSb cMd", "aSb cd", "abS cd"] {
        assert_eq!(told(now), [vec![], vec![]], "{now}");
    }
}

#[test]
fn a_widget_that_got_lost_does_not_hide_that_the_rest_arrived() {
    for found in soon_and_later("Sab Mcd", "Sa Mcdb", "a Mcdb") {
        let found = found.unwrap();
        assert_eq!(found.missing, [ItemId::new("widget:small")]);
        assert_eq!(found.differences, []);
    }
}

#[test]
fn a_widget_that_lost_what_the_person_chose_in_it_is_told() {
    let [weather, clock] = ["weather", "clock"].map(|id| widget(id, "a", id, "small"));
    let several = stack("several", "medium", &[("a", "weather"), ("a", "clock")]);
    // In a stack, the same field only says which widget is on top.
    let before = [&weather, &clock, &several].map(|widget| chosen(widget.clone()));

    let outcome = seen(before.into(), vec![weather, chosen(clock), several]);

    assert!(is_exact(&outcome));
    assert_eq!(outcome.reset, [ItemId::new("widget:weather")]);
}

#[test]
fn a_stack_that_came_down_to_one_widget_is_told() {
    let both = stack("W", "medium", &[("a", "weather"), ("b", "clock")]);
    let left = widget("W", "b", "clock", "medium");

    let outcome = seen(vec![both], vec![left]);

    assert_eq!(outcome.missing, [ItemId::new("widget:W")]);
    assert_eq!(outcome.unexpected, []);
    assert_eq!(outcome.differences, []);
}

#[test]
fn a_widget_that_is_in_a_stack_now_did_not_forget_what_was_chosen() {
    let alone = chosen(widget("W", "a", "weather", "small"));
    let several = stack("W", "small", &[("a", "weather"), ("b", "clock")]);

    assert_eq!(seen(vec![alone], vec![several]), Outcome::default());
}

/// A widget equal to the others that this makes, except for the identifier and maybe for the city.
fn twin(id: &str, city: Option<&str>) -> Value {
    let widget = widget(id, "a", "kind", "small");
    match city {
        Some(city) => chosen_as(widget, city),
        None => widget,
    }
}

#[test]
fn what_was_chosen_tells_equal_widgets_with_new_ids_apart() {
    let [rome, none] = [Some("Rome"), None].map(|city| twin("old", city));
    let new = |city| twin(&format!("new {city:?}"), city);

    // The iPhone may list the widgets of a screen in any order.
    let asked = vec![rome.clone(), none.clone()];
    let on_a_screen = seen(asked, vec![new(None), new(Some("Rome"))]);
    assert!(on_a_screen.is_as_asked());
    assert_eq!(on_a_screen.adjusted, [0]);
    assert_eq!(on_a_screen.reset, []);

    // Each one is on the screen of the other, and none of them forgot anything.
    let paris = twin("other", Some("Paris"));
    for (other, new_other) in [(none, new(None)), (paris, new(Some("Paris")))] {
        let pages = vec![vec![rome.clone()], vec![other]];
        let exchanged = seen_on_screens(pages, vec![vec![new_other], vec![new(Some("Rome"))]]);
        assert_eq!(exchanged.differences.len(), 2);
        assert_eq!(exchanged.reset, []);
    }
}

#[test]
fn equal_widgets_that_forgot_what_was_chosen_are_told_by_their_place() {
    let pages = vec![
        vec![twin("one", None)],
        vec![twin("two", Some("Rome"))],
        vec![twin("three", None)],
    ];
    let new = |id| vec![twin(id, None)];

    let outcome = seen_on_screens(pages, vec![new("new 1"), new("new 2"), new("new 3")]);

    assert!(is_exact(&outcome));
    assert_eq!(outcome.reset, [ItemId::new("widget:new 2")]);
}

#[test]
fn repeated_ids_do_not_say_which_one_of_equal_things_moved() {
    let [a, b] = ["a", "b"].map(|id| app(id, id));
    // Without an identifier of its own, the id of a widget is made of its content.
    let nameless = widget("", "a", "kind", "small");
    for twin in [a, nameless] {
        let [twin, b] = [vec![twin], vec![b.clone()]];
        let first = [twin.clone(), b.clone()].concat();
        let before = Snapshot::from_raw(&state(vec![vec![], first, twin.clone()]));
        let after = Snapshot::from_raw(&state(vec![vec![], b, twin.clone(), twin]));
        let mut asked = before.layout().clone();
        let first = asked.pages[0].remove(0);
        asked.pages.push(vec![first]);

        assert!(is_exact(&outcome(&asked, &before, &after)));
    }
}

#[test]
fn anything_else_that_appears_is_unexpected() {
    let [a, b, c] = ["a", "b", "c"].map(|id| app(id, id));

    let in_the_middle = after(vec![vec![a.clone(), c.clone(), b.clone()]]);
    assert!(!in_the_middle.is_as_asked());
    assert_eq!(in_the_middle.unexpected, ids(&["c"]));
    assert_eq!(in_the_middle.came_back, []);

    let in_a_folder = folder("Pasta", vec![vec![c]]);
    let in_a_folder = after(vec![vec![a.clone(), b.clone(), in_a_folder]]);
    assert_eq!(in_a_folder.unexpected, ids(&["c"]));

    let new_widget = widget("W", "a", "kind", "small");
    let new_widget = after(vec![vec![a, b, new_widget]]);
    assert_eq!(new_widget.unexpected, [ItemId::new("widget:W")]);
}

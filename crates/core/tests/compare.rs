//! What an iPhone may do on its own after a write, and what it may not.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, chosen, folder, stack, state, widget};
use griddo_core::{
    compare::{Outcome, outcome},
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
    let before = Snapshot::from_raw(&state(vec![vec![], page]));
    let now = Snapshot::from_raw(&state(vec![vec![], now]));
    outcome(before.layout(), &before, &now)
}

#[test]
fn widgets_in_another_place_of_the_same_screen_are_told_apart() {
    // Two apps, a folder, a small widget and a medium one.
    let page = |things: &str| -> Vec<Value> {
        let thing = |letter| match letter {
            'S' => widget("small", "a", "kind", "small"),
            'M' => widget("medium", "a", "kind", "medium"),
            'F' => folder("Games", vec![vec![app("c", "c")]]),
            letter => app(&letter.to_string(), "App"),
        };
        things.chars().map(thing).collect()
    };
    let asked = |answer| seen(page("SaFMb"), page(answer));

    assert!(asked("SaFMb").is_exact());

    // An iPhone may even change the order of the widgets among themselves.
    for answer in ["SMaFb", "MaFSb"] {
        let moved = asked(answer);
        assert!(moved.is_as_asked() && !moved.is_exact(), "{answer}");
        assert_eq!(moved.adjusted, [0], "{answer}");
    }

    // What it never does by itself is to change the order of the icons.
    let different = asked("SFaMb");
    assert!(!different.is_as_asked());
    assert!(different.adjusted.is_empty());
}

#[test]
fn a_widget_that_lost_what_the_person_chose_in_it_is_told() {
    let [weather, clock] = ["weather", "clock"].map(|id| widget(id, "a", id, "small"));
    let several = stack("several", "medium", &[("a", "weather"), ("a", "clock")]);
    // In a stack, the same field only says which widget is on top.
    let before = [&weather, &clock, &several].map(|widget| chosen(widget.clone()));

    let outcome = seen(before.into(), vec![weather, chosen(clock), several]);

    assert!(outcome.is_exact());
    assert_eq!(outcome.reset, [ItemId::new("widget:weather")]);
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

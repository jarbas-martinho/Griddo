//! The widgets one by one: what each is, which ones came, and what became of them.

#![allow(clippy::unwrap_used)]

mod common;

use common::{app, chosen_as, dict, state, text, widget};
use griddo_core::{
    backup::BackupStore,
    device::{DeviceError, DeviceId, DeviceSession},
    draft::Draft,
    edit::{Edit, Picked, Place},
    grid::GridSpec,
    item::{GridSize, ItemId},
    nickname::{NicknameError, NicknameStore, Nicknames},
    raw::RawIconState,
    snapshot::Snapshot,
    stack::{WidgetChange, WidgetChangeError, WidgetPlan, change_widgets},
    widget::{
        self, ClaudeWidget, WidgetCheck, WidgetContent, WidgetPosition, WidgetRef, found_since,
        widgets,
    },
    write::{Patience, Proposal, WriteError, WriteReport, write},
};
use griddo_simulator::{Fault, SimulatedIphone};
use plist::Value;
use pretty_assertions::assert_eq;
use tempfile::TempDir;
use time::{OffsetDateTime, macros::datetime};

const NOW: OffsetDateTime = datetime!(2026-12-31 9:00:00 -3);
const CLAUDE: &str = "com.anthropic.claude";
const PATIENCE: Patience = Patience {
    reads: 3,
    wait_ms: 0,
};

/// A widget made in a chat, of a kind that nobody saw on a real iPhone.
fn claude(id: &str, size: &str, choice: &str) -> Value {
    chosen_as(widget(id, CLAUDE, "made-up", size), choice)
}

/// A stack whose members have a choice each, as an iPhone tells it.
fn stack(id: &str, size: &str, members: &[&str]) -> Value {
    let member = |choice: &&str| {
        dict([
            ("containerBundleIdentifier", text(CLAUDE)),
            ("elementType", text("widget")),
            ("somethingNew", text("kept")),
            ("uniqueIdentifier", text(choice)),
            ("widgetIdentifier", text("made-up")),
        ])
    };
    dict([
        ("displayIdentifier", text(id)),
        (
            "elements",
            Value::Array(members.iter().map(member).collect()),
        ),
        ("gridSize", text(size)),
        ("iconType", text("custom")),
    ])
}

fn screens() -> RawIconState {
    state(vec![
        vec![app("com.example.phone", "Phone")],
        vec![
            claude("W-1", "small", "water"),
            claude("W-2", "small", "trip"),
            stack("S", "medium", &["one", "two", "three"]),
            app("com.example.a", "A"),
        ],
        vec![app("com.example.b", "B")],
    ])
}

fn at(item: &str) -> WidgetRef {
    let item = ItemId::new(format!("widget:{item}"));
    WidgetRef { item, member: None }
}

fn inside(item: &str, member: usize) -> WidgetRef {
    WidgetRef {
        member: Some(member),
        ..at(item)
    }
}

/// What each place of the screens shows: the choices, from the top of each stack.
fn choices(raw: &RawIconState) -> Vec<Vec<String>> {
    let widgets = raw
        .pages()
        .iter()
        .flatten()
        .filter_map(Value::as_dictionary);
    let of = |fields: &plist::Dictionary, key: &str| -> String {
        let choice = fields.get(key).and_then(Value::as_string);
        choice.unwrap_or("nothing").to_owned()
    };
    let widgets = widgets.filter(|fields| fields.contains_key("iconType"));
    widgets
        .map(
            |fields| match fields.get("elements").and_then(Value::as_array) {
                Some(members) => {
                    let members = members.iter().filter_map(Value::as_dictionary);
                    members
                        .map(|member| of(member, "uniqueIdentifier"))
                        .collect()
                }
                None => vec![of(fields, "userSelectedElementIdentifier")],
            },
        )
        .collect()
}

struct Day {
    iphone: SimulatedIphone,
    folder: TempDir,
}

impl Day {
    fn new() -> Self {
        Self {
            iphone: SimulatedIphone::with_screens(screens()),
            folder: tempfile::tempdir().unwrap(),
        }
    }

    fn with(fault: Fault) -> Self {
        let day = Self::new();
        day.iphone.add_fault(fault);
        day
    }

    /// Moves the second widget to the last screen, by the way that everything goes.
    async fn move_one(&self) -> Result<WriteReport, WriteError> {
        let mut draft = Draft::new(Snapshot::from_raw(&screens()), GridSpec::default());
        let picked = vec![Picked::Item { id: at("W-2").item }];
        let (screen, index) = (1, 0);
        let to = Place::Screen { screen, index };
        draft.apply(&Edit::Move { picked, to }).unwrap();
        let proposal = Proposal::new(&draft).unwrap();
        let approved = proposal.approve(proposal.fingerprint()).unwrap();
        let copies = BackupStore::new(self.folder.path());
        write(&self.iphone, &copies, approved, PATIENCE, NOW, &|_| {}).await
    }

    async fn change(&self, change: &WidgetChange) -> Result<WriteReport, WidgetChangeError> {
        let read = self.iphone.screens();
        let plan = WidgetPlan::new(&read, &GridSpec::default(), change)?;
        let approved = plan.approve(plan.fingerprint())?;
        let copies = BackupStore::new(self.folder.path());
        change_widgets(&self.iphone, &copies, approved, PATIENCE, NOW, &|_| {}).await
    }
}

fn check_of<'a>(report: &'a WriteReport, item: &str) -> &'a WidgetCheck {
    let mut checks = report.widgets.iter();
    checks.find(|check| check.before == at(item).item).unwrap()
}

#[test]
fn every_widget_is_listed_with_its_app_its_size_and_its_place_in_the_stack() {
    let read = Snapshot::from_raw(&screens());

    let list = widgets(&read);

    let places: Vec<_> = list.iter().map(|widget| widget.at.clone()).collect();
    let stack = (0..3).map(|member| inside("S", member));
    assert_eq!(
        places,
        [at("W-1"), at("W-2")]
            .into_iter()
            .chain(stack)
            .collect::<Vec<_>>()
    );
    assert!(
        list.iter()
            .all(|widget| widget.owner.as_deref() == Some(CLAUDE))
    );
    // No real sample told which kind is which.
    let kind = Some(ClaudeWidget::Unidentified);
    assert!(
        list.iter()
            .all(|widget| widget.claude == kind && widget.has_choice)
    );
    assert_eq!(list[2].size, GridSize::Medium);
}

#[test]
fn what_the_person_added_is_told_from_what_was_there_even_with_other_ids() {
    let before = Snapshot::from_raw(&screens());
    let read = |first: Vec<Value>| {
        let screens = state(vec![vec![], first]);
        Snapshot::from_raw(&screens)
    };
    let stack = || stack("S", "medium", &["one", "two", "three"]);

    assert_eq!(found_since(&before, &before), widget::Found::default());

    let added = read(vec![
        claude("W-3", "small", "morning"),
        claude("X-1", "small", "water"),
        claude("X-2", "small", "trip"),
        stack(),
    ]);
    let found = found_since(&before, &added);
    assert_eq!(found.new, [at("W-3")]);
    assert_eq!(found.changed, []);

    let edited = read(vec![
        claude("W-1", "small", "water"),
        claude("W-2", "small", "morning"),
        stack(),
    ]);
    let found = found_since(&before, &edited);
    assert_eq!(found.new, []);
    assert_eq!(found.changed, [at("W-2")]);

    let in_the_stack = read(vec![
        claude("W-1", "small", "water"),
        claude("W-2", "small", "trip"),
        self::stack("S", "medium", &["morning", "one", "two", "three"]),
    ]);
    assert_eq!(found_since(&before, &in_the_stack).new, [inside("S", 0)]);
}

#[tokio::test]
async fn moving_a_widget_keeps_what_every_widget_shows() {
    let day = Day::new();

    let report = day.move_one().await.unwrap();

    assert!(report.widgets.iter().all(WidgetCheck::is_confirmed));
    let expected = [&["water"][..], &["one", "two", "three"], &["trip"]];
    assert_eq!(choices(&report.after), expected);
}

#[tokio::test]
async fn new_ids_after_a_write_do_not_mix_two_widgets_of_the_same_kind() {
    let report = Day::with(Fault::RenewsWidgets).move_one().await.unwrap();

    assert_eq!(report.widgets.len(), 3);
    assert!(report.widgets.iter().all(WidgetCheck::is_confirmed));
    assert_ne!(check_of(&report, "W-2").now, Some(at("W-2").item));
}

#[tokio::test]
async fn a_stack_that_goes_from_three_to_two_is_noticed() {
    let day = Day::with(Fault::LosesAStackMember);

    let report = day.move_one().await.unwrap();

    assert_eq!(check_of(&report, "S").members, (3, 2));
    let outcome = report.outcome.unwrap();
    assert_eq!(outcome.missing, [at("S").item]);
    assert_eq!(day.iphone.writes(), 1);
}

#[tokio::test]
async fn members_in_another_order_are_noticed() {
    let report = Day::with(Fault::SortsStacks).move_one().await.unwrap();

    let stack = check_of(&report, "S");
    assert!(stack.reordered && !stack.is_confirmed());
    assert_eq!(stack.content, WidgetContent::Kept);
}

#[tokio::test]
async fn an_answer_without_the_choices_leaves_them_for_the_person_to_check() {
    let day = Day::new();
    let before = Snapshot::from_raw(&screens());
    day.iphone.add_fault(Fault::HidesChoices);
    let hidden = Snapshot::from_raw(&day.iphone.read_icon_state().await.unwrap());

    let checks = widget::check(before.layout(), &before, &hidden, &GridSpec::default());

    assert_eq!(checks.len(), 3);
    for check in checks {
        assert_eq!(check.position, WidgetPosition::Confirmed);
        assert_eq!(check.content, WidgetContent::NotToldAnymore);
    }

    // When it never told, nobody can say that it is lost.
    let report = day.move_one().await.unwrap();
    let told = report.widgets.iter().map(|check| check.content);
    assert!(
        told.into_iter()
            .all(|content| content == WidgetContent::NeverTold)
    );
}

#[tokio::test]
async fn a_cable_that_goes_out_during_the_write_is_not_answered_with_another_write() {
    let day = Day::with(Fault::DropsAfterWrite);

    let result = day.move_one().await;

    assert!(matches!(result, Err(WriteError::Unconfirmed { .. })));
    assert_eq!(day.iphone.writes(), 1);
    let expected = [&["water"][..], &["one", "two", "three"], &["trip"]];
    assert_eq!(choices(&day.iphone.screens()), expected);
}

fn renamed() -> RawIconState {
    state(vec![
        vec![],
        vec![
            claude("X-1", "small", "trip"),
            claude("X-2", "small", "water"),
        ],
    ])
}

#[test]
fn a_name_follows_what_the_widget_shows_and_not_its_place() {
    let mut names = Nicknames::default();
    let read = Snapshot::from_raw(&screens());
    names.give(&at("W-1"), "  Água ", &read).unwrap();
    names.give(&at("W-2"), "Viagem", &read).unwrap();
    names.give(&inside("S", 1), "Dois", &read).unwrap();
    assert!(matches!(
        names.give(&at("W-1"), "Viagem", &read),
        Err(NicknameError::Taken)
    ));

    let named = names.on(&Snapshot::from_raw(&renamed()));

    assert_eq!(named.doubts, []);
    let sure: Vec<_> = named.sure.into_iter().collect();
    assert_eq!(
        sure,
        [(at("X-1"), "Viagem".into()), (at("X-2"), "Água".into())]
    );
}

#[test]
fn a_name_that_may_be_of_two_widgets_waits_for_the_person() {
    let mut names = Nicknames::default();
    let plain = |id: &str| widget(id, CLAUDE, "made-up", "small");
    let read = |ids: [&str; 2]| {
        let screens = state(vec![vec![], ids.map(plain).to_vec()]);
        Snapshot::from_raw(&screens)
    };
    names
        .give(&at("W-1"), "Água", &read(["W-1", "W-2"]))
        .unwrap();
    assert_eq!(names.on(&read(["W-2", "W-1"])).sure[&at("W-1")], "Água");

    let now = read(["X-1", "X-2"]);
    let named = names.on(&now);
    assert!(named.sure.is_empty());
    assert_eq!(named.doubts[0].candidates, [at("X-1"), at("X-2")]);

    names.give(&at("X-2"), "Água", &now).unwrap();
    let named = names.on(&now);
    assert_eq!(named.sure[&at("X-2")], "Água");
    assert_eq!(named.doubts, []);
}

#[test]
fn names_are_kept_apart_for_each_iphone_and_say_nothing_of_the_choices() {
    let folder = tempfile::tempdir().unwrap();
    let store = NicknameStore::new(folder.path());
    let [mine, other] = ["MADE-UP-0001", "MADE-UP-0002"].map(DeviceId::new);
    let mut names = Nicknames::default();
    let read = Snapshot::from_raw(&screens());
    names.give(&at("W-1"), "Copos", &read).unwrap();

    store.save(&mine, &names).unwrap();

    assert_eq!(store.read(&mine), names);
    assert_eq!(store.read(&other), Nicknames::default());
    let file = std::fs::read_dir(folder.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let content = std::fs::read_to_string(file.path()).unwrap();
    let path = file.path().display().to_string();
    for secret in ["water", CLAUDE, "MADE-UP", "W-1"] {
        assert!(
            !content.contains(secret) && !path.contains(secret),
            "{secret}"
        );
    }

    names.forget("Copos");
    store.save(&mine, &names).unwrap();
    assert!(!file.path().exists());
}

#[tokio::test]
async fn a_widget_enters_a_stack_with_its_own_choice() {
    let day = Day::new();
    let (widget, onto) = (at("W-1").item, at("W-2").item);

    let report = day
        .change(&WidgetChange::Stack { widget, onto })
        .await
        .unwrap();

    assert!(
        report.widgets.iter().all(WidgetCheck::is_confirmed),
        "{:?}",
        report.widgets
    );
    assert!(report.outcome.unwrap().is_as_asked());
    let expected = [&["trip", "water"][..], &["one", "two", "three"]];
    assert_eq!(choices(&report.after), expected);
}

#[tokio::test]
async fn a_stack_changes_its_order_and_keeps_the_fields_that_nobody_knows() {
    let day = Day::new();
    let stack = at("S").item;
    let order = vec![2, 0, 1];

    let report = day
        .change(&WidgetChange::Reorder { stack, order })
        .await
        .unwrap();

    assert_eq!(choices(&report.after)[2], ["three", "one", "two"]);
    let bytes = report.after.to_plist_bytes().unwrap();
    let kept = String::from_utf8(bytes)
        .unwrap()
        .matches("somethingNew")
        .count();
    assert_eq!(kept, 3);
}

#[tokio::test]
async fn members_leave_a_stack_one_by_one_with_their_choices() {
    let day = Day::new();
    let separate = |member| WidgetChange::Separate {
        stack: at("S").item,
        member,
    };

    day.change(&separate(1)).await.unwrap();
    let after = day.change(&separate(0)).await.unwrap().after;

    let mut shown = choices(&after);
    shown.sort();
    assert_eq!(shown, [["one"], ["three"], ["trip"], ["two"], ["water"]]);
}

#[tokio::test]
async fn a_copy_of_a_widget_comes_with_nothing_chosen_and_a_name_of_its_own() {
    let day = Day::new();
    let widget = at("W-1").item;

    let after = day
        .change(&WidgetChange::Duplicate { widget })
        .await
        .unwrap()
        .after;

    let mut shown = choices(&after);
    shown.sort();
    assert_eq!(
        shown,
        [
            &["nothing"][..],
            &["one", "two", "three"],
            &["trip"],
            &["water"]
        ]
    );
    let read = Snapshot::from_raw(&after);
    assert_eq!(
        read.items()
            .filter(|item| item.id().as_str().contains('#'))
            .count(),
        0
    );
}

#[tokio::test]
async fn a_change_that_makes_no_sense_is_refused_before_it_is_shown() {
    let day = Day::new();
    let [w1, w2, s, ghost] = ["W-1", "W-2", "S", "ghost"].map(|id| at(id).item);
    let put = |widget: &ItemId, onto: &ItemId| WidgetChange::Stack {
        widget: widget.clone(),
        onto: onto.clone(),
    };
    let reorder = |order: &[usize]| WidgetChange::Reorder {
        stack: s.clone(),
        order: order.to_vec(),
    };
    let cases = [
        (put(&w1, &s), "widget.differentSizes"),
        (put(&w1, &w1), "widget.wrongKind"),
        (put(&ghost, &w1), "widget.unknown"),
        (reorder(&[0, 0, 1]), "widget.badOrder"),
        (reorder(&[0, 1]), "widget.badOrder"),
        (reorder(&[0, 1, 2]), "write.nothingChanged"),
        (
            WidgetChange::Duplicate { widget: s.clone() },
            "widget.wrongKind",
        ),
    ];
    for (change, code) in cases {
        assert_eq!(day.change(&change).await.unwrap_err().code(), code);
    }

    let same = claude("W-2", "small", "water");
    let first = vec![claude("W-1", "small", "water"), same];
    day.iphone.set_screens(state(vec![vec![], first]));
    assert_eq!(
        day.change(&put(&w1, &w2)).await.unwrap_err().code(),
        "widget.sameChoice"
    );

    let strange = ["W-1", "W-2"].map(|id| claude(id, "gigantic", id));
    day.iphone
        .set_screens(state(vec![vec![], strange.to_vec()]));
    assert_eq!(
        day.change(&put(&w1, &w2)).await.unwrap_err().code(),
        "widget.unknownSize"
    );
    assert_eq!(day.iphone.writes(), 0);
}

#[tokio::test]
async fn a_plan_is_only_good_for_the_screens_that_it_was_made_of() {
    let day = Day::new();
    let widget = at("W-1").item;
    let change = WidgetChange::Duplicate { widget };
    let plan = WidgetPlan::new(&screens(), &GridSpec::default(), &change).unwrap();
    assert!(matches!(
        plan.approve("other"),
        Err(WriteError::NotApproved)
    ));
    let approved = plan.approve(plan.fingerprint()).unwrap();
    day.iphone.add_claude_widget("small", "new");
    let copies = BackupStore::new(day.folder.path());

    let result = change_widgets(&day.iphone, &copies, approved, PATIENCE, NOW, &|_| {}).await;

    assert_eq!(result.unwrap_err().code(), "write.iphoneChanged");
    assert_eq!(day.iphone.writes(), 0);
}

#[tokio::test]
async fn a_change_in_a_stack_that_loses_a_member_or_the_cable_is_told_and_not_repeated() {
    let stack = || WidgetChange::Reorder {
        stack: at("S").item,
        order: vec![1, 0, 2],
    };
    let day = Day::with(Fault::LosesAStackMember);
    let report = day.change(&stack()).await.unwrap();
    assert_eq!(check_of(&report, "S").members, (3, 2));
    assert_eq!(day.iphone.writes(), 1);

    let day = Day::with(Fault::DropsAfterWrite);
    let error = day.change(&stack()).await.unwrap_err();
    assert_eq!(error.code(), "write.unconfirmed");
    assert_eq!(day.iphone.writes(), 1);

    let day = Day::with(Fault::IgnoresWrites);
    assert_eq!(day.change(&stack()).await.unwrap().outcome, None);

    let day = Day::with(Fault::DropsBeforeWrite);
    let error = day.change(&stack()).await.unwrap_err();
    assert!(matches!(
        error,
        WidgetChangeError::Write(WriteError::Unconfirmed {
            error: DeviceError::Disconnected,
            ..
        })
    ));
}

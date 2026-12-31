//! Writing to an iPhone, on good and on bad days.

#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Mutex;

use common::{app, chosen, chosen_as, sample, stack, state, widget};
use griddo_core::{
    backup::BackupStore,
    carry::carry_over,
    compare::{Change, Outcome, Spot},
    device::{DeviceId, DeviceSession},
    draft::Draft,
    edit::{Edit, Picked, Place},
    grid::GridSpec,
    item::ItemId,
    layout::{Entry, FolderId},
    raw::RawIconState,
    snapshot::Snapshot,
    write::{Patience, Proposal, WriteError, WriteReport, WriteStep, write},
};
use griddo_simulator::{Fault, SimulatedIphone};
use plist::Value;
use pretty_assertions::assert_eq;
use tempfile::TempDir;
use time::{OffsetDateTime, macros::datetime};

const NOW: OffsetDateTime = datetime!(2026-12-24 14:30:05 -3);
const PATIENCE: Patience = Patience {
    reads: 4,
    wait_ms: 0,
};

struct Day {
    iphone: SimulatedIphone,
    folder: TempDir,
    steps: Mutex<Vec<WriteStep>>,
}

impl Day {
    fn new() -> Self {
        Self {
            iphone: SimulatedIphone::with_screens(sample()),
            folder: tempfile::tempdir().unwrap(),
            steps: Mutex::default(),
        }
    }

    fn with(fault: Fault) -> Self {
        let day = Self::new();
        day.iphone.add_fault(fault);
        day
    }

    fn copies(&self) -> BackupStore {
        BackupStore::new(self.folder.path())
    }

    /// A proposal that moves an app, renames a folder and creates another.
    fn proposal(&self) -> Proposal {
        let snapshot = Snapshot::from_raw(&self.iphone.screens());
        let mut draft = Draft::new(snapshot, GridSpec::default());
        let id = ItemId::new("app:com.example.alone");
        for edit in [
            Edit::Move {
                picked: vec![Picked::Item { id }],
                to: Place::Screen {
                    screen: 0,
                    index: 0,
                },
            },
            Edit::RenameFolder {
                folder: FolderId::new("folder:Jogos"),
                name: "Diversão".into(),
            },
            Edit::CreateFolder {
                name: "Web".into(),
                items: vec![ItemId::new("clip:C-1"), ItemId::new("app:com.google.Maps")],
            },
        ] {
            draft.apply(&edit).unwrap();
        }
        Proposal::new(&draft).unwrap()
    }

    async fn write(&self, proposal: &Proposal) -> Result<WriteReport, WriteError> {
        let approved = proposal.approve(proposal.fingerprint())?;
        let progress = |step| self.steps.lock().unwrap().push(step);
        let copies = self.copies();
        write(&self.iphone, &copies, approved, PATIENCE, NOW, &progress).await
    }

    /// Whether the iPhone shows what it showed at the start of the day.
    fn is_untouched(&self) -> bool {
        self.iphone.screens() == sample()
    }

    fn saved_screens(&self, report: &WriteReport) -> RawIconState {
        let id = DeviceId::new("SIMULATED-0000");
        self.copies().read(&id, &report.backup.id).unwrap()
    }
}

/// Whether the iPhone shows what was asked for, or `None` when it did nothing.
fn is_as_asked(report: &WriteReport) -> Option<bool> {
    let outcome = report.outcome.as_ref();
    outcome.map(Outcome::is_as_asked)
}

#[tokio::test]
async fn writes_what_was_approved_after_making_a_copy() {
    let day = Day::new();
    let proposal = day.proposal();

    let report = day.write(&proposal).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
    assert_eq!(report.after, day.iphone.screens());
    assert_eq!(day.saved_screens(&report), sample());
    let after = Snapshot::from_raw(&day.iphone.screens());
    let folders: Vec<&str> = after.layout().folders().map(|f| f.name.as_str()).collect();
    assert_eq!(folders, ["Web", "Bancos", "Diversão"]);
    assert_eq!(after.layout().pages.len(), 2);
    assert_eq!(
        *day.steps.lock().unwrap(),
        [
            WriteStep::Reading,
            WriteStep::Copying,
            WriteStep::Writing,
            WriteStep::Checking { read: 1 },
            WriteStep::Checking { read: 2 },
        ]
    );
}

#[tokio::test]
async fn going_back_to_the_copy_gives_the_same_screens() {
    let day = Day::new();
    let report = day.write(&day.proposal()).await.unwrap();
    let backup = Snapshot::from_raw(&day.saved_screens(&report));
    let now = Snapshot::from_raw(&day.iphone.screens());
    let grid = GridSpec::default();
    let layout = backup.layout();
    let restored = carry_over(layout, &backup, layout, &now, &grid, "Pasta").unwrap();
    let mut draft = Draft::new(now, grid);
    draft.replace(&restored.layout).unwrap();

    let report = day.write(&Proposal::new(&draft).unwrap()).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
    assert!(day.is_untouched());
}

#[tokio::test]
async fn a_widget_that_holds_something_else_since_the_approval_takes_the_yes_back() {
    let screens = |widget| {
        let first = vec![widget, app("c", "C")];
        state(vec![vec![], first, vec![app("d", "D")]])
    };
    let three = [("a", "one"), ("b", "two"), ("c", "three")];
    let cases = [
        (
            stack("W", "medium", &three),
            stack("W", "medium", &three[..2]),
        ),
        (
            stack("W", "medium", &three[..2]),
            widget("W", "b", "two", "medium"),
        ),
        (
            chosen_as(widget("W", "a", "one", "medium"), "Water"),
            chosen_as(widget("W", "a", "one", "medium"), "Trip"),
        ),
    ];
    for (approved, now) in cases {
        let mut day = Day::new();
        day.iphone = SimulatedIphone::with_screens(screens(approved));
        let snapshot = Snapshot::from_raw(&day.iphone.screens());
        let id = snapshot.layout().item_ids().next().unwrap().clone();
        let mut draft = Draft::new(snapshot, GridSpec::default());
        let picked = vec![Picked::Item { id }];
        let (screen, index) = (1, 0);
        let to = Place::Screen { screen, index };
        draft.apply(&Edit::Move { picked, to }).unwrap();
        let proposal = Proposal::new(&draft).unwrap();
        day.iphone.set_screens(screens(now));

        let result = day.write(&proposal).await;

        assert!(matches!(result, Err(WriteError::IphoneChanged)));
        assert_eq!(day.iphone.writes(), 0);
    }
}

#[tokio::test]
async fn a_screen_with_widgets_is_done_when_it_looks_as_it_was_drawn() {
    // Measured on an iPhone: the answer comes by row and column, whatever the order in which things
    // were sent.
    let [small, wide] = ["small", "medium"].map(|size| widget(size, "a", "kind", size));
    let stack = stack("wide", "medium", &[("a", "one"), ("b", "two")]);
    let page = vec![small, app("a", "A"), wide, stack];
    let mut day = Day::new();
    day.iphone = SimulatedIphone::with_screens(state(vec![vec![], page]));
    let snapshot = Snapshot::from_raw(&day.iphone.screens());
    let mut draft = Draft::new(snapshot, GridSpec::default());
    let page = ["widget:medium", "widget:small", "widget:wide", "app:a"];
    let page = page.map(|id| Entry::item(ItemId::new(id)));
    let mut layout = draft.layout().clone();
    layout.pages = vec![page.to_vec()];
    draft.replace(&layout).unwrap();

    let report = day.write(&Proposal::new(&draft).unwrap()).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
    let after = Snapshot::from_raw(&day.iphone.screens());
    assert_eq!(after.layout(), draft.layout());
}

#[tokio::test]
async fn closing_the_empty_places_may_be_all_there_is_to_write() {
    let mut page = ["a", "b", "c", "d"].map(|name| app(name, name)).to_vec();
    page.push(widget("wide", "a", "kind", "medium"));
    for (fault, expected) in [(None, Some(true)), (Some(Fault::IgnoresWrites), None)] {
        let mut day = Day::new();
        day.iphone = SimulatedIphone::with_screens(state(vec![vec![], page.clone()]));
        if let Some(fault) = fault {
            day.iphone.add_fault(fault);
        }
        let snapshot = Snapshot::from_raw(&day.iphone.screens());
        let mut draft = Draft::new(snapshot, GridSpec::default());
        let closed = draft.layout().clone();
        assert!(matches!(
            Proposal::new(&draft),
            Err(WriteError::NothingChanged)
        ));
        draft.ask_for(&closed).unwrap();

        let proposal = Proposal::new(&draft).unwrap();
        let report = day.write(&proposal).await.unwrap();

        let at = Spot::Screen { screen: 0 };
        assert_eq!(proposal.changes(), [Change::Reordered { at }]);
        assert_eq!(is_as_asked(&report), expected);
        let after = Snapshot::from_raw(&day.iphone.screens());
        assert_eq!(*after.layout() == closed, expected.is_some());
    }
}

/// Four apps, an empty row and a widget: the iPhone lists the widget last, and any write takes it to
/// the top.
#[test]
fn the_review_tells_that_a_widget_below_an_empty_row_moves() {
    let mut first = ["a", "b", "c", "d"].map(|name| app(name, name)).to_vec();
    first.push(widget("wide", "a", "kind", "medium"));
    let [other, last] = ["e", "f"].map(|name| vec![app(name, name)]);
    let read = state(vec![vec![], first, other, last]);
    let mut draft = Draft::new(Snapshot::from_raw(&read), GridSpec::default());
    draft.apply(&Edit::MoveScreen { from: 1, to: 2 }).unwrap();

    let changes = Proposal::new(&draft).unwrap().changes();

    let at = Spot::Screen { screen: 0 };
    assert!(changes.contains(&Change::Reordered { at }), "{changes:?}");
}

/// A day that starts with a small widget, two apps and a wide widget, and the proposal to have the
/// apps first.
fn apps_before_a_widget(fault: Fault) -> (Day, Proposal) {
    let [small, wide] = ["small", "medium"].map(|size| widget(size, "a", "kind", size));
    let page = vec![small, app("a", "A"), app("b", "B"), wide];
    let mut day = Day::new();
    day.iphone = SimulatedIphone::with_screens(state(vec![vec![], page]));
    day.iphone.add_fault(fault);
    let snapshot = Snapshot::from_raw(&day.iphone.screens());
    let mut draft = Draft::new(snapshot, GridSpec::default());
    let page = ["app:a", "app:b", "widget:small", "widget:medium"];
    let page = page.map(|id| Entry::item(ItemId::new(id)));
    let mut layout = draft.layout().clone();
    layout.pages = vec![page.to_vec()];
    draft.replace(&layout).unwrap();
    (day, Proposal::new(&draft).unwrap())
}

#[tokio::test]
async fn a_widget_that_the_iphone_puts_elsewhere_on_the_screen_is_told() {
    let mut page = ["a", "b", "c", "d", "e"]
        .map(|name| app(name, name))
        .to_vec();
    page.push(widget("wide", "a", "kind", "medium"));
    let mut day = Day::new();
    day.iphone = SimulatedIphone::with_screens(state(vec![vec![], page]));
    day.iphone.add_fault(Fault::PutsWidgetsFirst);
    let read = Snapshot::from_raw(&day.iphone.screens());
    let mut draft = Draft::new(read, GridSpec::default());
    let id = ItemId::new("app:a");
    let picked = vec![Picked::Item { id }];
    let (screen, index) = (0, 2);
    let to = Place::Screen { screen, index };
    draft.apply(&Edit::Move { picked, to }).unwrap();

    let report = day.write(&Proposal::new(&draft).unwrap()).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
    assert_eq!(report.outcome.unwrap().adjusted, [0]);

    let report = Day::new().write(&Day::new().proposal()).await.unwrap();
    assert!(report.outcome.unwrap().adjusted.is_empty());
}

#[tokio::test]
async fn waits_too_when_only_a_widget_moves() {
    let (day, proposal) = apps_before_a_widget(Fault::TakesReads(2));

    let report = day.write(&proposal).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
    assert!(report.outcome.unwrap().adjusted.is_empty());
}

#[tokio::test]
async fn a_widget_that_stays_where_it_was_is_a_write_that_was_ignored() {
    let (day, proposal) = apps_before_a_widget(Fault::IgnoresWrites);

    let report = day.write(&proposal).await.unwrap();

    assert_eq!(report.outcome, None);
}

/// A day that starts with two equal things on screens of their own, each with an app, and the
/// proposal to have the first one on the last screen.
fn first_of_two_equals_to_the_end(twins: [Value; 2], fault: Option<Fault>) -> (Day, Proposal) {
    let [one, other] = twins;
    let pages = [vec![one, app("a", "A")], vec![other, app("b", "B")]];
    let mut day = Day::new();
    day.iphone = SimulatedIphone::with_screens(state([vec![vec![]], pages.into()].concat()));
    if let Some(fault) = fault {
        day.iphone.add_fault(fault);
    }
    let snapshot = Snapshot::from_raw(&day.iphone.screens());
    let mut draft = Draft::new(snapshot, GridSpec::default());
    let mut layout = draft.layout().clone();
    let first = layout.pages[0].remove(0);
    layout.pages.push(vec![first]);
    draft.replace(&layout).unwrap();
    (day, Proposal::new(&draft).unwrap())
}

#[tokio::test]
async fn one_of_two_equal_things_goes_to_its_place() {
    let twin = || app("twin", "Twin");
    let small = |id| widget(id, "a", "kind", "small");
    for (twins, fault) in [
        ([twin(), twin()], None),
        ([small("1"), small("2")], None),
        ([small("1"), small("2")], Some(Fault::RenewsWidgets)),
        ([chosen(small("1")), small("2")], Some(Fault::RenewsWidgets)),
        ([small("1"), chosen(small("2"))], Some(Fault::RenewsWidgets)),
    ] {
        let (day, proposal) = first_of_two_equals_to_the_end(twins, fault);

        let report = day.write(&proposal).await.unwrap();

        assert_eq!(is_as_asked(&report), Some(true));
        assert_eq!(report.outcome.unwrap().reset, []);
    }
}

#[tokio::test]
async fn equal_widgets_that_changed_places_were_not_ignored() {
    let small = |id| widget(id, "a", "kind", "small");
    let screens = state(vec![vec![], vec![small("1")], vec![small("2")]]);
    for (fault, expected) in [
        (Fault::RenewsWidgets, Some(true)),
        (Fault::IgnoresWrites, None),
    ] {
        let mut day = Day::new();
        day.iphone = SimulatedIphone::with_screens(screens.clone());
        day.iphone.add_fault(fault);
        let mut draft = Draft::new(Snapshot::from_raw(&screens), GridSpec::default());
        draft.apply(&Edit::MoveScreen { from: 0, to: 1 }).unwrap();

        let report = day.write(&Proposal::new(&draft).unwrap()).await.unwrap();

        assert_eq!(is_as_asked(&report), expected);
    }
}

#[tokio::test]
async fn writes_nothing_without_the_yes_to_this_very_proposal() {
    let day = Day::new();
    let proposal = day.proposal();
    let snapshot = Snapshot::from_raw(&day.iphone.screens());
    let mut draft = Draft::new(snapshot, GridSpec::default());
    draft.apply(&Edit::MoveScreen { from: 0, to: 1 }).unwrap();
    let other = Proposal::new(&draft).unwrap();

    let result = proposal.approve(other.fingerprint());

    assert!(matches!(result, Err(WriteError::NotApproved)));
}

#[tokio::test]
async fn proposes_only_what_changes_something_and_fits() {
    let snapshot = Snapshot::from_raw(&sample());
    let mut draft = Draft::new(snapshot, GridSpec::default());
    assert!(matches!(
        Proposal::new(&draft),
        Err(WriteError::NothingChanged)
    ));

    let mut layout = draft.layout().clone();
    let first = layout.pages.remove(0);
    layout.dock.extend(first);
    draft.replace(&layout).unwrap();
    assert!(matches!(
        Proposal::new(&draft),
        Err(WriteError::DoesNotFit(_))
    ));
}

#[tokio::test]
async fn an_icon_moved_on_the_iphone_meanwhile_does_not_get_in_the_way() {
    let day = Day::new();
    let proposal = day.proposal();
    let snapshot = Snapshot::from_raw(&sample());
    let mut moved = snapshot.layout().clone();
    moved.pages.reverse();
    let moved = snapshot.compose(&moved).unwrap();
    day.iphone.set_screens(moved.clone());

    let report = day.write(&proposal).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
    assert_eq!(day.saved_screens(&report), moved);
}

#[tokio::test]
async fn stops_when_an_app_came_or_went_since_the_approval() {
    let day = Day::new();
    let proposal = day.proposal();
    let Value::Array(mut lists) = sample().to_value() else {
        unreachable!()
    };
    lists.push(Value::Array(vec![app("com.example.new", "Novo")]));
    let changed = RawIconState::from_value(Value::Array(lists)).unwrap();
    day.iphone.set_screens(changed.clone());

    let result = day.write(&proposal).await;

    assert!(matches!(result, Err(WriteError::IphoneChanged)));
    assert_eq!(day.iphone.screens(), changed);
    assert_eq!(day.iphone.writes(), 0);
}

#[tokio::test]
async fn writes_nothing_when_the_copy_cannot_be_made() {
    let day = Day::new();
    let blocked = day.folder.path().join("blocked");
    std::fs::write(&blocked, "a file where the folder should be").unwrap();
    let proposal = day.proposal();
    let approved = proposal.approve(proposal.fingerprint()).unwrap();

    let copies = BackupStore::new(blocked);
    let result = write(&day.iphone, &copies, approved, PATIENCE, NOW, &|_| {}).await;

    assert!(matches!(result, Err(WriteError::Backup(_))));
    assert_eq!(day.iphone.writes(), 0);
}

#[tokio::test]
async fn a_locked_iphone_is_reported_and_stays_as_it_was() {
    let day = Day::with(Fault::Locked);

    let error = day.write(&day.proposal()).await.unwrap_err();

    assert_eq!(error.code(), "device.locked");
    assert!(day.is_untouched());
}

#[tokio::test]
async fn notices_when_the_iphone_ignores_the_write() {
    let day = Day::with(Fault::IgnoresWrites);

    let report = day.write(&day.proposal()).await.unwrap();

    assert_eq!(report.outcome, None);
    let checks = |step: &&WriteStep| matches!(step, WriteStep::Checking { .. });
    assert_eq!(day.steps.lock().unwrap().iter().filter(checks).count(), 4);
}

#[tokio::test]
async fn waits_for_an_iphone_that_takes_a_while() {
    let day = Day::with(Fault::TakesReads(2));

    let report = day.write(&day.proposal()).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
}

#[tokio::test]
async fn tells_which_apps_came_back_from_the_library() {
    let day = Day::new();
    day.iphone.add_to_library("com.example.hidden", "Escondido");
    day.iphone.add_to_library("com.apple.tips", "Dicas");
    let apps = day.iphone.apps().await.unwrap();
    let hidden = |screens: &RawIconState| -> Vec<String> {
        let snapshot = Snapshot::from_raw(screens);
        let apps = snapshot.only_in_library(&apps).into_iter();
        apps.map(|app| app.name.clone()).collect()
    };
    assert_eq!(hidden(&day.iphone.screens()), ["Escondido"]);

    let report = day.write(&day.proposal()).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
    let came_back = ["app:com.example.hidden", "app:com.apple.tips"].map(ItemId::new);
    assert_eq!(report.outcome.unwrap().came_back, came_back);
    assert!(hidden(&report.after).is_empty());
}

#[tokio::test]
async fn new_widget_ids_are_not_a_difference() {
    let day = Day::with(Fault::RenewsWidgets);

    let report = day.write(&day.proposal()).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
}

#[tokio::test]
async fn tells_which_widgets_went_back_to_their_default() {
    let weather = chosen(widget("weather", "a", "kind", "small"));
    let page = vec![weather, app("a", "A"), app("b", "B")];
    let mut day = Day::new();
    day.iphone = SimulatedIphone::with_screens(state(vec![vec![], page]));
    let swapped = |day: &Day| {
        let snapshot = Snapshot::from_raw(&day.iphone.screens());
        let mut draft = Draft::new(snapshot, GridSpec::default());
        let mut layout = draft.layout().clone();
        layout.pages[0].swap(1, 2);
        draft.replace(&layout).unwrap();
        Proposal::new(&draft).unwrap()
    };

    let kept = day.write(&swapped(&day)).await.unwrap();
    day.iphone.add_fault(Fault::ResetsWidgets);
    let reset = day.write(&swapped(&day)).await.unwrap();

    assert_eq!(kept.outcome.unwrap().reset, []);
    assert_eq!(is_as_asked(&reset), Some(true));
    let reset = reset.outcome.unwrap().reset;
    assert_eq!(reset, [ItemId::new("widget:weather")]);
}

#[tokio::test]
async fn says_what_the_iphone_did_differently() {
    let day = Day::with(Fault::MovesTheLastItem);
    day.iphone.add_to_library("com.example.hidden", "Escondido");

    let report = day.write(&day.proposal()).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(false));
    let outcome = report.outcome.unwrap();
    assert!(matches!(
        &outcome.differences[..],
        [Change::ItemMoved { item, .. }] if item.as_str() == "app:com.example.notes"
    ));
    assert!(outcome.missing.is_empty() && outcome.unexpected.is_empty());
    let came_back = [ItemId::new("app:com.example.hidden")];
    assert_eq!(outcome.came_back, came_back);
}

#[tokio::test]
async fn reads_again_when_the_answer_gets_lost() {
    let day = Day::with(Fault::LosesTheAnswer);

    let report = day.write(&day.proposal()).await.unwrap();

    assert_eq!(is_as_asked(&report), Some(true));
    assert_eq!(day.iphone.writes(), 1);
}

#[tokio::test]
async fn a_pulled_cable_never_causes_a_second_write() {
    for fault in [Fault::DropsBeforeWrite, Fault::DropsAfterWrite] {
        let day = Day::with(fault);

        let error = day.write(&day.proposal()).await.unwrap_err();

        assert_eq!(error.code(), "write.unconfirmed");
        assert!(day.iphone.writes() <= 1);
        let WriteError::Unconfirmed { backup, .. } = error else {
            unreachable!()
        };
        let id = DeviceId::new("SIMULATED-0000");
        assert_eq!(day.copies().read(&id, &backup.id).unwrap(), sample());
    }
}

//! From the request for Claude to the widget in its place, and the stacks of the demonstration.

#![allow(clippy::unwrap_used)]

mod common;

use common::Desk;
use griddo_core::{
    edit::{Edit, Picked, Place},
    item::ItemId,
    stack::WidgetChange,
    widget::{ClaudeWidget, WidgetRef},
};
use griddo_service::{Home, WriteOutcome};
use griddo_simulator::Fault;
use pretty_assertions::assert_eq;

fn screen_of(home: &Home, id: &ItemId) -> usize {
    let mut pages = home.draft.layout.pages.iter();
    let has = |page: &Vec<griddo_core::layout::Entry>| {
        page.contains(&griddo_core::layout::Entry::item(id.clone()))
    };
    pages.position(has).unwrap()
}

#[tokio::test]
async fn my_morning_goes_from_the_cable_to_the_top_of_a_screen() {
    let desk = Desk::new();
    let service = &desk.service;
    let home = desk.connect().await;
    // Something was already being done, and it has to be there in the end.
    let edit = common::move_to_last_screen(&home, "com.anthropic.claude");
    let draft = service.edit(edit, true).await.unwrap();

    service.mark_widgets().await.unwrap();
    let nothing = service.find_widgets().await.unwrap();
    assert_eq!((nothing.new, nothing.changed), (vec![], vec![]));
    desk.iphone.add_claude_widget("medium", "morning");
    let found = service.find_widgets().await.unwrap();

    let [new] = found.new.as_slice() else {
        panic!("one new widget");
    };
    let app = common::app("com.anthropic.claude");
    let last = found.home.draft.layout.pages.len() - 1;
    assert!(found.home.draft.changed);
    assert!(screen_of(&found.home, &app) >= draft.layout.pages.len() - 1);
    let views = &found.home.widgets.widgets;
    let view = views.iter().find(|widget| widget.at == *new).unwrap();
    assert_eq!(view.claude, Some(ClaudeWidget::Unidentified));
    assert_eq!((view.app.as_str(), view.has_choice), ("Claude", true));

    let named = service.name_widget(new.clone(), "Prioridades".into()).await;
    let named = named.unwrap();
    let mut names = named
        .widgets
        .iter()
        .filter_map(|widget| widget.nickname.as_deref());
    assert_eq!(names.next(), Some("Prioridades"));

    let to = Place::Screen {
        screen: last,
        index: 0,
    };
    let picked = vec![Picked::Item {
        id: new.item.clone(),
    }];
    service.edit(Edit::Move { picked, to }, true).await.unwrap();
    let proposal = service.propose().await.unwrap();
    let written = service.write(proposal.fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Done);
    let mut checks = written.aftermath.widgets.iter();
    let check = checks.find(|check| check.name == "Prioridades").unwrap();
    assert!(check.confirmed);
    assert_eq!(desk.iphone.writes(), 1);
}

#[tokio::test]
async fn finding_without_a_start_is_refused() {
    let desk = Desk::new();
    desk.connect().await;
    let failure = desk.service.find_widgets().await.unwrap_err();
    assert_eq!(failure.code, "widget.noBefore");
}

#[tokio::test]
async fn a_name_is_there_after_the_app_is_opened_again() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let widget = home.widgets.widgets[0].at.clone();
    let name = |name: &str| desk.service.name_widget(widget.clone(), name.into());
    name("Tempo de casa").await.unwrap();
    assert_eq!(name(" ").await.unwrap_err().code, "widget.badName");

    let service = desk.restarted();
    let home = service.connect(common::demo_id()).await.unwrap();

    assert_eq!(
        home.widgets.widgets[0].nickname.as_deref(),
        Some("Tempo de casa")
    );
    let left = service
        .forget_nickname("Tempo de casa".into())
        .await
        .unwrap();
    assert!(left.widgets.iter().all(|widget| widget.nickname.is_none()));
}

/// Two widgets made with Claude and a stack of three of them.
async fn with_a_stack(desk: &Desk) -> (WidgetRef, WidgetRef) {
    desk.connect().await;
    desk.service.mark_widgets().await.unwrap();
    for choice in ["water", "trip", "shopping"] {
        desk.iphone.add_claude_widget("small", choice);
    }
    let found = desk.service.find_widgets().await.unwrap().new;
    assert_eq!(found.len(), 3);
    (found[0].clone(), found[1].clone())
}

#[tokio::test]
async fn a_stack_is_made_only_after_the_yes_and_with_nothing_open() {
    let desk = Desk::new();
    let (widget, onto) = with_a_stack(&desk).await;
    let service = &desk.service;
    let change = WidgetChange::Stack {
        widget: widget.item.clone(),
        onto: onto.item.clone(),
    };

    let plan = service.plan_widget_change(change.clone()).await.unwrap();
    assert_eq!(desk.iphone.writes(), 0);
    let refused = service.write_widget_change("other".into()).await;
    assert_eq!(refused.unwrap_err().code, "write.notApproved");
    // A wrong yes takes the plan back too.
    let gone = service.write_widget_change(plan.fingerprint).await;
    assert_eq!(gone.unwrap_err().code, "write.notApproved");

    let plan = service.plan_widget_change(change.clone()).await.unwrap();
    let written = service.write_widget_change(plan.fingerprint).await.unwrap();
    assert_eq!(written.outcome, WriteOutcome::Done);
    let stack: Vec<_> = {
        let widgets = written.home.widgets.widgets.iter();
        widgets
            .filter(|widget| widget.at.item == onto.item)
            .collect()
    };
    assert_eq!(stack.len(), 2);

    let edit = common::move_to_last_screen(&written.home, "com.anthropic.claude");
    service.edit(edit, true).await.unwrap();
    let refused = service.plan_widget_change(change).await.unwrap_err();
    assert_eq!(refused.code, "widget.draftOpen");
}

#[tokio::test]
async fn a_lost_member_is_told_with_what_is_left() {
    let desk = Desk::new();
    let (widget, onto) = with_a_stack(&desk).await;
    let service = &desk.service;
    let mut settings = service.settings().await.unwrap();
    settings.patience.reads = 2;
    settings.patience.wait_ms = 50;
    service.save_settings(settings).await.unwrap();
    let widget = widget.item;
    let change = WidgetChange::Stack {
        widget,
        onto: onto.item,
    };
    let plan = service.plan_widget_change(change).await.unwrap();
    desk.iphone.add_fault(Fault::LosesAStackMember);

    let written = service.write_widget_change(plan.fingerprint).await.unwrap();

    assert_eq!(written.outcome, WriteOutcome::Different);
    let checks = &written.aftermath.widgets;
    let mut pending = checks.iter().filter(|check| !check.confirmed);
    assert!(pending.any(|check| (check.had, check.has) == (2, 1)));
    assert_eq!(desk.iphone.writes(), 1);
}

#[tokio::test]
async fn only_the_demonstration_adds_widgets_by_itself() {
    let desk = Desk::new();
    desk.connect().await;
    let refused = desk.service.add_demo_widget("small".into()).await;
    assert_eq!(refused.unwrap_err().code, "widget.notHere");

    desk.service.start_demo().await.unwrap();
    desk.service.mark_widgets().await.unwrap();
    desk.service.add_demo_widget("small".into()).await.unwrap();
    assert_eq!(desk.service.find_widgets().await.unwrap().new.len(), 1);
}

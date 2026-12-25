//! Finding and removing what is not used.

#![allow(clippy::unwrap_used)]

mod common;

use std::{collections::BTreeMap, time::Duration};

use common::{Desk, app, move_to_last_screen, screens_of};
use griddo_core::{
    backup::BackupReason,
    cleanup::{CleanupApp, CleanupReason, LastUse},
    protect::Protection,
    removal::{Fate, RemovalStep},
    topics::Language,
};
use griddo_service::{Event, Settings};
use griddo_simulator::{Fault, SimulatedIphone};
use pretty_assertions::assert_eq;

const BANK: &str = "com.example.bancoaurora";
const FLASHLIGHT: &str = "com.example.lanternapro";
const QR: &str = "com.example.leitordeqr";
const WAZE: &str = "com.waze.iphone";

fn find<'a>(apps: &'a [CleanupApp], bundle_id: &str) -> &'a CleanupApp {
    apps.iter().find(|app| app.bundle_id == bundle_id).unwrap()
}

fn ids(bundle_ids: &[&str]) -> Vec<String> {
    bundle_ids.iter().map(ToString::to_string).collect()
}

#[tokio::test]
async fn suggests_from_what_the_person_told() {
    let desk = Desk::new();
    desk.connect().await;
    let before = desk.service.cleanup().await.unwrap();
    assert_eq!(find(&before, FLASHLIGHT).suggestion, None);

    let uses = [
        (FLASHLIGHT.to_owned(), Some(LastUse::Never)),
        (BANK.to_owned(), Some(LastUse::Never)),
        (QR.to_owned(), Some(LastUse::Never)),
    ];
    desk.service.set_last_uses(uses.into()).await.unwrap();
    let uses = BTreeMap::from([(QR.to_owned(), None)]);
    let apps = desk.service.set_last_uses(uses).await.unwrap();

    let flashlight = find(&apps, FLASHLIGHT);
    assert_eq!(flashlight.suggestion, Some(CleanupReason::NeverUsed));
    let bank = find(&apps, BANK);
    assert_eq!(bank.protection, Some(Protection::Bank));
    assert_eq!(bank.suggestion, None);
    assert_eq!(find(&apps, QR).last_use, None);
}

#[tokio::test]
async fn tells_the_subject_of_each_app_in_the_chosen_language() {
    let desk = Desk::new();
    desk.connect().await;
    let subject = async |language| {
        let settings = Settings {
            language: Some(language),
            ..Settings::default()
        };
        desk.service.save_settings(settings).await.unwrap();
        let apps = desk.service.cleanup().await.unwrap();
        find(&apps, BANK).subject.clone()
    };

    assert_eq!(subject(Language::PtBr).await, "Finanças");
    assert_eq!(subject(Language::EnUs).await, "Finance");
}

#[tokio::test]
async fn measures_the_data_of_a_few_apps_at_a_time() {
    let desk = Desk::new();
    desk.connect().await;

    let sizes = desk.service.measure_data(ids(&[FLASHLIGHT, QR])).await;

    let expected = [(FLASHLIGHT, 1_000_000), (QR, 1_000_000)];
    let expected = expected.map(|(id, bytes)| (id.to_owned(), bytes));
    assert_eq!(sizes.unwrap(), BTreeMap::from(expected));
    let apps = desk.service.cleanup().await.unwrap();
    assert_eq!(find(&apps, QR).data_bytes, Some(1_000_000));
    assert_eq!(find(&apps, WAZE).data_bytes, None);
}

#[tokio::test]
async fn removes_only_the_list_that_was_approved() {
    let desk = Desk::new();
    let home = desk.connect().await;
    let edit = move_to_last_screen(&home, WAZE);
    desk.service.edit(edit, false).await.unwrap();
    let mut events = desk.service.events();
    let chosen = ids(&[FLASHLIGHT, QR]);

    let failure = desk.service.remove("nothing was planned".into()).await;
    assert_eq!(failure.unwrap_err().code, "removal.notApproved");
    let plan = desk.service.plan_removal(chosen, Vec::new()).await.unwrap();
    assert_eq!(plan.apps.len(), 2);
    let removed = desk.service.remove(plan.fingerprint).await.unwrap();

    assert!(removed.apps.iter().all(|app| app.fate == Fate::Removed));
    assert_eq!(removed.stopped_by, None);
    let home = removed.home.unwrap();
    let copy = home.copy.as_ref().unwrap();
    assert_eq!(copy.reason, BackupReason::AfterRemoval);
    assert!(home.items.iter().all(|item| item.id != app(QR)));
    assert_eq!(screens_of(&home.draft.layout, WAZE), [4]);
    let apps = desk.service.cleanup().await.unwrap();
    assert!(apps.iter().all(|app| app.bundle_id != QR));
    let step = RemovalStep::Copying;
    assert_eq!(events.try_recv().unwrap(), Event::Removal { step });
}

#[tokio::test]
async fn a_plan_is_good_for_one_removal() {
    let desk = Desk::new();
    desk.connect().await;
    desk.iphone.add_fault(Fault::RefusesRemoval(QR.into()));
    let plan = desk.service.plan_removal(ids(&[QR]), Vec::new()).await;
    let fingerprint = plan.unwrap().fingerprint;

    let removed = desk.service.remove(fingerprint.clone()).await.unwrap();
    let again = desk.service.remove(fingerprint).await.unwrap_err();

    let code = Some("device.refused".to_owned());
    assert_eq!(removed.apps[0].fate, Fate::StillThere { code });
    assert_eq!(again.code, "removal.notApproved");
}

#[tokio::test(start_paused = true)]
async fn the_person_can_stop_between_two_removals() {
    let iphone = SimulatedIphone::demo(Duration::from_millis(60));
    let desk = Desk::with([iphone.into_shared()]);
    desk.connect().await;
    let plan = async |chosen: &[&str]| {
        let plan = desk.service.plan_removal(ids(chosen), Vec::new()).await;
        plan.unwrap().fingerprint
    };
    let mut events = desk.service.events();

    let removing = desk.service.remove(plan(&[FLASHLIGHT, QR]).await);
    let stopping = async {
        loop {
            let event = events.recv().await.unwrap();
            let step = RemovalStep::Removing {
                number: 1,
                total: 2,
                name: "Lanterna Pro".into(),
            };
            if event == (Event::Removal { step }) {
                break;
            }
        }
        let changing = desk.service.is_changing();
        desk.service.stop_removal().await.unwrap();
        changing
    };
    let (stopped, changing) = tokio::join!(removing, stopping);
    assert!(changing && !desk.service.is_changing());
    let next = desk.service.remove(plan(&[QR]).await).await.unwrap();

    let stopped = stopped.unwrap();
    let fates: Vec<&Fate> = stopped.apps.iter().map(|app| &app.fate).collect();
    assert_eq!(fates, [&Fate::Removed, &Fate::NotTried]);
    assert_eq!(stopped.stopped_by, None);
    assert_eq!(next.apps[0].fate, Fate::Removed);
}

#[tokio::test(start_paused = true)]
async fn the_person_can_stop_a_removal_that_waits_for_its_turn() {
    let iphone = SimulatedIphone::demo(Duration::from_millis(60));
    let desk = Desk::with([iphone.into_shared()]);
    desk.connect().await;
    let chosen = ids(&[FLASHLIGHT, QR]);
    let plan = desk.service.plan_removal(chosen, Vec::new()).await;

    // The copy has the iPhone while the person asks for the removal and changes their mind.
    let (copy, removed, stopped) = tokio::join!(
        desk.service.save_backup(),
        desk.service.remove(plan.unwrap().fingerprint),
        desk.service.stop_removal(),
    );

    copy.unwrap();
    stopped.unwrap();
    let apps = removed.unwrap().apps;
    assert!(apps.iter().all(|app| app.fate == Fate::NotTried));
}

#[tokio::test]
async fn a_new_protection_takes_back_the_list() {
    let desk = Desk::new();
    desk.connect().await;
    let plan = desk.service.plan_removal(ids(&[QR]), Vec::new()).await;

    let mut settings = Settings::default();
    settings.protections.bundle_ids.insert(QR.into());
    desk.service.save_settings(settings).await.unwrap();
    let failure = desk.service.remove(plan.unwrap().fingerprint).await;

    assert_eq!(failure.unwrap_err().code, "removal.notApproved");
    let apps = desk.service.cleanup().await.unwrap();
    assert_eq!(find(&apps, QR).protection, Some(Protection::Chosen));
}

#[tokio::test]
async fn a_protected_app_needs_a_warning_first() {
    let desk = Desk::new();
    desk.connect().await;

    let failure = desk.service.plan_removal(ids(&[BANK]), Vec::new()).await;
    let plan = desk.service.plan_removal(ids(&[BANK]), ids(&[BANK])).await;

    assert_eq!(failure.unwrap_err().code, "removal.protected");
    assert_eq!(plan.unwrap().apps[0].bundle_id, BANK);
}

#[tokio::test]
async fn a_removal_starts_even_if_the_cable_went_out_and_came_back() {
    let desk = Desk::new();
    desk.connect().await;
    let plan = desk.service.plan_removal(ids(&[QR]), Vec::new()).await;

    desk.plug_again();
    let removed = desk.service.remove(plan.unwrap().fingerprint).await;

    assert_eq!(removed.unwrap().apps[0].fate, Fate::Removed);
}

#[tokio::test]
async fn the_report_comes_even_when_the_cable_is_pulled() {
    let desk = Desk::new();
    desk.connect().await;
    desk.iphone.add_fault(Fault::DropsOnRemoval(QR.into()));
    let chosen = ids(&[QR, FLASHLIGHT]);
    let plan = desk.service.plan_removal(chosen, Vec::new()).await;

    let fingerprint = plan.unwrap().fingerprint;
    let removed = desk.service.remove(fingerprint.clone()).await.unwrap();
    desk.iphone.clear_faults();
    desk.iphone.set_connected(true);
    let again = desk.service.remove(fingerprint).await.unwrap_err();

    let fates: Vec<&Fate> = removed.apps.iter().map(|app| &app.fate).collect();
    assert_eq!(fates, [&Fate::Unknown, &Fate::NotTried]);
    assert_eq!(removed.stopped_by.as_deref(), Some("device.disconnected"));
    assert_eq!(removed.home, None);
    assert_eq!(again.code, "removal.notApproved");
}

//! Removing apps, on good and on bad days.

#![allow(clippy::unwrap_used)]

use std::{ops::ControlFlow, sync::Mutex, time::Duration};

use griddo_core::{
    backup::BackupStore,
    device::{AppSource, DeviceError, DeviceId, DeviceSession, InstalledApp},
    protect::{Protection, Protections},
    removal::{Fate, RemovalError, RemovalPlan, RemovalReport, RemovalStep, remove},
};
use griddo_simulator::{Fault, SimulatedIphone};
use pretty_assertions::assert_eq;
use tempfile::TempDir;
use time::{OffsetDateTime, macros::datetime};

const NOW: OffsetDateTime = datetime!(2026-12-24 14:30:05 -3);
const FARM: &str = "com.example.fazendafeliz";
const RACE: &str = "com.example.corridaneon";
const NETFLIX: &str = "com.netflix.Netflix";
const WHATSAPP: &str = "net.whatsapp.WhatsApp";

struct Day {
    iphone: SimulatedIphone,
    folder: TempDir,
    steps: Mutex<Vec<RemovalStep>>,
}

impl Day {
    fn new() -> Self {
        Self {
            iphone: SimulatedIphone::demo(Duration::ZERO),
            folder: tempfile::tempdir().unwrap(),
            steps: Mutex::default(),
        }
    }

    async fn installed(&self) -> Vec<InstalledApp> {
        self.iphone.apps().await.unwrap()
    }

    async fn plan(&self, chosen: &[&str], warned: &[&str]) -> Result<RemovalPlan, RemovalError> {
        let [chosen, warned] = [chosen, warned].map(owned);
        RemovalPlan::new(
            &chosen,
            &warned,
            &self.installed().await,
            &Protections::default(),
        )
    }

    async fn remove(&self, chosen: &[&str]) -> RemovalReport {
        let plan = self.plan(chosen, &[]).await.unwrap();
        let approved = plan.approve(plan.fingerprint()).unwrap();
        let progress = |step| {
            self.steps.lock().unwrap().push(step);
            ControlFlow::Continue(())
        };
        let copies = BackupStore::new(self.folder.path());
        remove(&self.iphone, &copies, approved, NOW, &progress)
            .await
            .unwrap()
    }

    async fn has(&self, bundle_id: &str) -> bool {
        let installed = self.installed().await;
        installed.iter().any(|app| app.bundle_id == bundle_id)
    }
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

fn fates(report: &RemovalReport) -> Vec<&Fate> {
    report.apps.iter().map(|app| &app.fate).collect()
}

#[tokio::test]
async fn removes_one_by_one_after_a_copy_and_lists_again() {
    let day = Day::new();
    let screens = day.iphone.screens();

    let report = day.remove(&[FARM, RACE]).await;

    assert_eq!(fates(&report), [&Fate::Removed, &Fate::Removed]);
    assert_eq!(report.stopped_by, None);
    assert!(!day.has(FARM).await && !day.has(RACE).await);
    assert!(day.has(NETFLIX).await);
    let copies = BackupStore::new(day.folder.path());
    let device = DeviceId::new("SIMULATED-DEMO");
    assert_eq!(copies.read(&device, &report.backup.id).unwrap(), screens);
    let removing = |number: usize, name: &str| RemovalStep::Removing {
        number,
        total: 2,
        name: name.to_owned(),
    };
    assert_eq!(
        *day.steps.lock().unwrap(),
        [
            RemovalStep::Copying,
            removing(1, "Fazenda Feliz"),
            removing(2, "Corrida Neon"),
            RemovalStep::Checking,
        ]
    );
}

#[tokio::test]
async fn accepts_only_apps_that_can_leave() {
    let day = Day::new();

    let error = |result: Result<RemovalPlan, RemovalError>| result.unwrap_err().code();
    assert_eq!(error(day.plan(&[], &[]).await), "removal.nothingChosen");
    let missing = day.plan(&["com.example.missing"], &[]).await;
    assert_eq!(error(missing), "removal.notInstalled");
    let mut of_ios = day.installed().await;
    of_ios[0].source = AppSource::System;
    let chosen = [of_ios[0].bundle_id.clone()];
    let of_ios = RemovalPlan::new(&chosen, &chosen, &of_ios, &Protections::default());
    assert_eq!(error(of_ios), "removal.partOfIos");
    assert!(matches!(
        day.plan(&[FARM, WHATSAPP], &[]).await,
        Err(RemovalError::Protected { bundle_id, protection: Protection::Message })
            if bundle_id == WHATSAPP
    ));
}

#[tokio::test]
async fn a_protected_app_needs_the_person_to_read_the_warning() {
    let day = Day::new();

    let plan = day.plan(&[WHATSAPP, WHATSAPP], &[WHATSAPP]).await.unwrap();

    assert_eq!(plan.apps().len(), 1);
}

#[tokio::test]
async fn removes_nothing_without_the_yes_to_this_very_list() {
    let day = Day::new();
    let small = day.plan(&[FARM], &[]).await.unwrap();
    let large = day.plan(&[FARM, RACE], &[]).await.unwrap();

    let result = large.approve(small.fingerprint());

    assert!(matches!(result, Err(RemovalError::NotApproved)));
}

#[tokio::test]
async fn removes_nothing_when_the_copy_cannot_be_made() {
    let day = Day::new();
    let blocked = day.folder.path().join("blocked");
    std::fs::write(&blocked, "a file where the folder should be").unwrap();
    let plan = day.plan(&[FARM], &[]).await.unwrap();
    let approved = plan.approve(plan.fingerprint()).unwrap();

    let copies = BackupStore::new(blocked);
    let go_on = |_| ControlFlow::Continue(());
    let result = remove(&day.iphone, &copies, approved, NOW, &go_on).await;

    assert!(matches!(result, Err(RemovalError::Backup(_))));
    assert!(day.has(FARM).await);
}

#[tokio::test]
async fn goes_on_when_the_iphone_refuses_one_app() {
    let day = Day::new();
    day.iphone.add_fault(Fault::RefusesRemoval(FARM.into()));

    let report = day.remove(&[FARM, RACE]).await;

    let refused = Fate::StillThere {
        code: Some("device.refused".into()),
    };
    assert_eq!(fates(&report), [&refused, &Fate::Removed]);
    assert_eq!(report.stopped_by, None);
}

#[tokio::test]
async fn stops_before_the_next_one_when_the_person_asks() {
    let day = Day::new();
    let plan = day.plan(&[FARM, RACE], &[]).await.unwrap();
    let approved = plan.approve(plan.fingerprint()).unwrap();
    let copies = BackupStore::new(day.folder.path());
    let only_the_first = |step| match step {
        RemovalStep::Removing { number: 2, .. } => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    };

    let report = remove(&day.iphone, &copies, approved, NOW, &only_the_first)
        .await
        .unwrap();

    assert_eq!(fates(&report), [&Fate::Removed, &Fate::NotTried]);
    assert_eq!(report.stopped_by, None);
    assert!(day.has(RACE).await);
}

#[tokio::test]
async fn stops_when_the_cable_is_pulled() {
    let day = Day::new();
    day.iphone.add_fault(Fault::DropsOnRemoval(RACE.into()));

    let report = day.remove(&[FARM, RACE, NETFLIX]).await;

    let expected = [&Fate::Unknown, &Fate::Unknown, &Fate::NotTried];
    assert_eq!(fates(&report), expected);
    assert_eq!(report.stopped_by, Some(DeviceError::Disconnected));
}

#[tokio::test]
async fn does_not_say_that_an_app_stays_when_it_may_be_on_its_way_out() {
    let day = Day::new();
    day.iphone.add_fault(Fault::RemovesLate(FARM.into()));

    let report = day.remove(&[FARM, RACE]).await;

    assert_eq!(fates(&report), [&Fate::Unknown, &Fate::NotTried]);
    let expected = Some(DeviceError::TimedOut(Duration::ZERO));
    assert_eq!(report.stopped_by, expected);
    assert!(!day.has(FARM).await);
}

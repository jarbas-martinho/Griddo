//! Choosing which apps may leave.

use griddo_core::{
    cleanup::{CleanupPolicy, CleanupReason, LastUse, LastUses, review},
    device::{AppSource, DataSizes, InstalledApp},
    protect::{Protection, Protections},
    topics::Language,
};
use pretty_assertions::assert_eq;
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 24);

fn app(name: &str, genre: u32) -> InstalledApp {
    InstalledApp {
        bundle_id: format!("com.example.{name}"),
        name: name.to_owned(),
        version: None,
        source: AppSource::User,
        offloaded: false,
        app_bytes: Some(100),
        genres: vec![genre],
    }
}

fn used(name: &str, date: Date) -> (String, LastUse) {
    (format!("com.example.{name}"), LastUse::On { date })
}

fn suggestions(
    apps: &[InstalledApp],
    last_uses: &LastUses,
    policy: CleanupPolicy,
) -> Vec<(String, Option<CleanupReason>)> {
    let protections = Protections::default();
    let sizes = DataSizes::new();
    let language = Language::PtBr;
    review(
        apps,
        &sizes,
        last_uses,
        &protections,
        policy,
        TODAY,
        language,
    )
    .into_iter()
    .map(|app| (app.name, app.suggestion))
    .collect()
}

#[test]
fn suggests_what_was_not_opened_for_more_than_three_weeks() {
    let apps = ["limit", "recent", "tomorrow", "unknown", "old", "never"].map(|n| app(n, 6014));
    let mut last_uses = LastUses::from([
        used("limit", date!(2026 - 12 - 03)),
        used("recent", TODAY),
        used("tomorrow", date!(2026 - 12 - 25)),
        used("old", date!(2026 - 12 - 02)),
    ]);
    last_uses.insert("com.example.never".into(), LastUse::Never);

    let default = suggestions(&apps, &last_uses, CleanupPolicy::default());

    assert_eq!(
        default,
        [
            ("never".into(), Some(CleanupReason::NeverUsed)),
            ("old".into(), Some(CleanupReason::NotUsedFor { days: 22 })),
            ("limit".into(), None),
            ("recent".into(), None),
            ("tomorrow".into(), None),
            ("unknown".into(), None),
        ]
    );
    let longer = CleanupPolicy {
        unused_days: 60,
        ..CleanupPolicy::default()
    };
    let suggested = suggestions(&apps, &last_uses, longer)
        .into_iter()
        .filter(|(_, suggestion)| suggestion.is_some());
    assert_eq!(suggested.count(), 1);
}

#[test]
fn never_suggests_a_protected_app_and_says_why() {
    let apps = [app("bank", 6015)];
    let last_uses = LastUses::from([("com.example.bank".to_owned(), LastUse::Never)]);

    let review = review(
        &apps,
        &DataSizes::new(),
        &last_uses,
        &Protections::default(),
        CleanupPolicy::default(),
        TODAY,
        Language::PtBr,
    );

    assert_eq!(review[0].protection, Some(Protection::Bank));
    assert_eq!(review[0].suggestion, None);
    assert_eq!(review[0].idle, Some(CleanupReason::NeverUsed));
    assert_eq!(review[0].last_use, Some(LastUse::Never));
}

#[test]
fn an_offloaded_app_is_a_candidate_unless_it_was_used_or_the_person_prefers_not() {
    let mut apps = [app("away", 6014), app("used", 6014)];
    for app in &mut apps {
        app.offloaded = true;
    }
    let last_uses = LastUses::from([used("used", TODAY)]);

    let suggested = suggestions(&apps, &last_uses, CleanupPolicy::default());
    let policy = CleanupPolicy {
        offloaded: false,
        ..CleanupPolicy::default()
    };
    let without = suggestions(&apps, &last_uses, policy);

    assert_eq!(suggested[0].1, Some(CleanupReason::Offloaded));
    assert_eq!(suggested[1].1, None);
    assert!(without.iter().all(|(_, suggestion)| suggestion.is_none()));
}

#[test]
fn leaves_ios_apps_out_and_puts_the_largest_first() {
    let mut system = app("system", 6002);
    system.source = AppSource::System;
    let apps = [app("small", 6014), system, app("large", 6014)];
    let sizes = DataSizes::from([("com.example.large".to_owned(), 5_000)]);

    let review = review(
        &apps,
        &sizes,
        &LastUses::new(),
        &Protections::default(),
        CleanupPolicy::default(),
        TODAY,
        Language::PtBr,
    );

    let sizes = review.iter().map(|app| (&*app.name, app.total_bytes()));
    let sizes: Vec<_> = sizes.collect();
    assert_eq!(sizes, [("large", 5_100), ("small", 100)]);
    assert_eq!(review[1].data_bytes, None);
}

#[test]
fn dates_are_plain_text_for_the_interface() {
    let on = LastUse::On { date: TODAY };

    let json = serde_json::to_value(on).unwrap_or_default();

    let expected = serde_json::json!({ "type": "on", "date": "2026-12-24" });
    assert_eq!(json, expected);
    assert_eq!(serde_json::from_value::<LastUse>(json).ok(), Some(on));
}

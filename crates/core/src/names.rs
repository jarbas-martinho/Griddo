//! Names for what the iPhone does not name.

use std::{collections::HashMap, sync::LazyLock};

use crate::topics::Language;

type Names = HashMap<Language, String>;

/// The apps that come with iOS. The iPhone only tells the name of one that is on a screen.
#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static IOS_APPS: LazyLock<HashMap<String, Names>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/ios_apps.json")).expect("apps of iOS")
});

pub(crate) fn of_ios_app(bundle_id: &str, language: Language) -> Option<&'static str> {
    let names = IOS_APPS.get(bundle_id)?;
    names.get(&language).map(String::as_str)
}

/// The end of the identifier, which is often close to the name and does not tell whose the app is.
pub fn end_of_identifier(bundle_id: &str) -> &str {
    let mut parts = bundle_id.rsplit('.');
    parts.find(|part| !part.is_empty()).unwrap_or_default()
}

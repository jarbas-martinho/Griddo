//! Apps that Griddo never suggests removing on its own.
//!
//! Banks, passwords, messages, documents, health, and photos, videos or notes that may exist
//! only on the iPhone. A person can still choose to remove one, after being warned.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use serde::{Deserialize, Serialize};

use crate::matcher::{AppFacts, Description, Words};

/// Why an app is protected, from the most to the least serious.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Protection {
    /// The person asked for it.
    Chosen,
    /// Passwords and login codes.
    Password,
    /// Identity, licenses and government.
    Document,
    Bank,
    /// Health plans, records and measurements.
    Health,
    Message,
    /// Photos, videos, recordings and notes.
    Media,
}

/// Apps that the person wants to protect besides the ones that Griddo knows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OwnProtections {
    pub bundle_ids: BTreeSet<String>,
    /// Whole words that protect any app with them in the name.
    pub words: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuiltIn {
    /// Games have names like "Neon Bank" and are neither.
    game_genres: BTreeSet<u32>,
    /// Well-known apps whose content is online, in spite of a genre that suggests otherwise.
    kept_on_servers: BTreeSet<String>,
    #[serde(flatten)]
    descriptions: BTreeMap<Protection, Description>,
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static BUILT_IN: LazyLock<BuiltIn> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/protected.json")).expect("valid protected apps")
});

/// Every protection in force. The built-in ones cannot be turned off.
#[derive(Clone, Debug, Default)]
pub struct Protections {
    bundle_ids: BTreeSet<String>,
    words: Words,
}

impl Protections {
    pub fn new(own: &OwnProtections) -> Self {
        Self {
            bundle_ids: own.bundle_ids.clone(),
            words: Words::new(own.words.iter().map(String::as_str)),
        }
    }

    /// Why the app is protected, or `None` when it is not.
    pub fn of<'a>(&self, app: impl Into<AppFacts<'a>>) -> Option<Protection> {
        let app = app.into();
        if self.bundle_ids.contains(app.bundle_id) || self.words.are_in(app.name) {
            return Some(Protection::Chosen);
        }
        let find = |fits: fn(&Description, AppFacts<'a>) -> bool| {
            let mut descriptions = BUILT_IN.descriptions.iter();
            let found = descriptions.find(|(_, description)| fits(description, app));
            found.map(|(protection, _)| *protection)
        };
        let main_genre = app.genres.first();
        let is_game = main_genre.is_some_and(|genre| BUILT_IN.game_genres.contains(genre));
        let is_online = BUILT_IN.kept_on_servers.contains(app.bundle_id);
        find(Description::fits_id)
            .or_else(|| find(Description::fits_words).filter(|_| !is_game))
            .or_else(|| find(Description::fits_genre).filter(|_| !is_game && !is_online))
    }
}

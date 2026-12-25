//! Subjects of apps, which give the folders their names.

use std::{collections::BTreeMap, sync::LazyLock};

use serde::{Deserialize, Serialize};

use crate::matcher::{AppFacts, Description};

/// Languages that Griddo speaks.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Language {
    #[serde(rename = "pt-BR")]
    PtBr,
    #[default]
    #[serde(rename = "en-US")]
    EnUs,
}

/// A subject such as finance or games.
#[derive(Debug, Deserialize)]
pub struct Topic {
    id: String,
    names: BTreeMap<Language, String>,
    #[serde(flatten)]
    description: Description,
}

impl Topic {
    /// Apps for work, which can have a screen of their own.
    pub const WORK: &str = "work";

    /// All of them, in the order in which their folders appear. The last one takes the apps
    /// that fit nowhere else.
    pub fn all() -> &'static [Self] {
        &TOPICS
    }

    /// Finds the subject of an app: by its id, then by its name, then by its genre.
    pub fn of<'a>(app: impl Into<AppFacts<'a>>) -> &'static Self {
        let app = app.into();
        let find = |fits: fn(&Description, AppFacts<'a>) -> bool| {
            TOPICS.iter().find(|topic| fits(&topic.description, app))
        };
        find(Description::fits_id)
            .or_else(|| find(Description::fits_words))
            .or_else(|| find(Description::fits_genre))
            .or_else(|| find(Description::fits_prefix))
            .unwrap_or_else(|| Self::other())
    }

    /// The subject of whatever has no other.
    pub fn other() -> &'static Self {
        &TOPICS[TOPICS.len() - 1]
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Short name for a folder.
    pub fn name(&self, language: Language) -> &str {
        self.names.get(&language).unwrap_or(&self.id)
    }

    /// The name in every language.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.names.values().map(String::as_str)
    }
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static TOPICS: LazyLock<Vec<Topic>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/topics.json")).expect("topics"));

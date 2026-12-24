//! Recognizing apps by their id, name and App Store genre.

use serde::Deserialize;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::{device::InstalledApp, item::Item};

/// What is known about an app.
#[derive(Clone, Copy, Debug)]
pub struct AppFacts<'a> {
    pub bundle_id: &'a str,
    pub name: &'a str,
    pub genres: &'a [u32],
}

impl<'a> From<&'a InstalledApp> for AppFacts<'a> {
    fn from(app: &'a InstalledApp) -> Self {
        Self {
            bundle_id: &app.bundle_id,
            name: &app.name,
            genres: &app.genres,
        }
    }
}

impl<'a> AppFacts<'a> {
    /// What the home screen says about an item. The list of installed apps, when it is there,
    /// adds the genres.
    pub fn of_item(item: &'a Item, apps: &'a [InstalledApp]) -> Self {
        let bundle_id = item.bundle_id().unwrap_or_default();
        let app = apps.iter().find(|app| app.bundle_id == bundle_id);
        Self {
            bundle_id,
            name: item.title(),
            genres: app.map_or(&[], |app| &app.genres),
        }
    }
}

/// A description that fits some apps.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Description {
    genres: Vec<u32>,
    bundle_ids: Vec<String>,
    prefixes: Vec<String>,
    words: Words,
}

impl Description {
    pub(crate) fn fits_id(&self, app: AppFacts<'_>) -> bool {
        self.bundle_ids.iter().any(|id| id == app.bundle_id)
    }

    pub(crate) fn fits_prefix(&self, app: AppFacts<'_>) -> bool {
        let mut prefixes = self.prefixes.iter();
        prefixes.any(|prefix| app.bundle_id.starts_with(prefix))
    }

    pub(crate) fn fits_words(&self, app: AppFacts<'_>) -> bool {
        self.words.are_in(app.name)
    }

    pub(crate) fn fits_genre(&self, app: AppFacts<'_>) -> bool {
        self.genres.iter().any(|genre| app.genres.contains(genre))
    }
}

/// Words and expressions to look for in the name of an app.
///
/// Only whole words count, so that "Pinterest" is not taken for the bank "Inter". Capital
/// letters and accents make no difference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "Vec<String>")]
pub(crate) struct Words(Vec<Vec<String>>);

impl From<Vec<String>> for Words {
    fn from(expressions: Vec<String>) -> Self {
        Self::new(expressions.iter().map(String::as_str))
    }
}

impl Words {
    pub(crate) fn new<'a>(expressions: impl IntoIterator<Item = &'a str>) -> Self {
        let expressions = expressions.into_iter().map(words_of);
        Self(expressions.filter(|words| !words.is_empty()).collect())
    }

    pub(crate) fn are_in(&self, name: &str) -> bool {
        let name = words_of(name);
        let mut expressions = self.0.iter();
        expressions.any(|words| name.windows(words.len()).any(|part| part == words))
    }
}

/// Whether two names have the same words, whatever the accents and capital letters.
pub(crate) fn is_same_name(one: &str, other: &str) -> bool {
    words_of(one) == words_of(other)
}

fn words_of(text: &str) -> Vec<String> {
    let plain: String = text
        .nfkd()
        .filter(|char| !is_combining_mark(*char))
        .collect();
    plain
        .to_lowercase()
        .split(|char: char| !char.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_whole_words_whatever_the_accents_and_capitals() {
        let words = Words::new(["Itaú", "inter", "mercado pago", "e título"]);

        for name in [
            "ITAU",
            "Banco Itaú",
            "Inter: conta digital",
            "Mercado Pago",
            "e-Título",
            "E-TI\u{301}TULO",
        ] {
            assert!(words.are_in(name), "{name}");
        }
        for name in ["Pinterest", "Internet", "Mercado Livre", "Pago Mercado", ""] {
            assert!(!words.are_in(name), "{name}");
        }
        assert!(!Words::new(["", " - "]).are_in("anything"));
    }
}

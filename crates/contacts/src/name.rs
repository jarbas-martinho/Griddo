//! Names written in a hurry: only in capital letters, or with spaces to spare.

use std::{collections::BTreeMap, sync::LazyLock};

use serde::Deserialize;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Deserialize)]
struct Names {
    /// Words that stay in small letters in the middle of a name.
    small: Vec<String>,
    /// Short forms of a treatment, which have no vowel to tell them from an acronym.
    titles: BTreeMap<String, String>,
    /// Words that are in capital letters for good.
    keep: Vec<String>,
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static DATA: LazyLock<Names> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/names.json")).expect("valid words of names")
});

/// Takes off the spaces that nobody sees.
pub fn without_extra_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether somebody wrote it all with the same size of letters.
pub fn is_shouted(text: &str) -> bool {
    has_only(text, char::is_uppercase)
}

pub fn is_whispered(text: &str) -> bool {
    has_only(text, char::is_lowercase)
}

fn has_only(text: &str, size: impl Fn(char) -> bool) -> bool {
    let mut letters = text
        .chars()
        .filter(|letter| letter.is_uppercase() || letter.is_lowercase())
        .peekable();
    letters.peek().is_some() && letters.all(size)
}

/// `JOÃO DA SILVA` becomes `João da Silva`. `is_first` says that nothing comes before it.
pub fn capitalized(text: &str, is_first: bool) -> String {
    let words = text.split(' ').enumerate();
    let words = words.map(|(place, word)| capitalized_word(word, is_first && place == 0));
    words.collect::<Vec<_>>().join(" ")
}

fn capitalized_word(word: &str, is_first: bool) -> String {
    let small = word.to_lowercase();
    let core = small.trim_matches(|letter: char| !letter.is_alphanumeric());
    if DATA.keep.iter().any(|kept| kept.to_lowercase() == core) {
        return word.to_uppercase();
    }
    if let Some(title) = DATA.titles.get(core) {
        return small.replacen(core, title, 1);
    }
    if !is_first && DATA.small.iter().any(|own| own == &small) {
        return small;
    }
    // "JP" and "TV" are not words.
    if !small.chars().any(is_vowel) {
        return word.to_owned();
    }
    let mut starts = true;
    let letters = small.chars().flat_map(|letter| {
        let is_start = std::mem::replace(&mut starts, !letter.is_alphanumeric());
        let large = is_start.then(|| letter.to_uppercase());
        let same = (!is_start).then_some(letter);
        large.into_iter().flatten().chain(same)
    });
    letters.collect()
}

/// Without accents and capital letters, to compare.
/// The text without accents and in small letters, to compare and to put in order.
pub fn plain(text: &str) -> String {
    let letters = text.nfd().filter(|letter| !is_combining_mark(*letter));
    letters.collect::<String>().to_lowercase()
}

fn is_vowel(letter: char) -> bool {
    letter
        .nfd()
        .next()
        .is_some_and(|base| "aeiouy".contains(base))
}

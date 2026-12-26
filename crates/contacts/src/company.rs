//! The name of a company written in the name of a person, which is how many people remember where
//! somebody is from.

use std::{collections::BTreeSet, sync::LazyLock};

use serde::{Deserialize, Serialize};

use crate::{
    card::Card,
    fields::Fields,
    name::{capitalized, is_shouted, is_whispered, plain},
};

/// Why some words look like a company.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "CompanyClue"))]
pub enum Clue {
    /// One of the words is a kind of company, such as "clinic".
    Word {
        word: String,
    },
    /// There is no person in the name.
    WholeName,
    Dash,
    Parentheses,
    /// Somebody else works there.
    SameAsOthers,
    Ai,
}

/// Words that tell a company from a person, in small letters and without accents.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Words {
    /// What a company starts with.
    kinds: BTreeSet<String>,
    /// What only the name of a company ends with.
    endings: BTreeSet<String>,
    /// What a company does, which usually comes after the name of the owner.
    trades: BTreeSet<String>,
    never_companies: BTreeSet<String>,
    /// Words that only tie the person to the company.
    links: BTreeSet<String>,
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static DATA: LazyLock<Words> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/companies.json")).expect("valid words of companies")
});

/// The companies that the contacts already have, to recognize them in other names.
#[derive(Clone, Debug, Default)]
pub struct Companies(BTreeSet<Vec<String>>);

impl Companies {
    pub fn of<'a>(cards: impl IntoIterator<Item = &'a Card>) -> Self {
        let cards = cards.into_iter().filter(|card| !card.is_list());
        let names = cards.map(|card| words_of(&card.company()));
        Self(names.filter(|words| !words.is_empty()).collect())
    }

    fn has(&self, words: &[Word]) -> bool {
        let words: Vec<String> = words.iter().map(|word| word.plain.clone()).collect();
        self.0.contains(&words)
    }
}

/// A company that was found in a name.
pub(crate) struct Found {
    /// The contact with the company in its own field.
    pub fields: Fields,
    pub clue: Clue,
    pub is_guess: bool,
}

#[derive(Clone)]
struct Word {
    text: String,
    plain: String,
    /// Which part of the name it is in, in the order of speaking.
    part: usize,
}

fn words_of(text: &str) -> Vec<String> {
    let words = text.split_whitespace().map(bare);
    words.filter(|word| !word.is_empty()).collect()
}

/// Without accents, capital letters and marks around it.
fn bare(word: &str) -> String {
    let plain = plain(word);
    plain
        .trim_matches(|letter: char| !letter.is_alphanumeric())
        .to_owned()
}

fn words(fields: &Fields) -> Vec<Word> {
    let parts = [
        &fields.prefix,
        &fields.first,
        &fields.middle,
        &fields.last,
        &fields.suffix,
    ];
    let words = parts.iter().enumerate().flat_map(|(part, text)| {
        text.split_whitespace().map(move |text| Word {
            text: text.to_owned(),
            plain: bare(text),
            part,
        })
    });
    words.collect()
}

const SEPARATORS: [&str; 5] = ["-", "\u{2013}", "\u{2014}", "|", "/"];

/// Looks for a company in the name of a contact that has none.
pub(crate) fn find(fields: &Fields, others: &Companies) -> Option<Found> {
    if !fields.company.is_empty() {
        return None;
    }
    let words = words(fields);
    let is_kind = |word: &Word| DATA.kinds.contains(&word.plain);
    if let Some((start, end)) = parentheses(&words) {
        return apart(fields, &words, start, end, Clue::Parentheses, others);
    }
    let dash = words
        .iter()
        .position(|word| SEPARATORS.contains(&word.text.as_str()));
    if let Some(dash) = dash.filter(|dash| *dash > 0) {
        let start = dash + 1;
        return apart(fields, &words, start, words.len(), Clue::Dash, others);
    }
    if let Some(start) = words.iter().position(is_kind) {
        let word = words.get(start)?.text.clone();
        // The oldest way to say it: "ana da padaria", where the company has no name.
        let is_common = word.chars().next().is_some_and(char::is_lowercase);
        let is_guess = is_common && !is_whispered(&fields.person()) || words.len() == 1;
        let clue = if start == 0 {
            Clue::WholeName
        } else {
            Clue::Word { word }
        };
        return moved(fields, &words, start, words.len(), clue, is_guess);
    }
    let last = words.last()?;
    let is_ending = DATA.endings.contains(&last.plain);
    if words.len() > 1 && (is_ending || DATA.trades.contains(&last.plain)) {
        return moved(fields, &words, 0, words.len(), Clue::WholeName, !is_ending);
    }
    // The longest one that ends the name and leaves somebody in it.
    let start = (1..words.len()).find(|start| others.has(&words[*start..]))?;
    let is_guess = words.len() - start == 1;
    moved(
        fields,
        &words,
        start,
        words.len(),
        Clue::SameAsOthers,
        is_guess,
    )
}

/// Takes the company that somebody, or an AI, says that is in the name. `None` when it is not
/// there.
pub(crate) fn take_out(fields: &Fields, company: &str, clue: Clue) -> Option<Found> {
    let wanted = words_of(company);
    let words = words(fields);
    if wanted.is_empty() || !fields.company.is_empty() {
        return None;
    }
    let plain: Vec<&str> = words.iter().map(|word| word.plain.as_str()).collect();
    let start = plain.windows(wanted.len()).rposition(|own| own == wanted)?;
    moved(fields, &words, start, start + wanted.len(), clue, true)
}

/// Puts the contact in a company. When the name of the company is also in the end of the name of
/// the person, it leaves from there.
pub fn with_company(fields: &Fields, company: &str) -> Fields {
    let company = crate::name::without_extra_spaces(company);
    let mut open = fields.clone();
    open.company.clear();
    let found = take_out(&open, &company, Clue::SameAsOthers);
    let is_last = |found: &Found| {
        let ends = words_of(&fields.person());
        let own = words_of(&company);
        found.fields.is_company || ends.ends_with(&own)
    };
    let mut fields = match found.filter(is_last) {
        Some(found) => found.fields,
        None => open,
    };
    fields.company = company;
    fields
}

/// What is between parentheses at the end of the name.
fn parentheses(words: &[Word]) -> Option<(usize, usize)> {
    let start = words.iter().position(|word| word.text.starts_with('('))?;
    let is_end = words.last().is_some_and(|word| word.text.ends_with(')'));
    (start > 0 && is_end).then_some((start, words.len()))
}

/// What the person set apart is a company, unless it is something else that people write there.
fn apart(
    fields: &Fields,
    words: &[Word],
    start: usize,
    end: usize,
    clue: Clue,
    others: &Companies,
) -> Option<Found> {
    let own = words.get(start..end).filter(|own| !own.is_empty())?;
    let is_other = |word: &Word| {
        let is_link = DATA.links.contains(&word.plain);
        is_link || word.plain.is_empty() || DATA.never_companies.contains(&word.plain)
    };
    if own.iter().all(is_other) {
        return None;
    }
    let is_sure = others.has(own)
        || own.iter().any(|word| DATA.kinds.contains(&word.plain))
        || own
            .last()
            .is_some_and(|word| DATA.endings.contains(&word.plain));
    // In small letters it is a note, such as "met in the bus".
    let starts_small = own[0]
        .text
        .trim_start_matches('(')
        .starts_with(char::is_lowercase);
    if !is_sure
        && (starts_small
            || own
                .iter()
                .any(|word| DATA.never_companies.contains(&word.plain)))
    {
        return None;
    }
    moved(fields, words, start, end, clue, !is_sure)
}

/// Takes some words from the name to the company.
fn moved(
    fields: &Fields,
    words: &[Word],
    start: usize,
    end: usize,
    clue: Clue,
    is_guess: bool,
) -> Option<Found> {
    let company: Vec<&str> = words
        .get(start..end)?
        .iter()
        .map(|word| word.text.as_str())
        .collect();
    let company = company.join(" ");
    let company = match company.strip_prefix('(') {
        Some(inside) => inside.strip_suffix(')').unwrap_or(inside).trim().to_owned(),
        None => company,
    };
    let mut before = words.get(..start)?.to_vec();
    let is_loose =
        |word: &Word| SEPARATORS.contains(&word.text.as_str()) || DATA.links.contains(&word.plain);
    while before.last().is_some_and(is_loose) {
        before.pop();
    }
    let rest: Vec<Word> = before
        .into_iter()
        .chain(words.get(end..)?.iter().cloned())
        .collect();
    let person = fields.person();
    let fixes_letters = is_shouted(&person) || is_whispered(&person);
    let part = |place: usize| {
        let own = rest.iter().filter(|word| word.part == place);
        let own: Vec<&str> = own.map(|word| word.text.as_str()).collect();
        let text = own.join(" ");
        if fixes_letters {
            capitalized(&text, place == 1)
        } else {
            text
        }
    };
    let is_company = rest.is_empty();
    let mut fields = Fields {
        prefix: part(0),
        first: part(1),
        middle: part(2),
        last: part(3),
        suffix: part(4),
        company,
        is_company,
        ..fields.clone()
    };
    // What is left of a name that was all in one place.
    if fields.first.is_empty() && fields.prefix.is_empty() && !fields.last.is_empty() {
        fields.first = std::mem::take(&mut fields.last);
    }
    (!fields.company.is_empty()).then_some(Found {
        fields,
        clue,
        is_guess,
    })
}

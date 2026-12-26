//! What could be tidier in a card. The person decides each one.

use std::fmt;

use serde::Serialize;

use crate::{
    card::{Card, CardError, Edit},
    name::{capitalized, is_shouted, is_whispered, without_extra_spaces},
    phone::{Added, PhoneReading, PhoneRules, read},
};

/// Why something is suggested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// The number has no country, so it only works at home.
    Country,
    NinthDigit,
    AreaCode,
    /// The name is all in capital letters, or all in small ones.
    Letters,
    Spaces,
}

/// A change to one thing in a card.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub reason: Reason,
    pub before: String,
    pub after: String,
    /// Whether it is better that somebody looks at it, instead of accepting many at once.
    pub is_guess: bool,
    #[serde(skip)]
    pub(crate) edits: Vec<Edit>,
}

/// It has the data of a person.
impl fmt::Debug for Suggestion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Suggestion({:?}, …)", self.reason)
    }
}

/// Looks at one card. A list of contacts has nothing to tidy.
pub fn suggestions(card: &Card, rules: &PhoneRules) -> Vec<Suggestion> {
    if card.is_list() {
        return Vec::new();
    }
    let phones = card.phones().filter_map(|(line, text)| {
        let PhoneReading::Fix(fix) = read(&text, rules) else {
            return None;
        };
        let reason = match fix.adds {
            Added::Country => Reason::Country,
            Added::NinthDigit => Reason::NinthDigit,
            Added::AreaCode => Reason::AreaCode,
        };
        let from = parts_of(card, line);
        Some(Suggestion {
            reason,
            before: text,
            after: fix.number.clone(),
            is_guess: fix.is_guess,
            edits: vec![Edit {
                line,
                from,
                to: vec![fix.number],
            }],
        })
    });
    name(card).into_iter().chain(phones).collect()
}

impl Card {
    /// Does what the person accepted. If the card changed since then, nothing is done.
    pub fn accept(&mut self, suggestion: &Suggestion) -> Result<(), CardError> {
        self.rewrite(&suggestion.edits)
    }
}

/// The name is in two lines, in parts and as it shows up, and they change together.
fn name(card: &Card) -> Option<Suggestion> {
    let line_of = |name| card.all(name).next().map(|(line, _)| line);
    let lines: Vec<usize> = [line_of("FN"), line_of("N")]
        .into_iter()
        .flatten()
        .collect();
    let before = card.full_name();
    // The name of a company may be in capital letters on purpose, and so may a lone word.
    let is_person = !card.is_company() && before != card.company();
    let has_size = is_shouted(&before) || is_whispered(&before);
    let fixes_letters = is_person && has_size;
    let edits: Vec<Edit> = lines
        .into_iter()
        .filter_map(|line| {
            let from = parts_of(card, line);
            let to = from.iter().enumerate().map(|(place, part)| {
                let part = without_extra_spaces(part);
                // In the parts, the family name comes first and may start with "da".
                let is_first = from.len() == 1 || place == 1;
                if fixes_letters {
                    capitalized(&part, is_first)
                } else {
                    part
                }
            });
            let to: Vec<String> = to.collect();
            (from != to).then_some(Edit { line, from, to })
        })
        .collect();
    if edits.is_empty() {
        return None;
    }
    let mut tidy = card.clone();
    tidy.rewrite(&edits).ok()?;
    let after = tidy.full_name();
    let changes_letters = before != after;
    Some(Suggestion {
        reason: if changes_letters {
            Reason::Letters
        } else {
            Reason::Spaces
        },
        // Without the letters, only the spaces tell the two apart.
        before: if changes_letters {
            before.clone()
        } else {
            shown(card)
        },
        after,
        is_guess: changes_letters && !before.contains(' '),
        edits,
    })
}

/// The name with the spaces that it has.
fn shown(card: &Card) -> String {
    let written = card.first("FN").or_else(|| card.first("N"));
    written
        .map(|property| property.parts().join(" "))
        .unwrap_or_default()
}

fn parts_of(card: &Card, line: usize) -> Vec<String> {
    let mut properties = card.properties();
    let property = properties.find(|(number, _)| *number == line);
    property.map_or_else(Vec::new, |(_, property)| property.parts())
}

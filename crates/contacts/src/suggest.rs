//! What could be tidier in a card. The person decides each one.

use std::fmt;

use serde::Serialize;

use crate::{
    card::{Card, CardError, Edit},
    company::{Clue, Companies, Found, find, take_out},
    copies::sha256,
    fields::Fields,
    name::{capitalized, is_shouted, is_whispered, without_extra_spaces},
    phone::{Added, PhoneReading, PhoneRules, read},
};

/// Why something is suggested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "TipReason"))]
pub enum Reason {
    /// The number has no country, so it only works at home.
    Country,
    NinthDigit,
    AreaCode,
    /// The name is all in capital letters, or all in small ones.
    Letters,
    Spaces,
    /// The name has a company in it.
    Company,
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
    /// The company that leaves the name. `after` has what is left there, which may be nothing.
    pub company: Option<NewCompany>,
    #[serde(skip)]
    pub(crate) fix: Fix,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "NewCompany"))]
pub struct NewCompany {
    pub name: String,
    pub clue: Clue,
}

impl fmt::Debug for NewCompany {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NewCompany(…)")
    }
}

/// What accepting a suggestion does.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Fix {
    /// Writes some lines again, and no other.
    Lines(Vec<Edit>),
    /// Fills in the names of the contact, if they still are what they were.
    Names { from: Box<Names>, to: Box<Names> },
}

/// The part of the [`Fields`] that tells who it is.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Names([String; 6], bool);

impl Names {
    fn of(fields: &Fields) -> Self {
        let names = [
            &fields.prefix,
            &fields.first,
            &fields.middle,
            &fields.last,
            &fields.suffix,
            &fields.company,
        ];
        Self(names.map(String::clone), fields.is_company)
    }

    fn put_in(&self, fields: &mut Fields) {
        let [prefix, first, middle, last, suffix, company] = self.0.clone();
        fields.prefix = prefix;
        fields.first = first;
        fields.middle = middle;
        fields.last = last;
        fields.suffix = suffix;
        fields.company = company;
        fields.is_company = self.1;
    }
}

/// It has the data of a person.
impl fmt::Debug for Suggestion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Suggestion({:?}, …)", self.reason)
    }
}

/// Looks at one card. A list of contacts has nothing to tidy. `others` are the companies that are
/// already in the account.
pub fn suggestions(card: &Card, rules: &PhoneRules, others: &Companies) -> Vec<Suggestion> {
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
            company: None,
            fix: Fix::Lines(vec![Edit {
                line,
                from,
                to: vec![fix.number],
            }]),
        })
    });
    // Both would change the same name. The company goes at the end, because it moves the lines.
    let fields = Fields::of(card);
    let company = find(&fields, others).map(|found| company(&fields, found));
    let name = if company.is_none() { name(card) } else { None };
    name.into_iter().chain(phones).chain(company).collect()
}

/// What an AI says that is the company in the name of a contact, for the person to decide. `None`
/// when it is not there.
pub fn company_from_ai(card: &Card, name: &str) -> Option<Suggestion> {
    let fields = Fields::of(card);
    let found = (!card.is_list()).then(|| take_out(&fields, name, Clue::Ai))??;
    Some(company(&fields, found))
}

fn company(fields: &Fields, found: Found) -> Suggestion {
    Suggestion {
        reason: Reason::Company,
        before: fields.person(),
        after: found.fields.person(),
        is_guess: found.is_guess,
        fix: Fix::Names {
            from: Box::new(Names::of(fields)),
            to: Box::new(Names::of(&found.fields)),
        },
        company: Some(NewCompany {
            name: found.fields.company,
            clue: found.clue,
        }),
    }
}

impl Suggestion {
    /// Says which suggestion this is, and stays the same while the card does.
    pub fn key(&self) -> String {
        let line = match &self.fix {
            Fix::Lines(edits) => edits.first().map(|edit| edit.line),
            Fix::Names { .. } => None,
        };
        let company = self.company.as_ref().map(|company| company.name.as_str());
        let company = company.unwrap_or_default();
        let what = format!("{:?}|{line:?}|{}|{company}", self.reason, self.before);
        sha256(what.as_bytes())[..16].to_owned()
    }
}

impl Card {
    /// Does what the person accepted. If the card changed since then, nothing is done.
    pub fn accept(&mut self, suggestion: &Suggestion) -> Result<(), CardError> {
        match &suggestion.fix {
            Fix::Lines(edits) => self.rewrite(edits),
            Fix::Names { from, to } => {
                let mut fields = Fields::of(self);
                if Names::of(&fields) != **from {
                    return Err(CardError::Changed);
                }
                to.put_in(&mut fields);
                // No address changes here, so nobody asks where it is.
                *self = self.with_fields(&fields, "")?;
                Ok(())
            }
        }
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
        company: None,
        fix: Fix::Lines(edits),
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

//! What two cards say differently, whatever the way each one is written.
//!
//! An account may write a card again in its own way: other folds, another order, other letters in
//! the types. None of that is a difference for a person.

use serde::Serialize;

use crate::card::{Card, Property};

/// Lines that say which program wrote the card and when.
const ABOUT_THE_FILE: [&str; 5] = ["BEGIN", "END", "VERSION", "PRODID", "REV"];

/// The name that the person gave to a phone or an address, in a line of its own.
pub(crate) const LABEL: &str = "X-ABLABEL";

/// Something that is not the same in two cards.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Difference {
    /// Name of the property, such as `TEL`.
    pub property: String,
    /// What only the first card says. A photo says nothing that can be read.
    pub before: Vec<String>,
    /// What only the second card says.
    pub after: Vec<String>,
}

/// It has the data of a person.
impl std::fmt::Debug for Difference {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Difference({}, …)", self.property)
    }
}

/// A property without what is only a way of writing.
#[derive(PartialEq, Eq)]
struct Said {
    name: String,
    params: Vec<(String, String)>,
    parts: Vec<String>,
    label: Option<String>,
    shown: String,
}

/// Lists what is not the same, in the order of the first card. Empty when the two say the same.
pub fn differences(before: &Card, after: &Card) -> Vec<Difference> {
    let mut only_after = said(after);
    let mut only_before = said(before);
    only_before.retain(|one| {
        let same = only_after.iter().position(|other| other == one);
        same.map(|place| only_after.remove(place)).is_none()
    });
    let mut found: Vec<Difference> = Vec::new();
    let mut of = |name: String| {
        let place = found.iter().position(|item| item.property == name);
        place.unwrap_or_else(|| {
            found.push(Difference {
                property: name,
                before: Vec::new(),
                after: Vec::new(),
            });
            found.len() - 1
        })
    };
    let before: Vec<(usize, String)> = only_before
        .into_iter()
        .map(|one| (of(one.name), one.shown))
        .collect();
    let after: Vec<(usize, String)> = only_after
        .into_iter()
        .map(|one| (of(one.name), one.shown))
        .collect();
    for (place, shown) in before {
        found[place].before.push(shown);
    }
    for (place, shown) in after {
        found[place].after.push(shown);
    }
    found
}

/// The line with the name that the person gave to a property.
pub(crate) fn label_of<'a>(card: &'a Card, property: &Property) -> Option<(usize, &'a Property)> {
    let group = property.group.as_deref()?;
    let mut labels = card.all(LABEL);
    labels.find(|(_, label)| {
        let other = label.group.as_deref();
        other.is_some_and(|other| other.eq_ignore_ascii_case(group))
    })
}

fn said(card: &Card) -> Vec<Said> {
    let properties = card.properties().map(|(_, property)| property);
    properties
        .filter(|property| !ABOUT_THE_FILE.contains(&property.name.as_str()))
        // It comes along with what it is the label of.
        .filter(|property| property.name != LABEL || property.group.is_none())
        .map(|property| Said {
            name: property.name.clone(),
            params: params(property),
            parts: property.parts(),
            label: label_of(card, property).map(|(_, label)| label.text()),
            shown: shown(property),
        })
        .collect()
}

/// `type=CELL;type=VOICE` and `TYPE=voice,cell` are the same.
fn params(property: &Property) -> Vec<(String, String)> {
    let is_kept = |name: &str| name != "ENCODING" && name != "CHARSET";
    let params = property.params.iter().filter(|(name, _)| is_kept(name));
    let mut params: Vec<(String, String)> = params
        .flat_map(|(name, value)| {
            let values = value.trim_matches('"').split(',');
            values.map(|value| (name.clone(), value.to_ascii_uppercase()))
        })
        .collect();
    params.sort();
    params.dedup();
    params
}

fn shown(property: &Property) -> String {
    let is_binary = |encoding: &str| ["B", "BASE64"].contains(&&*encoding.to_ascii_uppercase());
    if property.param("ENCODING").any(is_binary) {
        return String::new();
    }
    let parts = property.parts().into_iter();
    let parts: Vec<String> = parts.filter(|part| !part.trim().is_empty()).collect();
    parts.join(", ")
}

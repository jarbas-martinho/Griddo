//! Contacts that may be the same person. Nothing is joined here: the person has to say so.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::{
    card::Card,
    phone::{PhoneRules, key},
};

/// What some contacts have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Common {
    Phone,
    Email,
    Name,
}

/// Contacts that may be one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repeated {
    /// Places in the list that was looked at, in order.
    pub cards: BTreeSet<usize>,
    pub common: BTreeSet<Common>,
}

/// Finds who has the same phone, the same e-mail or the same name, whatever the accents.
///
/// A company number ties many people together, so each thing in common is a case of its own, and
/// never a chain in which the first one has nothing to do with the last.
pub fn repeated(cards: &[Card], rules: &PhoneRules) -> Vec<Repeated> {
    let mut owners: BTreeMap<(Common, String), BTreeSet<usize>> = BTreeMap::new();
    for (place, card) in cards.iter().enumerate() {
        if card.is_list() {
            continue;
        }
        let phones = card.phones().filter_map(|(_, text)| key(&text, rules));
        let emails = card.emails().map(|(_, text)| text.to_lowercase());
        let name = Some(plain(&card.full_name())).filter(|name| !name.is_empty());
        let keys = (phones.map(|key| (Common::Phone, key)))
            .chain(emails.map(|key| (Common::Email, key)))
            .chain(name.map(|key| (Common::Name, key)));
        for key in keys {
            owners.entry(key).or_default().insert(place);
        }
    }
    let mut cases: BTreeMap<BTreeSet<usize>, BTreeSet<Common>> = BTreeMap::new();
    for ((common, _), cards) in owners {
        if cards.len() > 1 {
            cases.entry(cards).or_default().insert(common);
        }
    }
    let cases = cases.into_iter();
    cases
        .map(|(cards, common)| Repeated { cards, common })
        .collect()
}

fn plain(name: &str) -> String {
    let letters = name.nfd().filter(|letter| !is_combining_mark(*letter));
    letters.collect::<String>().to_lowercase()
}

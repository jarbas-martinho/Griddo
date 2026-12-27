//! What a phone, an address or a date of a contact is called.
//!
//! Apple keeps some names in the types of the line, some in a line beside it, and the ones that
//! the person makes up always in a line beside it.

use std::{collections::BTreeMap, fmt, sync::LazyLock};

use serde::{Deserialize, Serialize};

use crate::{
    card::{Card, Property},
    compare::label_of,
};

/// The things that a contact may have many of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "ContactKind"))]
pub enum Kind {
    Phones,
    Emails,
    Addresses,
    Urls,
    Dates,
    Related,
    Social,
    Messages,
}

impl Kind {
    /// Name of the property, as Apple writes it.
    pub(crate) fn property(self) -> &'static str {
        match self {
            Self::Phones => "TEL",
            Self::Emails => "EMAIL",
            Self::Addresses => "ADR",
            Self::Urls => "URL",
            Self::Dates => "X-ABDATE",
            Self::Related => "X-ABRELATEDNAMES",
            Self::Social => "X-SOCIALPROFILE",
            Self::Messages => "IMPP",
        }
    }

    /// The names that every program knows, in the order to offer them.
    pub(crate) fn known(self) -> &'static [Known] {
        LABELS.get(&self).map_or(&[], Vec::as_slice)
    }

    fn find(self, id: &str) -> Option<&'static Known> {
        let mut known = self.known().iter();
        known.find(|known| known.id.eq_ignore_ascii_case(id))
    }
}

/// A name that Griddo knows how to write.
#[derive(Debug, Deserialize)]
pub(crate) struct Known {
    pub id: String,
    /// The types of the line that say it. Without them, it goes in a line beside.
    #[serde(default)]
    pub types: Vec<String>,
    /// Where the profile of a person is, with `{}` in the place of their name there.
    pub address: Option<String>,
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static LABELS: LazyLock<BTreeMap<Kind, Vec<Known>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/labels.json")).expect("valid names of things")
});

/// The names to offer for each kind of thing, which the interface translates.
pub fn known_labels() -> BTreeMap<Kind, Vec<String>> {
    let ids = |known: &Vec<Known>| known.iter().map(|known| known.id.clone()).collect();
    let labels = LABELS.iter();
    labels.map(|(kind, known)| (*kind, ids(known))).collect()
}

/// What something is called. Empty when nobody said.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "ContactLabel"))]
pub struct Label {
    /// One of the names of Apple, such as `Mobile`, or what the person wrote.
    pub text: String,
    /// Whether it is one of the names of Apple, which show up in the language of each person.
    pub is_known: bool,
}

/// The person may have written it.
impl fmt::Debug for Label {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Label({})",
            if self.is_known { "known" } else { "own" }
        )
    }
}

/// How Apple writes one of its own names.
const KNOWN: (&str, &str) = ("_$!<", ">!$_");

impl Label {
    pub fn known(id: &str) -> Self {
        Self {
            text: id.to_owned(),
            is_known: true,
        }
    }

    pub fn own(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            is_known: false,
        }
    }

    /// What the card calls the property.
    pub(crate) fn of(card: &Card, kind: Kind, property: &Property) -> Self {
        let service = match kind {
            Kind::Social => property.param("TYPE").find(|kind| !is_preferred(kind)),
            Kind::Messages => property.param("X-SERVICE-TYPE").next(),
            _ => return Self::of_plain(card, kind, property),
        };
        let service = service.unwrap_or_default();
        match kind.find(service) {
            Some(known) => Self::known(&known.id),
            None => Self::own(service),
        }
    }

    fn of_plain(card: &Card, kind: Kind, property: &Property) -> Self {
        let beside = label_of(card, property).map(|(_, label)| label.text());
        if let Some(text) = beside
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
        {
            let id = text.strip_prefix(KNOWN.0);
            return match id.and_then(|text| text.strip_suffix(KNOWN.1)) {
                Some(id) => Self::known(kind.find(id).map_or(id, |known| &known.id)),
                None => Self::own(text),
            };
        }
        let has = |wanted: &String| {
            let mut types = property.param("TYPE");
            // Every phone takes voice, and not every program says so.
            wanted == "VOICE" || types.any(|own| own.eq_ignore_ascii_case(wanted))
        };
        // The one that says the most: a fax at home is not only a phone at home.
        let known = kind.known().iter().filter(|known| !known.types.is_empty());
        let known = known.filter(|known| known.types.iter().all(has));
        known
            .max_by_key(|known| known.types.iter().filter(|name| *name != "VOICE").count())
            .map_or_else(Self::default, |known| Self::known(&known.id))
    }

    /// The types that say it, or the text of the line that goes beside.
    pub(crate) fn way(&self, kind: Kind) -> Way {
        if self.text.is_empty() {
            return Way::Types(&[]);
        }
        if !self.is_known {
            return Way::Beside(self.text.clone());
        }
        match kind.find(&self.text) {
            Some(known) if !known.types.is_empty() => Way::Types(&known.types),
            _ => Way::Beside(format!("{}{}{}", KNOWN.0, self.text, KNOWN.1)),
        }
    }

    /// The address of somebody in this service.
    pub(crate) fn address_of(&self, kind: Kind, name: &str) -> String {
        let known = kind.find(&self.text);
        let address = known.and_then(|known| known.address.as_deref());
        address.unwrap_or("x-apple:{}").replacen("{}", name, 1)
    }
}

pub(crate) enum Way {
    Types(&'static [String]),
    Beside(String),
}

/// Whether some name of this kind is said by this type.
pub(crate) fn is_type_of(kind: Kind, own: &str) -> bool {
    let mut types = kind.known().iter().flat_map(|known| &known.types);
    types.any(|name| name.eq_ignore_ascii_case(own))
}

/// Whether the type only says that this is the first one to try.
pub(crate) fn is_preferred(own: &str) -> bool {
    own.eq_ignore_ascii_case("PREF")
}

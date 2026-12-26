//! What a card says about a person.

use crate::card::{Card, Property};

impl Card {
    /// Whether it is a list of contacts, and not a contact. Apple keeps both as cards.
    pub fn is_list(&self) -> bool {
        ["KIND", "X-ADDRESSBOOKSERVER-KIND"].iter().any(|name| {
            let kind = self.first(name);
            kind.is_some_and(|kind| kind.text().trim().eq_ignore_ascii_case("group"))
        })
    }

    /// Whether the person asked to see it by the company, such as a shop.
    pub fn is_company(&self) -> bool {
        let shown = self.first("X-ABSHOWAS");
        shown.is_some_and(|shown| shown.text().trim().eq_ignore_ascii_case("COMPANY"))
    }

    /// The name that shows up in the list of contacts, or nothing.
    pub fn full_name(&self) -> String {
        let written = self.first("FN").map(Property::text).unwrap_or_default();
        let written = joined(written.split_whitespace());
        if !written.is_empty() {
            return written;
        }
        let parts = self.first("N").map(Property::parts).unwrap_or_default();
        let part = |place: usize| parts.get(place).map_or("", |part| part.trim());
        // Prefix, given, middle, family and suffix, which is the order of speaking.
        let name = joined([3, 1, 2, 0, 4].map(part));
        if name.is_empty() {
            self.company()
        } else {
            name
        }
    }

    /// Which contacts are in a list, by their [`Card::identity`].
    pub fn members(&self) -> impl Iterator<Item = String> {
        let members = self.all("X-ADDRESSBOOKSERVER-MEMBER");
        members.map(|(_, member)| {
            let text = member.text();
            text.trim().trim_start_matches("urn:uuid:").to_owned()
        })
    }

    pub fn has_photo(&self) -> bool {
        self.first("PHOTO").is_some()
    }

    pub fn company(&self) -> String {
        let parts = self.first("ORG").map(Property::parts).unwrap_or_default();
        parts.first().map_or("", |name| name.trim()).to_owned()
    }

    /// The phones that have something written, with their lines.
    pub fn phones(&self) -> impl Iterator<Item = (usize, String)> {
        self.written("TEL")
    }

    pub fn emails(&self) -> impl Iterator<Item = (usize, String)> {
        self.written("EMAIL")
    }

    fn written<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (usize, String)> + 'a {
        self.all(name).filter_map(|(line, property)| {
            let text = property.text().trim().to_owned();
            (!text.is_empty()).then_some((line, text))
        })
    }
}

fn joined<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    let words = words.into_iter().filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

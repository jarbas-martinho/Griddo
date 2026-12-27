//! A contact as a person fills it in, and how to take that back to its card.
//!
//! Only the lines of what changed are written. Everything that is not here, such as the photo, is
//! in the card all the same and stays as it was, to the last byte.

use std::{collections::BTreeSet, fmt};

use serde::{Deserialize, Serialize};
use time::{Date, macros::format_description};

use crate::{
    card::{Card, CardError, Property, joined_parts, outside_quotes, split, written},
    compare::{LABEL, label_of},
    label::{Kind, Label, Way, is_preferred, is_type_of},
    name::without_extra_spaces,
};

/// The part of the city, which Apple keeps beside the address.
const NEIGHBORHOOD: &str = "X-APPLE-SUBLOCALITY";

/// Lines that only exist because of another one in the same group.
const COMPANIONS: [&str; 4] = [
    LABEL,
    "X-ABADR",
    NEIGHBORHOOD,
    "X-APPLE-SUBADMINISTRATIVEAREA",
];

/// Every property that a person can change here.
const OURS: [&str; 22] = [
    "N",
    "FN",
    "ORG",
    "TITLE",
    "NICKNAME",
    "X-PHONETIC-FIRST-NAME",
    "X-PHONETIC-LAST-NAME",
    "X-ABSHOWAS",
    "NOTE",
    "BDAY",
    "TEL",
    "EMAIL",
    "ADR",
    "URL",
    "X-ABDATE",
    "X-ABRELATEDNAMES",
    "X-SOCIALPROFILE",
    "IMPP",
    COMPANIONS[0],
    COMPANIONS[1],
    COMPANIONS[2],
    COMPANIONS[3],
];

/// How Apple marks a date without the year, and the year that it writes in it.
const NO_YEAR: (&str, &str) = ("X-APPLE-OMIT-YEAR", "1604");

/// A whole contact, to be filled in.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, rename = "ContactFields")
)]
pub struct Fields {
    pub prefix: String,
    pub first: String,
    pub middle: String,
    pub last: String,
    pub suffix: String,
    pub nickname: String,
    pub phonetic_first: String,
    pub phonetic_last: String,
    pub company: String,
    /// Whether the contact is the company itself, such as a shop.
    pub is_company: bool,
    pub department: String,
    pub job: String,
    pub phones: Vec<Entry>,
    pub emails: Vec<Entry>,
    pub addresses: Vec<Address>,
    pub urls: Vec<Entry>,
    /// Like `birthday`.
    pub dates: Vec<Entry>,
    pub related: Vec<Entry>,
    pub social: Vec<Entry>,
    pub messages: Vec<Entry>,
    /// `1990-05-12`, or `--05-12` without the year.
    pub birthday: String,
    pub note: String,
}

/// It has the data of a person.
impl fmt::Debug for Fields {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Fields(…)")
    }
}

/// One of the things that a contact may have many of.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "ContactEntry"))]
pub struct Entry {
    /// The line of the card where it came from. A new one has none.
    pub line: Option<usize>,
    pub label: Label,
    pub value: String,
}

impl fmt::Debug for Entry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Entry(…)")
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, rename = "ContactAddress")
)]
pub struct Address {
    /// Like the one of [`Entry`].
    pub line: Option<usize>,
    pub label: Label,
    pub street: String,
    pub neighborhood: String,
    pub city: String,
    pub state: String,
    pub postal_code: String,
    pub country: String,
}

impl fmt::Debug for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Address(…)")
    }
}

impl Address {
    fn is_empty(&self) -> bool {
        let parts = [
            &self.street,
            &self.neighborhood,
            &self.city,
            &self.state,
            &self.postal_code,
            &self.country,
        ];
        parts.iter().all(|part| part.is_empty())
    }
}

/// The kinds that are only a name and a value.
const PLAIN: [Kind; 7] = [
    Kind::Phones,
    Kind::Emails,
    Kind::Urls,
    Kind::Dates,
    Kind::Related,
    Kind::Social,
    Kind::Messages,
];

impl Fields {
    /// Whether both say the same, wherever in the card each thing is.
    pub fn is_same(&self, other: &Self) -> bool {
        let unbound = |fields: &Self| {
            let mut fields = fields.clone();
            for kind in PLAIN {
                for entry in fields.list_mut(kind).into_iter().flatten() {
                    entry.line = None;
                }
            }
            for address in &mut fields.addresses {
                address.line = None;
            }
            fields
        };
        unbound(self) == unbound(other)
    }

    /// What the card says.
    pub fn of(card: &Card) -> Self {
        let text = |name| card.first(name).map(Property::text).unwrap_or_default();
        let parts = |name| card.first(name).map(Property::parts).unwrap_or_default();
        let (name, company) = (parts("N"), parts("ORG"));
        let part = |parts: &[String], place: usize| parts.get(place).cloned().unwrap_or_default();
        let list = |kind| entries(card, kind);
        let mut fields = Self {
            prefix: part(&name, 3),
            first: part(&name, 1),
            middle: part(&name, 2),
            last: part(&name, 0),
            suffix: part(&name, 4),
            nickname: text("NICKNAME"),
            phonetic_first: text("X-PHONETIC-FIRST-NAME"),
            phonetic_last: text("X-PHONETIC-LAST-NAME"),
            company: part(&company, 0),
            is_company: card.is_company(),
            department: part(&company, 1),
            job: text("TITLE"),
            phones: list(Kind::Phones),
            emails: list(Kind::Emails),
            addresses: addresses(card),
            urls: list(Kind::Urls),
            dates: list(Kind::Dates),
            related: list(Kind::Related),
            social: list(Kind::Social),
            messages: list(Kind::Messages),
            birthday: card.first("BDAY").and_then(day_of).unwrap_or_default(),
            note: text("NOTE"),
        }
        .tidy();
        // Some programs only write the name as it shows up.
        let shown = without_extra_spaces(&text("FN"));
        if fields.person().is_empty() && shown != fields.company {
            fields.first = shown;
        }
        fields
    }

    pub fn list(&self, kind: Kind) -> &[Entry] {
        match kind {
            Kind::Phones => &self.phones,
            Kind::Emails => &self.emails,
            Kind::Urls => &self.urls,
            Kind::Dates => &self.dates,
            Kind::Related => &self.related,
            Kind::Social => &self.social,
            Kind::Messages => &self.messages,
            Kind::Addresses => &[],
        }
    }

    fn list_mut(&mut self, kind: Kind) -> Option<&mut Vec<Entry>> {
        Some(match kind {
            Kind::Phones => &mut self.phones,
            Kind::Emails => &mut self.emails,
            Kind::Urls => &mut self.urls,
            Kind::Dates => &mut self.dates,
            Kind::Related => &mut self.related,
            Kind::Social => &mut self.social,
            Kind::Messages => &mut self.messages,
            Kind::Addresses => return None,
        })
    }

    /// The name of the person, without the company.
    pub fn person(&self) -> String {
        let parts = [
            &self.prefix,
            &self.first,
            &self.middle,
            &self.last,
            &self.suffix,
        ];
        let parts: Vec<&str> = parts.iter().map(|part| part.as_str()).collect();
        without_extra_spaces(&parts.join(" "))
    }

    /// The name that shows up in the list of contacts.
    pub fn shown_name(&self) -> String {
        let person = self.person();
        if person.is_empty() || (self.is_company && !self.company.is_empty()) {
            self.company.clone()
        } else {
            person
        }
    }

    /// Without spaces to spare and without what was left empty.
    pub fn tidy(mut self) -> Self {
        let one_line = [
            &mut self.prefix,
            &mut self.first,
            &mut self.middle,
            &mut self.last,
            &mut self.suffix,
            &mut self.nickname,
            &mut self.phonetic_first,
            &mut self.phonetic_last,
            &mut self.company,
            &mut self.department,
            &mut self.job,
            &mut self.birthday,
        ];
        for text in one_line {
            *text = plain(text);
        }
        self.note = many_lines(&self.note);
        self.is_company &= !self.company.is_empty();
        for kind in PLAIN {
            let Some(list) = self.list_mut(kind) else {
                continue;
            };
            for entry in list.iter_mut() {
                entry.value = plain(&entry.value);
                tidy_label(&mut entry.label);
            }
            list.retain(|entry| !entry.value.is_empty());
        }
        for address in &mut self.addresses {
            address.street = many_lines(&address.street);
            tidy_label(&mut address.label);
            for text in [
                &mut address.neighborhood,
                &mut address.city,
                &mut address.state,
                &mut address.postal_code,
                &mut address.country,
            ] {
                *text = plain(text);
            }
        }
        self.addresses.retain(|address| !address.is_empty());
        self
    }

    /// Only what it says, wherever each thing is written.
    fn without_lines(mut self) -> Self {
        for kind in PLAIN {
            for entry in self.list_mut(kind).into_iter().flatten() {
                entry.line = None;
            }
        }
        for address in &mut self.addresses {
            address.line = None;
        }
        self
    }

    fn check_dates(&self) -> Result<(), CardError> {
        let dates = self.dates.iter().map(|entry| entry.value.as_str());
        let birthday = Some(self.birthday.as_str()).filter(|date| !date.is_empty());
        let is_right = |date: &str| written_day(date).is_some();
        if birthday.into_iter().chain(dates).all(is_right) {
            Ok(())
        } else {
            Err(CardError::BadDate)
        }
    }
}

fn plain(text: &str) -> String {
    let visible = text
        .chars()
        .map(|letter| if letter.is_control() { ' ' } else { letter });
    without_extra_spaces(&visible.collect::<String>())
}

fn many_lines(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let is_kept = |letter: &char| *letter == '\n' || !letter.is_control();
    text.chars()
        .filter(is_kept)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn tidy_label(label: &mut Label) {
    label.text = plain(&label.text);
    label.is_known &= !label.text.is_empty();
}

fn entries(card: &Card, kind: Kind) -> Vec<Entry> {
    let found = card.all(kind.property()).filter_map(|(line, property)| {
        let value = match kind {
            Kind::Dates => day_of(property)?,
            Kind::Social => profile_of(property),
            Kind::Messages => message_name(property),
            _ => property.text(),
        };
        Some(Entry {
            line: Some(line),
            label: Label::of(card, kind, property),
            value,
        })
    });
    found.collect()
}

fn addresses(card: &Card) -> Vec<Address> {
    let found = card.all(Kind::Addresses.property());
    let found = found.map(|(line, property)| {
        let mut parts = property.parts().into_iter().skip(2);
        let mut next = || parts.next().unwrap_or_default();
        Address {
            line: Some(line),
            label: Label::of(card, Kind::Addresses, property),
            street: next(),
            city: next(),
            state: next(),
            postal_code: next(),
            country: next(),
            neighborhood: beside(card, property, NEIGHBORHOOD)
                .map(|(_, own)| own.text())
                .unwrap_or_default(),
        }
    });
    found.collect()
}

/// Another line with this name in the group of a property.
fn beside<'a>(card: &'a Card, property: &Property, name: &'a str) -> Option<(usize, &'a Property)> {
    let group = property.group.as_deref()?;
    card.all(name).find(|(_, other)| {
        let other = other.group.as_deref();
        other.is_some_and(|other| other.eq_ignore_ascii_case(group))
    })
}

/// The name of the person in a service, or the whole address when there is no name.
fn profile_of(property: &Property) -> String {
    let name = property.params.iter().find(|(name, _)| name == "X-USER");
    let name = name.map(|(_, value)| value.trim_matches('"').trim());
    match name.filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned(),
        None => {
            let text = property.text();
            text.strip_prefix("x-apple:").unwrap_or(&text).to_owned()
        }
    }
}

/// `skype:lia%20lima` is `lia lima`.
fn message_name(property: &Property) -> String {
    let text = property.text();
    let name = text.split_once(':').map_or(text.as_str(), |(_, name)| name);
    name.replace("%20", " ").replace("%25", "%")
}

/// `1990-05-12`, or `--05-12` when the year is not said. `None` for what is not a day.
fn day_of(property: &Property) -> Option<String> {
    let text = property.text();
    let digits: String = text.chars().filter(char::is_ascii_digit).take(8).collect();
    let is_marked = property.params.iter().any(|(name, _)| name == NO_YEAR.0);
    let day = if text.trim_start().starts_with("--") {
        format!("--{}-{}", digits.get(..2)?, digits.get(2..4)?)
    } else {
        let (year, day) = (digits.get(..4)?, digits.get(4..8)?);
        let year = if is_marked { "-" } else { year };
        format!("{year}-{}-{}", &day[..2], &day[2..])
    };
    written_day(&day).map(|_| day)
}

/// The day as it goes in a card, and whether the year is said.
fn written_day(day: &str) -> Option<(String, bool)> {
    let has_year = !day.starts_with("--");
    let whole = match day.strip_prefix("--") {
        Some(rest) => format!("{}-{rest}", NO_YEAR.1),
        None => day.to_owned(),
    };
    Date::parse(&whole, format_description!("[year]-[month]-[day]")).ok()?;
    Some((whole, has_year))
}

impl Card {
    /// The card with what the person filled in, and nothing else different. `region` is where new
    /// addresses are, such as `BR`.
    ///
    /// The fields have to come from this same card, because they say in which line each thing is.
    pub fn with_fields(&self, fields: &Fields, region: &str) -> Result<Self, CardError> {
        let (now, wanted) = (Fields::of(self), fields.clone().tidy());
        wanted.check_dates()?;
        if wanted.shown_name().is_empty() && !now.shown_name().is_empty() {
            return Err(CardError::NoName);
        }
        let mut sheet = Sheet::new(self);
        sheet.names(&now, &wanted);
        for (name, now, wanted) in [
            ("NICKNAME", &now.nickname, &wanted.nickname),
            (
                "X-PHONETIC-FIRST-NAME",
                &now.phonetic_first,
                &wanted.phonetic_first,
            ),
            (
                "X-PHONETIC-LAST-NAME",
                &now.phonetic_last,
                &wanted.phonetic_last,
            ),
            ("TITLE", &now.job, &wanted.job),
            ("NOTE", &now.note, &wanted.note),
        ] {
            if now != wanted {
                sheet.set(name, std::slice::from_ref(wanted));
            }
        }
        if now.birthday != wanted.birthday {
            sheet.birthday(&wanted.birthday);
        }
        for kind in PLAIN {
            sheet.entries(kind, now.list(kind), wanted.list(kind))?;
        }
        sheet.addresses(&now.addresses, &wanted.addresses, region)?;
        let after = Self::read(&sheet.text())?;
        // It looks at the cards themselves, and does not trust who wrote the lines.
        let says_it = Fields::of(&after).without_lines() == wanted.without_lines();
        if says_it && others(self).eq(others(&after)) {
            Ok(after)
        } else {
            Err(CardError::DoesNotFit)
        }
    }
}

/// The lines that nobody can change here.
fn others(card: &Card) -> impl Iterator<Item = &str> {
    let is_ours = |property: Option<&Property>| {
        property.is_some_and(|property| OURS.contains(&property.name.as_str()))
    };
    let lines = card.raw_lines();
    lines.filter_map(move |(property, raw)| (!is_ours(property)).then_some(raw))
}

/// A card being written again.
struct Sheet<'a> {
    card: &'a Card,
    /// What takes the place of each line. `None` keeps it as it is.
    lines: Vec<Option<Vec<String>>>,
    added: Vec<String>,
    groups: BTreeSet<String>,
    end: &'static str,
}

impl<'a> Sheet<'a> {
    fn new(card: &'a Card) -> Self {
        let groups = card
            .properties()
            .filter_map(|(_, one)| one.group.as_deref());
        let first = card.raw_lines().next();
        let is_unix = first.is_some_and(|(_, raw)| !raw.ends_with("\r\n"));
        Self {
            card,
            lines: vec![None; card.raw_lines().count()],
            added: Vec::new(),
            groups: groups.map(str::to_ascii_lowercase).collect(),
            end: if is_unix { "\n" } else { "\r\n" },
        }
    }

    fn text(self) -> String {
        let mut text = String::new();
        let last = self.card.all("END").last().map(|(line, _)| line);
        for (number, ((_, raw), new)) in self.card.raw_lines().zip(self.lines).enumerate() {
            if Some(number) == last {
                text.extend(self.added.iter().map(String::as_str));
            }
            match new {
                None => text.push_str(raw),
                Some(lines) => text.extend(lines),
            }
        }
        text
    }

    fn new_group(&mut self) -> String {
        let mut number = 1;
        loop {
            let group = format!("item{number}");
            if self.groups.insert(group.clone()) {
                return group;
            }
            number += 1;
        }
    }

    /// Writes the first property with this name, takes it away when there is nothing to say, or
    /// adds it.
    fn set(&mut self, name: &str, parts: &[String]) {
        let upper = name.to_ascii_uppercase();
        let found = self.card.all(&upper).next();
        let is_empty = parts.iter().all(String::is_empty);
        match found {
            Some((line, _)) if is_empty => self.take_away(line),
            Some((line, own)) => {
                let new = written(own.head(), &joined_parts(parts), own.is_encoded(), self.end);
                self.lines[line] = Some(vec![new]);
            }
            None if is_empty => {}
            None => self.add(&format!("{name}:"), parts),
        }
    }

    fn add(&mut self, head: &str, parts: &[String]) {
        self.added
            .push(written(head, &joined_parts(parts), false, self.end));
    }

    /// Takes a line away, with the ones that were only about it.
    fn take_away(&mut self, line: usize) {
        self.lines[line] = Some(Vec::new());
        let mut own = self.card.properties().filter(|(number, _)| *number == line);
        let Some(group) = own.next().and_then(|(_, own)| own.group.as_deref()) else {
            return;
        };
        let is_in = |property: &Property| {
            let other = property.group.as_deref();
            other.is_some_and(|other| other.eq_ignore_ascii_case(group))
        };
        let is_companion = |property: &Property| COMPANIONS.contains(&property.name.as_str());
        let rest = self.card.properties();
        let rest: Vec<_> = rest
            .filter(|(number, own)| *number != line && is_in(own))
            .collect();
        if rest.iter().all(|(_, own)| is_companion(own)) {
            for (number, _) in rest {
                self.lines[number] = Some(Vec::new());
            }
        }
    }

    fn names(&mut self, now: &Fields, wanted: &Fields) {
        let person = |fields: &Fields| {
            [
                fields.last.clone(),
                fields.first.clone(),
                fields.middle.clone(),
                fields.prefix.clone(),
                fields.suffix.clone(),
            ]
        };
        if person(now) != person(wanted) {
            let line = self.card.all("N").next();
            let head = line.map_or("N:", |(_, own)| own.head()).to_owned();
            let is_encoded = line.is_some_and(|(_, own)| own.is_encoded());
            let text = written(&head, &joined_parts(&person(wanted)), is_encoded, self.end);
            // It is there even when it has nothing, because a card has to have one.
            match line {
                Some((line, _)) => self.lines[line] = Some(vec![text]),
                None => self.added.push(text),
            }
        }
        if (&now.company, &now.department) != (&wanted.company, &wanted.department) {
            let own = self.card.first("ORG").map(Property::parts);
            let rest = own.into_iter().flatten().skip(2);
            let parts = [wanted.company.clone(), wanted.department.clone()];
            self.set("ORG", &parts.into_iter().chain(rest).collect::<Vec<_>>());
        }
        if now.is_company != wanted.is_company {
            let kind = if wanted.is_company { "COMPANY" } else { "" };
            self.set("X-ABShowAs", &[kind.to_owned()]);
        }
        if now.shown_name() != wanted.shown_name() {
            self.set("FN", &[wanted.shown_name()]);
        }
    }

    fn birthday(&mut self, day: &str) {
        let line = self.card.all("BDAY").next();
        let Some((day, has_year)) = written_day(day) else {
            if let Some((line, _)) = line {
                self.take_away(line);
            }
            return;
        };
        let text = date_line(None, "BDAY", &day, has_year, self.end);
        match line {
            Some((line, _)) => self.lines[line] = Some(vec![text]),
            None => self.added.push(text),
        }
    }

    fn entries(&mut self, kind: Kind, now: &[Entry], wanted: &[Entry]) -> Result<(), CardError> {
        let lines = |list: &[Entry]| list.iter().filter_map(|entry| entry.line).collect();
        self.take_away_missing(lines(now), lines(wanted))?;
        for entry in wanted {
            let own = now
                .iter()
                .find(|own| entry.line.is_some() && own.line == entry.line);
            if own.is_some_and(|own| own.label == entry.label && own.value == entry.value) {
                continue;
            }
            let label = own.map(|own| &own.label);
            let mut head = self.head(kind, entry.line, label, &entry.label);
            let main = match kind {
                Kind::Dates => {
                    let (day, has_year) = written_day(&entry.value).ok_or(CardError::BadDate)?;
                    date_line(head.group.as_deref(), "X-ABDATE", &day, has_year, self.end)
                }
                Kind::Social | Kind::Messages => {
                    let name = &entry.value;
                    let value = head.service(kind, &entry.label, name);
                    written(&head.text(), &joined_parts(&[value]), false, self.end)
                }
                _ => {
                    let value = joined_parts(std::slice::from_ref(&entry.value));
                    written(&head.text(), &value, head.is_encoded, self.end)
                }
            };
            self.put(entry.line, main, head);
        }
        Ok(())
    }

    fn addresses(
        &mut self,
        now: &[Address],
        wanted: &[Address],
        region: &str,
    ) -> Result<(), CardError> {
        let lines = |list: &[Address]| list.iter().filter_map(|own| own.line).collect();
        self.take_away_missing(lines(now), lines(wanted))?;
        for address in wanted {
            let own = now
                .iter()
                .find(|own| address.line.is_some() && own.line == address.line);
            if own == Some(address) {
                continue;
            }
            let label = own.map(|own| &own.label);
            let mut head = self.head(Kind::Addresses, address.line, label, &address.label);
            let property = address.line.and_then(|line| self.property(line));
            let old = property.map(Property::parts).unwrap_or_default();
            let mut parts: Vec<String> = old.into_iter().take(2).collect();
            parts.resize(2, String::new());
            parts.extend([
                address.street.clone(),
                address.city.clone(),
                address.state.clone(),
                address.postal_code.clone(),
                address.country.clone(),
            ]);
            let part = property.and_then(|own| beside(self.card, own, NEIGHBORHOOD));
            let part_line = part.map(|(line, _)| line);
            if own.is_none_or(|own| own.neighborhood != address.neighborhood) {
                if let Some(line) = part_line {
                    self.lines[line] = Some(Vec::new());
                }
                if !address.neighborhood.is_empty() {
                    let part = [address.neighborhood.clone()];
                    head.beside.push((NEIGHBORHOOD, joined_parts(&part)));
                }
            }
            if address.line.is_none() && !region.is_empty() {
                // It tells the iPhone in which order to show the parts.
                head.beside.push(("X-ABADR", region.to_ascii_lowercase()));
            }
            let gets_group = head.group.is_none() && !head.beside.is_empty();
            if gets_group {
                head.group = Some(self.new_group());
            }
            let own_line = own.filter(|own| {
                let neighborhood = address.neighborhood.clone();
                let with_it = Address {
                    neighborhood,
                    ..(*own).clone()
                };
                !gets_group && with_it == *address
            });
            // The neighborhood is in another line, so this one may stay as it was.
            let raw = own_line.and_then(|own| self.card.raw_lines().nth(own.line?));
            let main = raw.map_or_else(
                || {
                    written(
                        &head.text(),
                        &joined_parts(&parts),
                        head.is_encoded,
                        self.end,
                    )
                },
                |(_, raw)| raw.to_owned(),
            );
            self.put(address.line, main, head);
        }
        Ok(())
    }

    fn property(&self, line: usize) -> Option<&'a Property> {
        let mut properties = self.card.properties();
        let found = properties.find(|(number, _)| *number == line);
        found.map(|(_, property)| property)
    }

    /// Takes away what is not wanted any more. What is wanted has to be there, and only once.
    fn take_away_missing(&mut self, now: Vec<usize>, wanted: Vec<usize>) -> Result<(), CardError> {
        let unique: BTreeSet<usize> = wanted.iter().copied().collect();
        if unique.len() != wanted.len() || !unique.iter().all(|line| now.contains(line)) {
            return Err(CardError::Changed);
        }
        for line in now {
            if !unique.contains(&line) {
                self.take_away(line);
            }
        }
        Ok(())
    }

    /// Writes the line and the ones that go beside it.
    fn put(&mut self, line: Option<usize>, main: String, head: Head) {
        let mut lines = vec![main];
        if let Some(group) = &head.group {
            let beside = head.beside.iter();
            lines.extend(
                beside.map(|(name, value)| {
                    written(&format!("{group}.{name}:"), value, false, self.end)
                }),
            );
        }
        match line {
            Some(line) => self.lines[line] = Some(lines),
            None => self.added.extend(lines),
        }
    }

    /// What comes before the value, with the name that the thing gets.
    fn head(
        &mut self,
        kind: Kind,
        line: Option<usize>,
        now: Option<&Label>,
        wanted: &Label,
    ) -> Head {
        let property = line.and_then(|line| self.property(line));
        let mut head = property.map_or_else(|| Head::new(kind), Head::of);
        if now == Some(wanted) || matches!(kind, Kind::Social | Kind::Messages) {
            return head;
        }
        if let Some((line, _)) = property.and_then(|own| label_of(self.card, own)) {
            self.lines[line] = Some(Vec::new());
        }
        head.types.retain(|own| !is_type_of(kind, own));
        match wanted.way(kind) {
            Way::Types(types) => head.types.extend(types.iter().cloned()),
            Way::Beside(text) => {
                if head.group.is_none() {
                    head.group = Some(self.new_group());
                }
                head.beside.push(("X-ABLabel", joined_parts(&[text])));
            }
        }
        head
    }
}

/// What comes before the value of a property, in parts.
struct Head {
    group: Option<String>,
    name: String,
    types: Vec<String>,
    /// Every other parameter, as it is written.
    params: Vec<String>,
    is_encoded: bool,
    /// Lines of the same group, with their values already escaped.
    beside: Vec<(&'static str, String)>,
}

impl Head {
    fn new(kind: Kind) -> Self {
        let types: &[&str] = match kind {
            Kind::Emails => &["INTERNET"],
            _ => &[],
        };
        Self {
            group: None,
            name: kind.property().to_owned(),
            types: types.iter().map(|&own| own.to_owned()).collect(),
            params: Vec::new(),
            is_encoded: false,
            beside: Vec::new(),
        }
    }

    fn of(property: &Property) -> Self {
        let head = property.head().trim_end_matches(':');
        let params = split(head, outside_quotes(head, ';')).skip(1);
        let is_type = |param: &&str| match param.split_once('=') {
            Some((name, _)) => name.trim().eq_ignore_ascii_case("TYPE"),
            // The oldest cards only write the type.
            None => property.param("TYPE").any(|own| own == param.trim()),
        };
        Self {
            group: property.group.clone(),
            name: property.name.clone(),
            types: property.param("TYPE").map(str::to_owned).collect(),
            params: params
                .filter(|param| !is_type(param))
                .map(str::to_owned)
                .collect(),
            is_encoded: property.is_encoded(),
            beside: Vec::new(),
        }
    }

    /// Makes it the head of a profile in a service, and gives the address of the profile.
    fn service(&mut self, kind: Kind, label: &Label, name: &str) -> String {
        self.is_encoded = false;
        if kind == Kind::Messages {
            let is_service = |param: &String| {
                let own = param.split_once('=').map_or("", |(own, _)| own);
                own.trim().eq_ignore_ascii_case("X-SERVICE-TYPE")
            };
            self.params.retain(|param| !is_service(param));
            if !label.text.is_empty() {
                self.params
                    .push(format!("X-SERVICE-TYPE={}", quoted(&label.text)));
            }
            let name = name.replace('%', "%25").replace(' ', "%20");
            return label.address_of(kind, &name);
        }
        // The others are numbers and marks of the old profile.
        self.params.clear();
        self.types.retain(|own| is_preferred(own));
        if !label.text.is_empty() {
            self.types.insert(0, quoted(&label.text));
        }
        if name.contains("://") {
            return name.to_owned();
        }
        self.params.push(format!("x-user={}", quoted(name)));
        label.address_of(kind, name)
    }

    fn text(&self) -> String {
        let group = self.group.iter().map(|group| format!("{group}."));
        let types = self.types.iter().map(|own| format!(";type={own}"));
        let params = self.params.iter().map(|param| format!(";{param}"));
        let name = [self.name.clone()];
        let parts = group.chain(name).chain(types).chain(params);
        parts.chain([":".to_owned()]).collect()
    }
}

/// The value of a parameter, which has no way to write a quote.
fn quoted(text: &str) -> String {
    let text = text.replace('"', "");
    if text.contains([';', ':', ',']) {
        format!("\"{text}\"")
    } else {
        text
    }
}

fn date_line(group: Option<&str>, name: &str, day: &str, has_year: bool, end: &str) -> String {
    let group = group.map_or_else(String::new, |group| format!("{group}."));
    let mark = if has_year {
        String::new()
    } else {
        format!(";{}={}", NO_YEAR.0, NO_YEAR.1)
    };
    written(&format!("{group}{name}{mark};value=date:"), day, false, end)
}

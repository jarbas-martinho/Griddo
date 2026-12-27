//! One vCard, line by line, with the text that it came with.

use std::fmt;

use thiserror::Error;

/// Longest line that a card should have, in bytes, before it goes on in the next one.
const FOLD: usize = 75;

/// Why a card cannot be read or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CardError {
    #[error("this is not one contact card")]
    NotACard,
    /// The card is not the one that the suggestion was made for.
    #[error("the card changed since the suggestion")]
    Changed,
    /// Nobody would find the contact again.
    #[error("the contact would have neither a name nor a company")]
    NoName,
    #[error("a date does not exist")]
    BadDate,
    /// The card would not say what was asked, or something else in it would change.
    #[error("the change does not fit in the card")]
    DoesNotFit,
}

/// The cards of a `.vcf` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardFile {
    pub cards: Vec<Card>,
    /// Cards that start and never end, or lines that are in no card.
    pub broken: usize,
}

impl CardFile {
    pub fn read(text: &str) -> Self {
        let mut file = Self::default();
        let mut open = String::new();
        let mut depth = 0_usize;
        for line in text.trim_start_matches('\u{feff}').split_inclusive('\n') {
            if is_edge(line, "BEGIN") {
                depth += 1;
            } else if depth == 0 {
                file.broken += usize::from(!line.trim().is_empty());
                continue;
            }
            open.push_str(line);
            if is_edge(line, "END") {
                depth -= 1;
                if depth == 0 {
                    match Card::read(&std::mem::take(&mut open)) {
                        Ok(card) => file.cards.push(card),
                        Err(_) => file.broken += 1,
                    }
                }
            }
        }
        file.broken += usize::from(!open.is_empty());
        file
    }
}

/// Whether the line is `BEGIN:VCARD` or `END:VCARD`. Old programs vary the letters and the spaces.
fn is_edge(line: &str, edge: &str) -> bool {
    let line = line.split_once(':');
    line.is_some_and(|(name, value)| {
        name.eq_ignore_ascii_case(edge) && value.trim().eq_ignore_ascii_case("VCARD")
    })
}

/// A contact, or a list of contacts, as the account keeps it.
#[derive(Clone, PartialEq, Eq)]
pub struct Card {
    lines: Vec<Line>,
}

/// It has the data of a person, who did not ask to be in a log.
impl fmt::Debug for Card {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Card({} lines)", self.lines.len())
    }
}

/// The text of the card. Without changes, it is the one that was read, to the last byte.
impl fmt::Display for Card {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.lines
            .iter()
            .try_for_each(|line| formatter.write_str(&line.raw))
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Line {
    /// As it came, with its folds and its end.
    raw: String,
    /// `None` for a line that is not a property. It is kept all the same.
    property: Option<Property>,
}

/// What a line says, such as `item1.TEL;type=CELL:11 90000-1234`.
#[derive(Clone, PartialEq, Eq)]
pub struct Property {
    /// What ties lines together, such as a phone and the label that the person gave it.
    pub group: Option<String>,
    /// In capital letters.
    pub name: String,
    /// The names are in capital letters.
    pub params: Vec<(String, String)>,
    /// As it is written, with the escapes.
    value: String,
    /// All that comes before the value, with the colon.
    head: String,
}

impl fmt::Debug for Property {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Property({}, …)", self.name)
    }
}

impl Property {
    /// `text` is the line without folds.
    fn read(text: &str) -> Option<Self> {
        let colon = outside_quotes(text, ':').next()?;
        let (before, value) = (text.get(..colon)?, text.get(colon + 1..)?);
        let mut parts = split(before, outside_quotes(before, ';'));
        let label = parts.next()?;
        let (group, name) = match label.rsplit_once('.') {
            Some((group, name)) => (Some(group.to_owned()), name),
            None => (None, label),
        };
        let is_name = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        if name.is_empty() || !name.chars().all(is_name) {
            return None;
        }
        Some(Self {
            group,
            name: name.to_ascii_uppercase(),
            params: parts.map(param).collect(),
            value: value.to_owned(),
            head: format!("{before}:"),
        })
    }

    /// The values of a parameter, such as the types of a phone.
    pub fn param<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        let params = self.params.iter().filter(move |(own, _)| own == name);
        params.flat_map(|(_, value)| value.trim_matches('"').split(','))
    }

    /// All that comes before the value, with the colon.
    pub(crate) fn head(&self) -> &str {
        &self.head
    }

    pub(crate) fn is_encoded(&self) -> bool {
        self.param("ENCODING")
            .any(|encoding| encoding.eq_ignore_ascii_case("QUOTED-PRINTABLE"))
    }

    /// What it says, for someone to read.
    pub fn text(&self) -> String {
        unescape(&self.decoded())
    }

    /// The parts of a value that has many, such as the family name and the given name.
    pub fn parts(&self) -> Vec<String> {
        let value = self.decoded();
        let semicolons = unescaped(&value, ';').collect::<Vec<_>>();
        split(&value, semicolons.into_iter())
            .map(unescape)
            .collect()
    }

    fn decoded(&self) -> String {
        if self.is_encoded() {
            decode(&self.value)
        } else {
            self.value.clone()
        }
    }
}

/// `TYPE=CELL`, or only `CELL` in the oldest cards.
fn param(text: &str) -> (String, String) {
    if let Some((name, value)) = text.split_once('=') {
        return (name.trim().to_ascii_uppercase(), value.trim().to_owned());
    }
    let is_encoding = ["QUOTED-PRINTABLE", "BASE64", "8BIT", "7BIT"]
        .iter()
        .any(|encoding| encoding.eq_ignore_ascii_case(text.trim()));
    let name = if is_encoding { "ENCODING" } else { "TYPE" };
    (name.to_owned(), text.trim().to_owned())
}

impl Card {
    /// Reads one card, with nothing before or after it.
    pub fn read(text: &str) -> Result<Self, CardError> {
        let is_oldest = text.lines().any(|line| {
            line.split_once(':').is_some_and(|(name, value)| {
                name.eq_ignore_ascii_case("VERSION") && value.trim() == "2.1"
            })
        });
        let mut lines: Vec<(String, String)> = Vec::new();
        for raw in text.split_inclusive('\n') {
            let content = raw.trim_end_matches(['\r', '\n']);
            if let Some((whole, joined)) = lines.last_mut() {
                // The oldest cards break a line where there is a space, which stays.
                let next = match content.strip_prefix([' ', '\t']) {
                    Some(_) if is_oldest => Some(content),
                    next => next,
                };
                if let Some(next) = next {
                    whole.push_str(raw);
                    joined.push_str(next);
                    continue;
                }
                if joined.ends_with('=')
                    && Property::read(joined).is_some_and(|line| line.is_encoded())
                {
                    joined.pop();
                    whole.push_str(raw);
                    joined.push_str(content);
                    continue;
                }
            }
            lines.push((raw.to_owned(), content.to_owned()));
        }
        let (Some(first), Some(last)) = (
            lines.first(),
            lines.iter().rfind(|(raw, _)| !raw.trim().is_empty()),
        ) else {
            return Err(CardError::NotACard);
        };
        let edges = |edge| lines.iter().filter(|(raw, _)| is_edge(raw, edge)).count();
        let is_whole = is_edge(&first.0, "BEGIN") && is_edge(&last.0, "END");
        // A card inside another only existed in the oldest ones, to say who the secretary is.
        if !is_whole || edges("BEGIN") != 1 || edges("END") != 1 {
            return Err(CardError::NotACard);
        }
        let lines = lines.into_iter().map(|(raw, joined)| Line {
            property: Property::read(&joined),
            raw,
        });
        Ok(Self {
            lines: lines.collect(),
        })
    }

    /// The text to send to an account or to keep in a file, where every line ends in the same way.
    /// An account may give a card with other ends, which the web takes away.
    pub fn file_text(&self) -> String {
        let text = self.to_string();
        let lines = text.strip_suffix('\n').unwrap_or(&text).split('\n');
        lines
            .flat_map(|line| [line.strip_suffix('\r').unwrap_or(line), "\r\n"])
            .collect()
    }

    /// What tells this card from every other, even in a copy.
    pub fn identity(&self) -> Option<String> {
        let identity = self.first("UID")?.text().trim().to_owned();
        (!identity.is_empty()).then_some(identity)
    }

    /// Whether the other card is this one with only the lines of these edits written again. It
    /// looks at the lines themselves, and does not trust who rewrote them.
    pub(crate) fn is_the_same_but_for(&self, other: &Self, edits: &[Edit]) -> bool {
        let is_edited = |number| edits.iter().any(|edit| edit.line == number);
        let pairs = self.lines.iter().zip(&other.lines).enumerate();
        let head = |line: &Line| Some(line.property.as_ref()?.head.clone());
        self.lines.len() == other.lines.len()
            && pairs.into_iter().all(|(number, (own, new))| {
                own.raw == new.raw || is_edited(number) && head(own) == head(new)
            })
    }

    /// Every line as it is written, with the name of its property if it has one.
    pub(crate) fn raw_lines(&self) -> impl Iterator<Item = (Option<&Property>, &str)> {
        let lines = self.lines.iter();
        lines.map(|line| (line.property.as_ref(), line.raw.as_str()))
    }

    /// Every property, with the number of its line.
    pub fn properties(&self) -> impl Iterator<Item = (usize, &Property)> {
        let lines = self.lines.iter().enumerate();
        lines.filter_map(|(number, line)| Some((number, line.property.as_ref()?)))
    }

    /// The properties with this name.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (usize, &'a Property)> {
        self.properties()
            .filter(move |(_, property)| property.name == name)
    }

    /// The first property with this name.
    pub fn first(&self, name: &str) -> Option<&Property> {
        self.properties()
            .map(|(_, property)| property)
            .find(|property| property.name == name)
    }

    /// Changes what some lines say, all of them or none. Every other line stays as it was.
    pub(crate) fn rewrite(&mut self, edits: &[Edit]) -> Result<(), CardError> {
        let is_same = |edit: &Edit| {
            let line = self.lines.get(edit.line);
            let property = line.and_then(|line| line.property.as_ref());
            property.is_some_and(|property| property.parts() == edit.from)
        };
        if !edits.iter().all(is_same) {
            return Err(CardError::Changed);
        }
        for edit in edits {
            let Some(line) = self.lines.get_mut(edit.line) else {
                continue;
            };
            let Some(property) = &mut line.property else {
                continue;
            };
            let end = match line.raw.strip_suffix('\n') {
                Some(raw) if raw.ends_with('\r') => "\r\n",
                Some(_) => "\n",
                None => "",
            };
            let value = joined_parts(&edit.to);
            line.raw = written(&property.head, &value, property.is_encoded(), end);
            property.value = if property.is_encoded() {
                encode(&value)
            } else {
                value
            };
        }
        Ok(())
    }
}

/// A new value for a line, with the one that it takes the place of.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Edit {
    pub line: usize,
    pub from: Vec<String>,
    pub to: Vec<String>,
}

/// The value of a property with these parts, with the escapes.
pub(crate) fn joined_parts(parts: &[String]) -> String {
    let parts: Vec<String> = parts.iter().map(|part| escape(part)).collect();
    parts.join(";")
}

/// A whole line, with its folds and its end. `head` goes until the colon.
pub(crate) fn written(head: &str, value: &str, is_encoded: bool, end: &str) -> String {
    if is_encoded {
        return format!("{head}{}{end}", encode(value));
    }
    let next = if end.is_empty() { "\r\n" } else { end };
    fold(&format!("{head}{value}"), next) + end
}

/// Where a letter is, except between quotes.
pub(crate) fn outside_quotes(text: &str, wanted: char) -> impl Iterator<Item = usize> {
    let mut quoted = false;
    text.char_indices().filter_map(move |(place, letter)| {
        quoted ^= letter == '"';
        (letter == wanted && !quoted).then_some(place)
    })
}

/// Where a letter is, except after a backslash.
fn unescaped(text: &str, wanted: char) -> impl Iterator<Item = usize> {
    let mut escaped = false;
    text.char_indices().filter_map(move |(place, letter)| {
        let is_plain = !escaped;
        escaped = is_plain && letter == '\\';
        (letter == wanted && is_plain).then_some(place)
    })
}

/// Cuts at the places, which are of letters with one byte.
pub(crate) fn split(text: &str, places: impl Iterator<Item = usize>) -> impl Iterator<Item = &str> {
    let mut start = 0;
    places
        .map(Some)
        .chain([None])
        .filter_map(move |place| match place {
            Some(place) => text.get(std::mem::replace(&mut start, place + 1)..place),
            None => text.get(start..),
        })
}

fn unescape(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            plain.push(letter);
            continue;
        }
        match letters.next() {
            Some('n' | 'N') => plain.push('\n'),
            Some(next @ (',' | ';' | ':' | '\\')) => plain.push(next),
            Some(next) => plain.extend(['\\', next]),
            None => plain.push('\\'),
        }
    }
    plain
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

/// Breaks a long line, never in the middle of a letter.
fn fold(line: &str, end: &str) -> String {
    let mut folded = String::with_capacity(line.len());
    let mut size = 0;
    for letter in line.chars() {
        if size + letter.len_utf8() > FOLD {
            folded.push_str(end);
            folded.push(' ');
            size = 1;
        }
        folded.push(letter);
        size += letter.len_utf8();
    }
    folded
}

/// Reads quoted-printable, which the oldest cards use for accents.
fn decode(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let code = after.get(..2).filter(|_| *first == b'=');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        match code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            Some(byte) => {
                bytes.push(byte);
                rest = &after[2..];
            }
            None => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn encode(text: &str) -> String {
    let encoded = text.bytes().map(|byte| match byte {
        b' '..=b'~' if byte != b'=' => char::from(byte).to_string(),
        byte => format!("={byte:02X}"),
    });
    encoded.collect()
}

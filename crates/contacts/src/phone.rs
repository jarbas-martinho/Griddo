//! Phone numbers: which ones work from anywhere, and what the others miss.

use std::sync::LazyLock;

use rlibphonenumber::{PHONE_NUMBER_UTIL, PhoneNumberFormat, enums::Region};
use serde::{Deserialize, Serialize};

/// Fewer digits than this are a service, such as the police.
const SHORT: usize = 6;

const BRAZIL: &str = "BR";

/// Where the person lives, which is what tells the numbers without a country apart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PhoneRules {
    /// Two letters, such as `BR`.
    pub region: String,
    /// The area code of the numbers that have none. Without it, they are only pointed out.
    pub area_code: Option<String>,
}

impl Default for PhoneRules {
    fn default() -> Self {
        Self {
            region: BRAZIL.to_owned(),
            area_code: None,
        }
    }
}

/// What a number needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhoneReading {
    /// It has the country and works from anywhere.
    Ready,
    Fix(PhoneFix),
    /// Only the person knows the area code.
    NoAreaCode,
    /// 0800, 4004, 190 and the like only work as they are.
    Service,
    /// An extension, a pause, two numbers in one or a wrong number. It is left alone.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneFix {
    pub number: String,
    pub adds: Added,
    /// Whether it is better that somebody looks at it.
    pub is_guess: bool,
}

/// What was missing in a number. When it was more than one thing, the one that matters most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    Country,
    /// The one that Brazil put in front of the mobile numbers.
    NinthDigit,
    /// The one that the person gave for all of them.
    AreaCode,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Brazil {
    area_codes: Vec<String>,
    /// Services that start with zero.
    service_prefixes: Vec<String>,
    /// Services with one number for the whole country, in the shape of a local one.
    shared_prefixes: Vec<String>,
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static DATA: LazyLock<Brazil> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/brazil.json")).expect("valid numbers of Brazil")
});

/// Tells what a number needs, without changing it.
pub fn read(text: &str, rules: &PhoneRules) -> PhoneReading {
    let Some(dialed) = Dialed::read(text) else {
        return PhoneReading::Unknown;
    };
    if dialed.is_code || (!dialed.has_plus && dialed.digits.len() < SHORT) {
        return PhoneReading::Service;
    }
    if dialed.has_plus {
        // The library takes "+55 11 8000-1234" for a good number.
        return match dialed.digits.strip_prefix("55") {
            Some(national) => match brazilian(national, rules) {
                PhoneReading::Fix(fix) if only_digits(&fix.number) == dialed.digits => {
                    PhoneReading::Ready
                }
                // With the country in front, it is not how a service is dialed.
                PhoneReading::Service => PhoneReading::Unknown,
                other => other,
            },
            None if international(&dialed.digits).is_some() => PhoneReading::Ready,
            None => PhoneReading::Unknown,
        };
    }
    if rules.region.eq_ignore_ascii_case(BRAZIL) {
        brazilian(&dialed.digits, rules)
    } else {
        elsewhere(text, &rules.region)
    }
}

/// What makes two numbers the same, however they are written.
pub(crate) fn key(text: &str, rules: &PhoneRules) -> Option<String> {
    match read(text, rules) {
        PhoneReading::Ready => Some(only_digits(text)),
        PhoneReading::Fix(fix) => Some(only_digits(&fix.number)),
        // Two people without the area code may live in different cities, but it is worth asking.
        PhoneReading::NoAreaCode => Some(format!("local {}", only_digits(text))),
        // Whoever has the number of the bank is not the bank.
        PhoneReading::Service | PhoneReading::Unknown => None,
    }
}

fn only_digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// What somebody would press on the phone.
struct Dialed {
    digits: String,
    has_plus: bool,
    /// `*144` and `#31#`.
    is_code: bool,
}

impl Dialed {
    /// `None` when there is more than a number.
    fn read(text: &str) -> Option<Self> {
        let text = text.trim_matches(|letter: char| letter.is_whitespace() || is_invisible(letter));
        // "0xx11" was the way to say "zero, any carrier, 11".
        let text = text.to_lowercase().replacen("xx", "", 1);
        let (has_plus, rest) = match text.strip_prefix('+') {
            Some(rest) => (true, rest),
            None => (false, text.as_str()),
        };
        let is_code = rest.starts_with(['*', '#']);
        let mut digits = String::new();
        for letter in rest.chars() {
            match letter {
                '0'..='9' => digits.push(letter),
                '*' | '#' if is_code => {}
                ' ' | '-' | '.' | '(' | ')' | '\u{a0}' | '\u{2010}'..='\u{2015}' => {}
                letter if is_invisible(letter) => {}
                _ => return None,
            }
        }
        (!digits.is_empty()).then_some(Self {
            digits,
            has_plus,
            is_code,
        })
    }
}

/// Marks of the direction of the text, which come along when a number is copied on an iPhone.
fn is_invisible(letter: char) -> bool {
    matches!(letter, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// Numbers of Brazil go first through here: the library takes for good some that are not.
fn brazilian(digits: &str, rules: &PhoneRules) -> PhoneReading {
    let starts = |prefixes: &[String]| prefixes.iter().any(|prefix| digits.starts_with(prefix));
    if starts(&DATA.service_prefixes) || (digits.len() == 8 && starts(&DATA.shared_prefixes)) {
        return PhoneReading::Service;
    }
    if let Some(abroad) = digits.strip_prefix("00") {
        return match abroad.strip_prefix("55") {
            Some(national) => local(national),
            // There may be a carrier in the middle, so somebody has to look.
            None => international(abroad).map_or(PhoneReading::Unknown, |number| {
                PhoneReading::Fix(PhoneFix {
                    number,
                    adds: Added::Country,
                    is_guess: true,
                })
            }),
        };
    }
    let is_area = |area: &str| DATA.area_codes.iter().any(|own| own == area);
    match (digits.strip_prefix('0'), digits.len()) {
        // Zero, the two digits of a carrier, the area and the number.
        (Some(rest), 13 | 14) => rest.get(2..).map_or(PhoneReading::Unknown, local),
        (Some(rest), _) => local(rest),
        (None, 12 | 13) => digits
            .strip_prefix("55")
            .map_or(PhoneReading::Unknown, local),
        (None, 8 | 9) => match rules.area_code.as_deref().filter(|area| is_area(area)) {
            Some(area) => match local(&format!("{area}{digits}")) {
                PhoneReading::Fix(fix) => PhoneReading::Fix(PhoneFix {
                    adds: Added::AreaCode,
                    is_guess: true,
                    ..fix
                }),
                other => other,
            },
            None if matches!(local(&format!("11{digits}")), PhoneReading::Fix(_)) => {
                PhoneReading::NoAreaCode
            }
            None => PhoneReading::Unknown,
        },
        (None, _) => local(digits),
    }
}

/// The area code and the number.
fn local(digits: &str) -> PhoneReading {
    let Some((area, number)) = digits.split_at_checked(2) else {
        return PhoneReading::Unknown;
    };
    if !DATA.area_codes.iter().any(|own| own == area) {
        return PhoneReading::Unknown;
    }
    let (number, adds) = match (number.len(), number.as_bytes().first()) {
        (9, Some(b'9')) | (8, Some(b'2'..=b'5')) => (number.to_owned(), Added::Country),
        (8, Some(b'6'..=b'9')) => (format!("9{number}"), Added::NinthDigit),
        _ => return PhoneReading::Unknown,
    };
    let (start, end) = number.split_at(number.len() - 4);
    PhoneReading::Fix(PhoneFix {
        number: format!("+55 {area} {start}-{end}"),
        adds,
        // Some numbers with 7 were of radios, which never got the ninth digit.
        is_guess: adds == Added::NinthDigit && number.starts_with("97"),
    })
}

/// A number that starts with the country, as the world writes it.
fn international(digits: &str) -> Option<String> {
    formatted(&format!("+{digits}"), None)
}

/// Whether there are phone numbers in a place with these two letters.
pub fn is_region(region: &str) -> bool {
    region.len() == 2 && region.to_ascii_uppercase().parse::<Region>().is_ok()
}

fn elsewhere(text: &str, region: &str) -> PhoneReading {
    let region = region.to_ascii_uppercase().parse::<Region>().ok();
    let number = region.and_then(|region| formatted(text, Some(region)));
    number.map_or(PhoneReading::Unknown, |number| {
        PhoneReading::Fix(PhoneFix {
            number,
            adds: Added::Country,
            is_guess: false,
        })
    })
}

fn formatted(text: &str, region: Option<Region>) -> Option<String> {
    let number = PHONE_NUMBER_UTIL.parse(text, region).ok()?;
    let is_plain = PHONE_NUMBER_UTIL.is_valid_number(&number);
    is_plain.then(|| {
        number
            .format_as(PhoneNumberFormat::International)
            .to_string()
    })
}

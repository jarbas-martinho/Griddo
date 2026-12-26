//! How an address book is, in numbers. No name and no phone comes out of here.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::{
    card::Card,
    company::Companies,
    phone::{Added, PhoneReading, PhoneRules, read},
    repeated::repeated,
    suggest::{Reason, Suggestion, suggestions},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    pub contacts: usize,
    pub lists: usize,
    pub phones: usize,
    /// Phones that Griddo knows how to correct.
    pub phones_to_fix: usize,
    /// Of the ones to correct, those that only miss the country.
    pub phones_without_country: usize,
    /// Of the ones to correct, those that miss the ninth digit, and maybe the country too.
    pub phones_without_ninth_digit: usize,
    pub phones_without_area_code: usize,
    /// Phones that somebody has to look at.
    pub phones_unknown: usize,
    pub names_to_fix: usize,
    /// Contacts with the company written in the name.
    pub companies_in_names: usize,
    pub contacts_without_name: usize,
    /// Neither a phone nor an e-mail.
    pub contacts_out_of_reach: usize,
    /// Contacts that share a phone, an e-mail or a name with another.
    pub contacts_repeated: usize,
}

impl Diagnosis {
    pub fn of(cards: &[Card], rules: &PhoneRules) -> Self {
        let mut diagnosis = Self::default();
        let companies = Companies::of(cards);
        for card in cards {
            if card.is_list() {
                diagnosis.lists += 1;
                continue;
            }
            diagnosis.contacts += 1;
            for (_, phone) in card.phones() {
                diagnosis.phones += 1;
                match read(&phone, rules) {
                    PhoneReading::Ready | PhoneReading::Service => {}
                    PhoneReading::Fix(fix) => {
                        diagnosis.phones_to_fix += 1;
                        match fix.adds {
                            Added::Country => diagnosis.phones_without_country += 1,
                            Added::NinthDigit => diagnosis.phones_without_ninth_digit += 1,
                            Added::AreaCode => {}
                        }
                    }
                    PhoneReading::NoAreaCode => diagnosis.phones_without_area_code += 1,
                    PhoneReading::Unknown => diagnosis.phones_unknown += 1,
                }
            }
            let suggestions = suggestions(card, rules, &companies);
            let is_name = |reason| matches!(reason, Reason::Letters | Reason::Spaces);
            diagnosis.names_to_fix +=
                usize::from(suggestions.iter().any(|item| is_name(item.reason)));
            let is_company = |item: &Suggestion| item.reason == Reason::Company;
            diagnosis.companies_in_names += usize::from(suggestions.iter().any(is_company));
            diagnosis.contacts_without_name += usize::from(card.full_name().is_empty());
            let is_reached = card.phones().next().is_some() || card.emails().next().is_some();
            diagnosis.contacts_out_of_reach += usize::from(!is_reached);
        }
        let cases = repeated(cards, rules).into_iter();
        let cards: BTreeSet<usize> = cases.flat_map(|case| case.cards).collect();
        diagnosis.contacts_repeated = cards.len();
        diagnosis
    }
}

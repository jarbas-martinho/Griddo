//! Names, repeated contacts and the numbers of an address book.

#![allow(clippy::unwrap_used)]

use griddo_contacts::{
    Card, Companies, Diagnosis, PhoneRules, Suggestion,
    repeated::{Common, repeated},
    suggest::Reason,
    suggestions,
};
use pretty_assertions::assert_eq;

fn card(lines: &[&str]) -> Card {
    let lines = lines.join("\r\n");
    Card::read(&format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\n{lines}\r\nEND:VCARD\r\n"
    ))
    .unwrap()
}

fn tidy(lines: &[&str]) -> Vec<Suggestion> {
    suggestions(&card(lines), &PhoneRules::default(), &Companies::default())
}

#[test]
fn names_get_their_letters_back() {
    for (before, after) in [
        ("MARIA  DA SILVA", "Maria da Silva"),
        ("joão dos santos", "João dos Santos"),
        ("DRA. ANA D'ÁVILA", "Dra. Ana D'Ávila"),
        ("DR. JP SÁ-CARNEIRO II", "Dr. JP Sá-Carneiro II"),
        ("LUIZ E ANA", "Luiz e Ana"),
    ] {
        let found = tidy(&[&format!("FN:{before}")]);
        assert_eq!(found.len(), 1, "{before}");
        assert_eq!(
            (found[0].reason, found[0].after.as_str()),
            (Reason::Letters, after)
        );
        assert!(!found[0].is_guess);
    }
    // It may be an acronym.
    assert!(tidy(&["FN:PADARIA"])[0].is_guess);
}

#[test]
fn good_names_and_companies_are_left_alone() {
    let company = [
        "FN:IBM BRASIL",
        "N:;;;;",
        "ORG:IBM BRASIL;",
        "X-ABShowAs:COMPANY",
    ];
    assert_eq!(tidy(&company), []);
    assert_eq!(tidy(&["FN:IBM BRASIL", "ORG:IBM BRASIL;"]), []);
    assert_eq!(tidy(&["FN:Maria da Silva", "N:da Silva;Maria;;;"]), []);
    assert_eq!(tidy(&["FN:李小龙"]), []);
    let list = [
        "FN:SAÚDE",
        "X-ADDRESSBOOKSERVER-KIND:group",
        "TEL:11900001234",
    ];
    assert_eq!(tidy(&list), []);
}

#[test]
fn spaces_to_spare_go_away() {
    let found = tidy(&["N:Lima ;  Ana;;;", "FN: Ana  Lima"]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].reason, Reason::Spaces);
    assert_eq!(
        (found[0].before.as_str(), found[0].after.as_str()),
        (" Ana  Lima", "Ana Lima")
    );
}

#[test]
fn finds_who_may_be_the_same_person() {
    let cards = [
        card(&["FN:Zé", "TEL:(11) 8000-1234"]),
        card(&[
            "FN:José Lima",
            "TEL:+55 11 98000-1234",
            "EMAIL:ze@example.com",
        ]),
        card(&["FN:jose  lima", "EMAIL:ZE@example.com"]),
        card(&["FN:Bank", "TEL:0800 000 1234"]),
        card(&["FN:Insurance", "TEL:0800 000 1234"]),
        card(&["TEL:3100-1234"]),
        card(&["TEL:31001234"]),
        card(&["FN:José Lima", "X-ADDRESSBOOKSERVER-KIND:group"]),
        card(&["NOTE:nobody"]),
        card(&["NOTE:nobody"]),
    ];

    let found = repeated(&cards, &PhoneRules::default());

    let found: Vec<(Vec<usize>, Vec<Common>)> = found
        .into_iter()
        .map(|case| {
            (
                case.cards.into_iter().collect(),
                case.common.into_iter().collect(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (vec![0, 1], vec![Common::Phone]),
            (vec![1, 2], vec![Common::Email, Common::Name]),
            (vec![5, 6], vec![Common::Phone]),
        ]
    );
}

#[test]
fn an_address_book_in_numbers() {
    let cards = [
        card(&[
            "FN:MARIA LIMA",
            "TEL:11 90000-1234",
            "TEL:90000-1234",
            "TEL:11 8000-1234",
            "TEL:190",
        ]),
        card(&["FN:Maria Lima", "TEL:+55 11 90000-1234", "TEL:talvez 1234"]),
        card(&["NOTE:empty"]),
        card(&["FN:Rui - Padaria Sol", "EMAIL:rui@example.com"]),
        card(&["FN:Family", "X-ADDRESSBOOKSERVER-KIND:group"]),
    ];

    assert_eq!(
        Diagnosis::of(&cards, &PhoneRules::default()),
        Diagnosis {
            contacts: 4,
            lists: 1,
            phones: 6,
            phones_to_fix: 2,
            phones_without_country: 1,
            phones_without_ninth_digit: 1,
            phones_without_area_code: 1,
            phones_unknown: 1,
            names_to_fix: 1,
            companies_in_names: 1,
            contacts_without_name: 1,
            contacts_out_of_reach: 1,
            contacts_repeated: 2,
        }
    );
}

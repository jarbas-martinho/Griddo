//! Reading a card and changing only what was asked.

#![allow(clippy::unwrap_used)]

use griddo_contacts::{Card, CardError, CardFile, Companies, PhoneRules, suggestions};
use pretty_assertions::assert_eq;
use proptest::prelude::*;

/// Made up, in the way that iCloud writes: groups, labels, a photo, folds and unknown lines.
const LIVIA: &str = include_str!("fixtures/livia.vcf");

fn changed_lines(before: &str, after: &str) -> Vec<String> {
    let pairs = before.split("\r\n").zip(after.split("\r\n"));
    pairs
        .filter(|(before, after)| before != after)
        .map(|(_, after)| after.to_owned())
        .collect()
}

#[test]
fn a_card_that_nobody_changed_is_the_same_to_the_last_byte() {
    assert_eq!(Card::read(LIVIA).unwrap().to_string(), LIVIA);
}

#[test]
fn reads_what_a_card_says() {
    let card = Card::read(LIVIA).unwrap();

    assert_eq!(card.full_name(), "LÍVIA DA ARAÚJO");
    assert_eq!(card.company(), "Padaria São João");
    let phones: Vec<String> = card.phones().map(|(_, phone)| phone).collect();
    assert_eq!(phones, ["011 90000-1234", "(11) 3000-1234"]);
    let note = card.first("NOTE").unwrap().text();
    assert!(
        note.ends_with(
            "em março, prefere mensagem de manhã e avisa quando viaja para a casa da mãe"
        )
    );
    let address = card.first("ADR").unwrap().parts();
    assert_eq!(address[2], "Rua das Acácias, 10\nApto 5");
    assert_eq!(card.first("ADR").unwrap().group.as_deref(), Some("item3"));
    let unknown = card.first("X-GRIDDO-DESCONHECIDO").unwrap();
    assert_eq!(unknown.text(), "fica como está");
    let types: Vec<&str> = card.all("TEL").nth(1).unwrap().1.param("TYPE").collect();
    assert_eq!(types, ["CELL", "VOICE"]);
}

#[test]
fn accepting_a_suggestion_changes_only_its_lines() {
    let card = Card::read(LIVIA).unwrap();
    let found = suggestions(&card, &PhoneRules::default(), &Companies::default());
    let after = |place: usize| {
        let mut card = card.clone();
        card.accept(&found[place]).unwrap();
        changed_lines(LIVIA, &card.to_string())
    };

    assert_eq!(found.len(), 3);
    assert_eq!(after(0), ["N:Araújo;Lívia;da;;", "FN:Lívia da Araújo"]);
    assert_eq!(after(1), ["item1.TEL;type=pref:+55 11 90000-1234"]);
    assert_eq!(after(2), ["TEL;type=CELL;type=VOICE:+55 11 3000-1234"]);
}

#[test]
fn every_suggestion_can_be_accepted_one_after_the_other() {
    let mut card = Card::read(LIVIA).unwrap();
    for suggestion in suggestions(&card, &PhoneRules::default(), &Companies::default()) {
        card.accept(&suggestion).unwrap();
    }

    assert_eq!(changed_lines(LIVIA, &card.to_string()).len(), 4);
    assert_eq!(
        suggestions(&card, &PhoneRules::default(), &Companies::default()),
        []
    );
    assert_eq!(Card::read(&card.to_string()).unwrap(), card);
}

#[test]
fn a_suggestion_for_what_the_card_was_is_refused() {
    let old = Card::read(LIVIA).unwrap();
    let suggestion = &suggestions(&old, &PhoneRules::default(), &Companies::default())[1];
    let now = LIVIA.replace("011 90000-1234", "011 90000-9999");
    let mut card = Card::read(&now).unwrap();

    assert_eq!(card.accept(suggestion), Err(CardError::Changed));
    assert_eq!(card.to_string(), now);
}

#[test]
fn a_long_value_is_folded_between_letters() {
    let name = "MARIA ÂNGELA CONCEIÇÃO ".repeat(8);
    let text = format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:{name}\r\nEND:VCARD\r\n");
    let mut card = Card::read(&text).unwrap();
    let suggestion = suggestions(&card, &PhoneRules::default(), &Companies::default()).remove(0);

    card.accept(&suggestion).unwrap();

    let text = card.to_string();
    assert!(text.split("\r\n").all(|line| line.len() <= 75));
    let again = Card::read(&text).unwrap();
    let expected = "Maria Ângela Conceição ".repeat(8);
    assert_eq!(again.first("FN").unwrap().text(), expected.trim());
}

#[test]
fn reads_and_changes_the_cards_of_old_phones() {
    let text = "BEGIN:VCARD\nVERSION:2.1\nN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:=4A=4F=C3=83=4F;=\n=41=4E=41;;;\nTEL;CELL;PREF:11900001234\nNOTE:first part\n and more\nEND:VCARD\n";
    let mut card = Card::read(text).unwrap();

    assert_eq!(card.full_name(), "ANA JOÃO");
    assert_eq!(card.first("NOTE").unwrap().text(), "first part and more");
    let types: Vec<&str> = card.first("TEL").unwrap().param("TYPE").collect();
    assert_eq!(types, ["CELL", "PREF"]);

    let suggestion = suggestions(&card, &PhoneRules::default(), &Companies::default()).remove(0);
    card.accept(&suggestion).unwrap();
    assert!(
        card.to_string()
            .contains("QUOTED-PRINTABLE:Jo=C3=A3o;Ana;;;\nTEL")
    );
    assert_eq!(card.full_name(), "Ana João");
}

#[test]
fn a_file_gives_every_card_and_counts_what_is_broken() {
    let list =
        "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Saúde\r\nX-ADDRESSBOOKSERVER-KIND:group\r\nEND:VCARD\r\n";
    let secretary = "BEGIN:VCARD\nVERSION:2.1\nAGENT:\nBEGIN:VCARD\nEND:VCARD\nEND:VCARD\n";
    let file = CardFile::read(&format!(
        "\u{feff}{LIVIA}\r\n{list}lost line\r\n{secretary}BEGIN:VCARD\r\nFN:Never ends"
    ));

    assert_eq!(file.cards.len(), 2);
    assert_eq!(file.broken, 3);
    assert_eq!(file.cards[0].to_string(), LIVIA);
    assert!(file.cards[1].is_list());
}

#[test]
fn what_is_not_one_card_is_refused() {
    let two = format!("{LIVIA}{LIVIA}");
    for text in ["", "FN:Ana\r\n", "BEGIN:VCARD\r\nFN:Ana\r\n", &two] {
        assert_eq!(Card::read(text), Err(CardError::NotACard));
    }
}

#[test]
fn nobody_shows_up_in_a_log() {
    let card = Card::read(LIVIA).unwrap();
    let found = suggestions(&card, &PhoneRules::default(), &Companies::default());
    let log = format!("{card:?} {found:?} {:?}", card.first("NOTE"));
    for secret in ["LÍVIA", "Lívia", "90000", "março"] {
        assert!(!log.contains(secret), "{secret} is in {log}");
    }
}

proptest! {
    #[test]
    fn whatever_is_inside_a_card_stays(inside in "([ -~áÇ😀=\\\\;:,\"\t]{0,30}\r?\n){0,12}") {
        let text = format!("BEGIN:VCARD\r\n{inside}END:VCARD\r\n");
        if let Ok(card) = Card::read(&text) {
            prop_assert_eq!(card.to_string(), text);
        }
    }

    #[test]
    fn a_name_comes_back_as_it_was_written(name in "[A-ZÁÇ,;\\\\ ]{1,90}") {
        let start = "BEGIN:VCARD\r\nVERSION:3.0\r\n";
        let value = name.replace('\\', "\\\\").replace(',', "\\,").replace(';', "\\;");
        let mut card = Card::read(&format!("{start}FN:{value}\r\nX-OTHER:1\r\nEND:VCARD\r\n")).unwrap();
        for suggestion in suggestions(&card, &PhoneRules::default(), &Companies::default()) {
            card.accept(&suggestion).unwrap();
            let again = Card::read(&card.to_string()).unwrap();
            prop_assert_eq!(again.full_name(), suggestion.after);
            prop_assert!(again.to_string().ends_with("\r\nX-OTHER:1\r\nEND:VCARD\r\n"));
        }
    }
}

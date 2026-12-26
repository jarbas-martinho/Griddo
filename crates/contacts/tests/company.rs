//! Finding the company in names that people wrote.

#![allow(clippy::unwrap_used)]

use griddo_contacts::{
    Card, Clue, Companies, Fields, PhoneRules, Suggestion,
    company::with_company,
    suggest::{Reason, company_from_ai},
    suggestions,
};
use pretty_assertions::assert_eq;

fn contact(first: &str, last: &str, company: &str) -> Card {
    let text = format!(
        "BEGIN:VCARD\nVERSION:3.0\nN:{last};{first};;;\nFN:{first} {last}\nORG:{company};\nUID:1\nEND:VCARD\n"
    );
    Card::read(&text).unwrap()
}

fn found(first: &str, last: &str, others: &[&str]) -> Option<Suggestion> {
    let others: Vec<Card> = others.iter().map(|name| contact("X", "", name)).collect();
    let card = contact(first, last, "");
    let found = suggestions(&card, &PhoneRules::default(), &Companies::of(&others));
    found.into_iter().find(|own| own.reason == Reason::Company)
}

/// The name that stays, the company, and whether it is a guess.
fn split(first: &str, last: &str, others: &[&str]) -> Option<(String, String, bool)> {
    let own = found(first, last, others)?;
    Some((own.after, own.company?.name, own.is_guess))
}

fn is(name: &str, company: &str, is_guess: bool) -> Option<(String, String, bool)> {
    Some((name.to_owned(), company.to_owned(), is_guess))
}

#[test]
fn finds_the_company_after_the_name() {
    assert_eq!(
        split("Ana", "Clínica Vida", &[]),
        is("Ana", "Clínica Vida", false)
    );
    assert_eq!(
        split("Ana", "da Oficina Dois Irmãos", &[]),
        is("Ana", "Oficina Dois Irmãos", false)
    );
    assert_eq!(
        split("Rui", "- Tintas Cor", &[]),
        is("Rui", "Tintas Cor", true)
    );
    assert_eq!(
        split("Rui", "(Padaria Sol)", &[]),
        is("Rui", "Padaria Sol", false)
    );
    assert_eq!(split("Rui (Solar)", "", &[]), is("Rui", "Solar", true));
    assert_eq!(
        split("Rui", "Lima | Solar Energia", &[]),
        is("Rui Lima", "Solar Energia", true)
    );
}

#[test]
fn finds_the_company_that_is_the_whole_name() {
    assert_eq!(
        split("Farmácia", "Boa Saúde", &[]),
        is("", "Farmácia Boa Saúde", false)
    );
    assert_eq!(
        split("Souza e Lima", "Ltda.", &[]),
        is("", "Souza e Lima Ltda.", false)
    );
    assert_eq!(
        split("Souza", "Advocacia", &[]),
        is("", "Souza Advocacia", true)
    );
    assert_eq!(split("Oficina", "", &[]), is("", "Oficina", true));
}

#[test]
fn finds_the_company_of_somebody_else() {
    let others = ["Solar Energia", "Nimbo"];
    assert_eq!(
        split("Ana", "Lima Solar Energia", &others),
        is("Ana Lima", "Solar Energia", false)
    );
    assert_eq!(split("Ana", "Nimbo", &others), is("Ana", "Nimbo", true));
    // It is the contact of the company, and nobody would be left in the name.
    assert_eq!(split("Nimbo", "", &others), None);
}

#[test]
fn a_shouted_name_is_fixed_with_the_company() {
    assert_eq!(
        split("ANA LIMA", "CLÍNICA VIDA", &[]),
        is("Ana Lima", "CLÍNICA VIDA", false)
    );
}

#[test]
fn leaves_people_alone() {
    for (first, last) in [
        ("Ana", "Lima"),
        ("Ana", "(mãe do Rui)"),
        ("Ana", "- trabalho"),
        ("Ana", "(casa)"),
        ("Rui", "(conheci no ônibus)"),
        ("Maria", "das Dores"),
        ("Jean-Pierre", "Dubois"),
        ("(Rui)", ""),
        ("-", ""),
    ] {
        assert_eq!(split(first, last, &[]), None, "{first} {last}");
    }
}

#[test]
fn a_contact_that_has_a_company_keeps_it() {
    let card = contact("Ana", "Clínica Vida", "Padaria Sol");
    let found = suggestions(&card, &PhoneRules::default(), &Companies::default());
    assert!(found.iter().all(|own| own.reason != Reason::Company));
    assert!(company_from_ai(&card, "Clínica Vida").is_none());
}

#[test]
fn accepting_moves_the_company() {
    let mut card = contact("Ana", "Clínica Vida", "");
    let found = found("Ana", "Clínica Vida", &[]).unwrap();
    assert_eq!(
        found.company.clone().unwrap().clue,
        Clue::Word {
            word: "Clínica".to_owned()
        }
    );
    card.accept(&found).unwrap();
    let text = card.to_string();
    assert!(
        text.contains("\nN:;Ana;;;\nFN:Ana\nORG:Clínica Vida;\n"),
        "{text}"
    );
    // It was for a card with another name.
    assert!(card.accept(&found).is_err());
}

#[test]
fn an_ai_only_points_to_what_is_in_the_name() {
    let card = contact("Ana", "Lima Vetor", "");
    let own = company_from_ai(&card, "vetor").unwrap();
    assert!(own.is_guess);
    assert_eq!(own.after, "Ana Lima");
    assert_eq!(own.company.unwrap().name, "Vetor");
    assert!(company_from_ai(&card, "Vetor Engenharia").is_none());
    assert!(company_from_ai(&card, "").is_none());
    assert!(company_from_ai(&card, "Ana Vetor").is_none());
}

#[test]
fn a_company_for_many_contacts_leaves_their_surnames() {
    let fill = |first: &str, last: &str| {
        let fields = with_company(&Fields::of(&contact(first, last, "")), "Solar Energia");
        assert_eq!(fields.company, "Solar Energia");
        (fields.person(), fields.is_company)
    };
    assert_eq!(
        fill("Ana", "Lima da solar energia"),
        ("Ana Lima".to_owned(), false)
    );
    assert_eq!(fill("Ana", "Lima"), ("Ana Lima".to_owned(), false));
    assert_eq!(fill("Solar", "Energia"), (String::new(), true));
    let other = with_company(
        &Fields::of(&contact("Ana", "Lima", "Nimbo")),
        "Solar Energia",
    );
    assert_eq!(other.company, "Solar Energia");
}

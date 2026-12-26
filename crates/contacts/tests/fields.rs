//! A contact filled in by a person, and how much of its card stays as it was.

#![allow(clippy::unwrap_used)]

use griddo_contacts::{
    Accepted, Address, Card, CardError, CardId, ChangePlan, Entry, Fields, Label, StoredCard,
    Wanted, compare::differences, label::known_labels,
};
use pretty_assertions::assert_eq;
use proptest::prelude::*;

const LIVIA: &str = include_str!("fixtures/livia.vcf");

fn livia() -> Card {
    Card::read(LIVIA).unwrap()
}

fn card(lines: &[&str]) -> Card {
    let text = format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\n{}\r\nEND:VCARD\r\n",
        lines.join("\r\n")
    );
    Card::read(&text).unwrap()
}

/// The card after the change, as lines.
fn changed(card: &Card, change: impl FnOnce(&mut Fields)) -> Vec<String> {
    let mut fields = Fields::of(card);
    change(&mut fields);
    let after = card.with_fields(&fields, "BR").unwrap();
    after.to_string().lines().map(str::to_owned).collect()
}

/// The lines that left and the ones that came.
fn moved(card: &Card, change: impl FnOnce(&mut Fields)) -> (Vec<String>, Vec<String>) {
    let before: Vec<String> = card.to_string().lines().map(str::to_owned).collect();
    let after = changed(card, change);
    let without = |own: &[String], other: &[String]| {
        let own = own.iter().filter(|line| !other.contains(line));
        own.cloned().collect::<Vec<_>>()
    };
    (without(&before, &after), without(&after, &before))
}

fn new(label: Label, value: &str) -> Entry {
    Entry {
        line: None,
        label,
        value: value.to_owned(),
    }
}

#[test]
fn reads_everything_that_a_person_can_fill_in() {
    let fields = Fields::of(&livia());
    assert_eq!(fields.first, "LÍVIA");
    assert_eq!(fields.middle, "DA");
    assert_eq!(fields.last, "ARAÚJO");
    assert_eq!(fields.company, "Padaria São João");
    assert_eq!(fields.job, "Confeiteira");
    assert_eq!(fields.birthday, "1990-05-12");
    assert!(
        fields
            .note
            .ends_with("e avisa quando viaja para a casa da mãe")
    );
    let said = |list: &[Entry]| -> Vec<(Label, String)> {
        let list = list.iter();
        list.map(|own| (own.label.clone(), own.value.clone()))
            .collect()
    };
    assert_eq!(
        said(&fields.phones),
        [
            (Label::own("Zap"), "011 90000-1234".to_owned()),
            (Label::known("Mobile"), "(11) 3000-1234".to_owned()),
        ]
    );
    assert_eq!(
        said(&fields.emails),
        [(Label::known("Other"), "livia@example.com".to_owned())]
    );
    assert_eq!(
        said(&fields.related),
        [(Label::known("Mother"), "Célia".to_owned())]
    );
    assert_eq!(
        said(&fields.social),
        [(Label::known("instagram"), "livia.exemplo".to_owned())]
    );
    let address = &fields.addresses[0];
    assert_eq!(address.street, "Rua das Acácias, 10\nApto 5");
    assert_eq!(address.label, Label::known("Home"));
    assert_eq!(
        (address.city.as_str(), address.state.as_str()),
        ("São Paulo", "SP")
    );
}

#[test]
fn changing_nothing_keeps_every_byte() {
    let card = livia();
    let after = card.with_fields(&Fields::of(&card), "BR").unwrap();
    assert_eq!(after.to_string(), LIVIA);
}

#[test]
fn only_the_line_of_what_changed_is_written() {
    let (left, came) = moved(&livia(), |fields| {
        fields.phones[1].value = "+55 11 3000-1234".to_owned();
    });
    assert_eq!(left, ["TEL;type=CELL;type=VOICE:(11) 3000-1234"]);
    assert_eq!(came, ["TEL;type=CELL;type=VOICE:+55 11 3000-1234"]);
}

#[test]
fn the_name_that_shows_up_follows_the_parts() {
    let (left, came) = moved(&livia(), |fields| {
        fields.first = "Lívia".to_owned();
        fields.middle = "da".to_owned();
        fields.last = "Araújo".to_owned();
    });
    assert_eq!(left, ["N:ARAÚJO;LÍVIA;DA;;", "FN:LÍVIA DA ARAÚJO"]);
    assert_eq!(came, ["N:Araújo;Lívia;da;;", "FN:Lívia da Araújo"]);
}

#[test]
fn a_company_shows_up_by_its_name() {
    let (left, came) = moved(&livia(), |fields| {
        fields.is_company = true;
    });
    assert_eq!(left, ["FN:LÍVIA DA ARAÚJO"]);
    assert_eq!(came, ["FN:Padaria São João", "X-ABShowAs:COMPANY"]);
    let shop = card(&["N:;;;;", "FN:Loja", "ORG:Loja;", "X-ABShowAs:COMPANY"]);
    let (left, came) = moved(&shop, |fields| {
        fields.is_company = false;
        fields.first = "Ana".to_owned();
    });
    assert_eq!(left, ["N:;;;;", "FN:Loja", "X-ABShowAs:COMPANY"]);
    assert_eq!(came, ["N:;Ana;;;", "FN:Ana"]);
}

#[test]
fn taking_something_away_takes_its_label_too() {
    let (left, came) = moved(&livia(), |fields| {
        fields.phones.remove(0);
        fields.addresses.clear();
        fields.related[0].value = "  ".to_owned();
        fields.birthday.clear();
        fields.job.clear();
    });
    assert_eq!(came, Vec::<String>::new());
    let names: Vec<&str> = left
        .iter()
        .map(|line| line.split([':', ';']).next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "TITLE",
            "item1.TEL",
            "item1.X-ABLabel",
            "item3.ADR",
            "item3.X-ABADR",
            "BDAY",
            "item4.X-ABRELATEDNAMES",
            "item4.X-ABLabel",
        ]
    );
}

#[test]
fn new_things_are_written_as_apple_does() {
    let (left, came) = moved(&livia(), |fields| {
        fields.nickname = "Li".to_owned();
        fields.department = "Doces".to_owned();
        fields
            .phones
            .push(new(Label::known("iPhone"), "+55 11 90000-9999"));
        fields
            .phones
            .push(new(Label::own("Recado"), "+55 11 3000-9999"));
        fields
            .emails
            .push(new(Label::known("Work"), "doces@example.com"));
        fields
            .urls
            .push(new(Label::known("HomePage"), "https://example.com"));
        fields
            .dates
            .push(new(Label::known("Anniversary"), "--03-09"));
        fields
            .social
            .push(new(Label::known("linkedin"), "livia-exemplo"));
        fields
            .messages
            .push(new(Label::known("Skype"), "livia exemplo"));
        fields.addresses.push(Address {
            label: Label::known("Work"),
            street: "Rua das Flores, 20".to_owned(),
            neighborhood: "Centro".to_owned(),
            city: "Campinas".to_owned(),
            state: "SP".to_owned(),
            postal_code: "13000-000".to_owned(),
            country: "Brasil".to_owned(),
            line: None,
        });
    });
    assert_eq!(left, ["ORG:Padaria São João;"]);
    assert_eq!(
        came,
        [
            "ORG:Padaria São João;Doces",
            "NICKNAME:Li",
            "TEL;type=IPHONE;type=CELL;type=VOICE:+55 11 90000-9999",
            "item5.TEL:+55 11 3000-9999",
            "item5.X-ABLabel:Recado",
            "EMAIL;type=INTERNET;type=WORK:doces@example.com",
            "item6.URL:https://example.com",
            "item6.X-ABLabel:_$!<HomePage>!$_",
            "item7.X-ABDATE;X-APPLE-OMIT-YEAR=1604;value=date:1604-03-09",
            "item7.X-ABLabel:_$!<Anniversary>!$_",
            "X-SOCIALPROFILE;type=linkedin;x-user=livia-exemplo:https://www.linkedin.com",
            " /in/livia-exemplo",
            "IMPP;X-SERVICE-TYPE=Skype:skype:livia%20exemplo",
            "item8.ADR;type=WORK:;;Rua das Flores\\, 20;Campinas;SP;13000-000;Brasil",
            "item8.X-APPLE-SUBLOCALITY:Centro",
            "item8.X-ABADR:br",
        ]
    );
}

#[test]
fn a_label_moves_between_the_types_and_its_own_line() {
    let (left, came) = moved(&livia(), |fields| {
        fields.phones[0].label = Label::known("Work");
        fields.phones[1].label = Label::own("Recado");
    });
    assert_eq!(
        left,
        [
            "item1.TEL;type=pref:011 90000-1234",
            "item1.X-ABLabel:Zap",
            "TEL;type=CELL;type=VOICE:(11) 3000-1234",
        ]
    );
    assert_eq!(
        came,
        [
            "item1.TEL;type=pref;type=WORK;type=VOICE:011 90000-1234",
            "item5.TEL:(11) 3000-1234",
            "item5.X-ABLabel:Recado",
        ]
    );
}

#[test]
fn the_neighborhood_is_a_line_beside_the_address() {
    let (left, came) = moved(&livia(), |fields| {
        fields.addresses[0].neighborhood = "Mooca".to_owned();
    });
    assert_eq!(left, Vec::<String>::new());
    assert_eq!(came, ["item3.X-APPLE-SUBLOCALITY:Mooca"]);
    let home = card(&["FN:Ana", "ADR;type=HOME:;;Rua A;São Paulo;SP;;"]);
    let (_, came) = moved(&home, |fields| {
        fields.addresses[0].neighborhood = "Mooca".to_owned();
    });
    assert_eq!(
        came,
        [
            "item1.ADR;type=HOME:;;Rua A;São Paulo;SP;;",
            "item1.X-APPLE-SUBLOCALITY:Mooca",
        ]
    );
}

#[test]
fn a_birthday_may_have_no_year() {
    let ana = card(&[
        "FN:Ana",
        "BDAY;X-APPLE-OMIT-YEAR=1604;value=date:1604-02-29",
    ]);
    assert_eq!(Fields::of(&ana).birthday, "--02-29");
    let (_, came) = moved(&ana, |fields| fields.birthday = "2000-02-29".to_owned());
    assert_eq!(came, ["BDAY;value=date:2000-02-29"]);
    let compact = card(&["FN:Ana", "BDAY:19900512"]);
    assert_eq!(Fields::of(&compact).birthday, "1990-05-12");
}

#[test]
fn a_date_that_griddo_does_not_read_is_left_alone() {
    let ana = card(&["FN:Ana", "BDAY:em maio", "TEL:+55 11 3000-1234"]);
    assert_eq!(Fields::of(&ana).birthday, "");
    let (left, _) = moved(&ana, |fields| fields.phones.clear());
    assert_eq!(left, ["TEL:+55 11 3000-1234"]);
}

#[test]
fn refuses_what_would_lose_the_contact() {
    let refused = |change: fn(&mut Fields)| {
        let mut fields = Fields::of(&livia());
        change(&mut fields);
        livia().with_fields(&fields, "BR").unwrap_err()
    };
    let nameless = refused(|fields| {
        for text in [
            &mut fields.first,
            &mut fields.middle,
            &mut fields.last,
            &mut fields.company,
        ] {
            text.clear();
        }
    });
    assert_eq!(nameless, CardError::NoName);
    assert_eq!(
        refused(|own| own.birthday = "2025-02-29".to_owned()),
        CardError::BadDate
    );
    assert_eq!(
        refused(|own| own.birthday = "ontem".to_owned()),
        CardError::BadDate
    );
    // The lines are the ones of another card.
    assert_eq!(
        refused(|own| own.phones[0].line = Some(0)),
        CardError::Changed
    );
    assert_eq!(
        refused(|own| own.phones[1] = own.phones[0].clone()),
        CardError::Changed
    );
}

#[test]
fn a_name_that_was_only_in_the_shown_name_is_the_first_name() {
    let ana = card(&["N:;;;;", "FN:Ana Lima"]);
    assert_eq!(Fields::of(&ana).first, "Ana Lima");
    let after = ana.with_fields(&Fields::of(&ana), "BR").unwrap();
    assert_eq!(after.to_string(), ana.to_string());
}

#[test]
fn a_whole_contact_goes_through_the_same_checks() {
    let stored = StoredCard {
        id: CardId::new("livia"),
        version: "1".to_owned(),
        card: livia(),
    };
    let mut fields = Fields::of(&stored.card);
    fields.company = "Confeitaria Lua".to_owned();
    let wanted = Wanted::Fields {
        fields: &fields,
        region: "BR",
    };
    let plan = ChangePlan::new(&[Accepted {
        card: &stored,
        wanted,
    }]);
    assert_eq!(plan.unwrap().changes()[0].differences().len(), 1);
}

#[test]
fn every_label_to_offer_is_read_as_it_was_written() {
    let known = known_labels();
    assert_eq!(known.len(), 8);
    for (kind, ids) in known {
        for id in ids {
            let empty = card(&["FN:Ana"]);
            let mut fields = Fields::of(&empty);
            let entry = new(Label::known(&id), "2001-02-03");
            match kind {
                griddo_contacts::Kind::Phones => fields.phones.push(entry),
                griddo_contacts::Kind::Emails => fields.emails.push(entry),
                griddo_contacts::Kind::Urls => fields.urls.push(entry),
                griddo_contacts::Kind::Dates => fields.dates.push(entry),
                griddo_contacts::Kind::Related => fields.related.push(entry),
                griddo_contacts::Kind::Social => fields.social.push(entry),
                griddo_contacts::Kind::Messages => fields.messages.push(entry),
                griddo_contacts::Kind::Addresses => fields.addresses.push(Address {
                    label: entry.label,
                    city: "Campinas".to_owned(),
                    ..Address::default()
                }),
            }
            // It fails by itself when the label is not read back.
            empty.with_fields(&fields, "BR").unwrap();
        }
    }
}

fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        "[ -~áéõ\n;,\\\\:\"]{0,90}",
        "\\PC{0,30}"
    ]
}

fn entry() -> impl Strategy<Value = Entry> {
    (text(), text(), any::<bool>()).prop_map(|(own, value, is_home)| Entry {
        line: None,
        label: if is_home {
            Label::known("Home")
        } else {
            Label::own(&own)
        },
        value,
    })
}

proptest! {
    /// Whatever the person writes, the card says exactly that or refuses, and the photo, the lists
    /// and the lines that Griddo does not know stay.
    #[test]
    fn whatever_is_written_the_rest_stays(
        first in text(), last in text(), company in text(), note in text(), street in text(),
        phones in prop::collection::vec(entry(), 0..4),
        urls in prop::collection::vec(entry(), 0..3),
        keeps in any::<bool>(),
    ) {
        let card = livia();
        let mut fields = Fields::of(&card);
        fields.first = first;
        fields.last = last;
        fields.company = company;
        fields.note = note;
        fields.addresses[0].street = street;
        if !keeps {
            fields.phones.clear();
        }
        fields.phones.extend(phones);
        fields.urls.extend(urls);
        match card.with_fields(&fields, "BR") {
            Ok(after) => {
                let text = after.to_string();
                for line in ["PHOTO;ENCODING=b;TYPE=JPEG:", "X-GRIDDO-DESCONHECIDO;", "linha sem sentido", "UID:"] {
                    prop_assert!(text.contains(line));
                }
                let again = after.with_fields(&Fields::of(&after), "BR").unwrap();
                prop_assert_eq!(again.to_string(), text);
                let back = after.with_fields(&Fields::of(&after), "BR").unwrap();
                prop_assert!(differences(&after, &back).is_empty());
            }
            Err(error) => prop_assert!(error != CardError::BadDate),
        }
    }
}

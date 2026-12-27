//! Finding companies in the names of contacts.

#![allow(clippy::unwrap_used)]

mod common;

use common::Scripted;
use griddo_ai::{AiError, PersonName, companies_question, find_companies};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};

fn people() -> Vec<PersonName> {
    let person = |name: &str, surname: &str, job: &str| PersonName {
        name: name.to_owned(),
        surname: surname.to_owned(),
        job: job.to_owned(),
    };
    vec![
        person("Marina", "Padaria  Trigo Bom", ""),
        person("Caio", "Ferreira", "Encanador"),
        person("Duda | Tina", "Ótica\nVer", ""),
    ]
}

fn line(number: usize, name: &str, company: &str) -> Value {
    json!({ "number": number, "name": name, "company": company })
}

#[tokio::test]
async fn keeps_only_what_is_about_the_right_contact() {
    let assistant = Scripted::new(&json!({ "contacts": [
        line(1, "marina Padaria Trigo Bom", " Padaria Trigo Bom "),
        line(1, "Marina Padaria Trigo Bom", "Trigo"),
        line(2, "Marina Padaria Trigo Bom", "Padaria Trigo Bom"),
        line(2, "Caio Ferreira", " "),
        line(3, "Duda Tina Ótica Ver", "Ótica Ver"),
        line(0, "Caio Ferreira", "Ferreira"),
        line(9, "Caio Ferreira", "Ferreira"),
    ] }));

    let found = find_companies(&assistant, &people()).await.unwrap();

    let companies: Vec<_> = found.companies.iter().collect();
    assert_eq!(
        companies,
        [
            (&0, &"Padaria Trigo Bom".to_owned()),
            (&2, &"Ótica Ver".to_owned())
        ]
    );
    assert_eq!((found.tokens.input, found.tokens.output), (100, 20));
}

#[tokio::test]
async fn sends_only_names_and_jobs() {
    let assistant = Scripted::new(&json!({ "contacts": [] }));

    find_companies(&assistant, &people()).await.unwrap();

    let question = assistant.question();
    assert!(question.is_about_people);
    assert_eq!(question.text, companies_question(&people()).text);
    assert_eq!(
        question.text,
        "# Contacts\n\n\
         number | name | surname | job\n\
         1 | Marina | Padaria  Trigo Bom | \n\
         2 | Caio | Ferreira | Encanador\n\
         3 | Duda   Tina | Ótica Ver | "
    );
}

#[tokio::test]
async fn an_answer_in_another_format_is_a_failure() {
    let assistant = Scripted::saying("Marina works at a bakery.");
    let found = find_companies(&assistant, &people()).await;
    assert_eq!(found.unwrap_err(), AiError::BadAnswer);
}

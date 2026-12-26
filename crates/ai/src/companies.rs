//! Finding the companies that somebody wrote in the names of contacts.

use std::{collections::BTreeMap, fmt};

use serde::Deserialize;
use serde_json::json;

use crate::assistant::{AiError, Assistant, Question, Tokens, in_a_table};

/// What goes to the AI about a contact, and nothing else does.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct PersonName {
    pub name: String,
    pub surname: String,
    pub job: String,
}

/// It is the name of somebody.
impl fmt::Debug for PersonName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PersonName(…)")
    }
}

impl PersonName {
    /// How it goes in the table.
    pub fn line(&self) -> String {
        let parts = [&self.name, &self.surname, &self.job];
        parts.map(|part| in_a_table(part)).join(" | ")
    }

    fn whole(&self) -> String {
        words_of(&in_a_table(&format!("{} {}", self.name, self.surname)))
    }
}

fn words_of(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

/// What the AI found. The person decides about each one.
#[derive(Clone, PartialEq, Eq)]
pub struct CompaniesFound {
    /// The company of who has one, by the place in the list that was asked about.
    pub companies: BTreeMap<usize, String>,
    pub tokens: Tokens,
}

impl fmt::Debug for CompaniesFound {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let found = self.companies.len();
        write!(formatter, "CompaniesFound({found}, {:?})", self.tokens)
    }
}

#[derive(Deserialize)]
struct Reply {
    contacts: Vec<Line>,
}

#[derive(Deserialize)]
struct Line {
    number: usize,
    name: String,
    company: String,
}

/// Asks the AI which of these names have a company.
pub async fn find_companies(
    assistant: &dyn Assistant,
    people: &[PersonName],
) -> Result<CompaniesFound, AiError> {
    let answer = assistant.ask(&question(people)).await?;
    let reply: Reply = answer.read()?;
    let mut companies = BTreeMap::new();
    for line in reply.contacts {
        let place = line.number.wrapping_sub(1);
        // A wrong number would pin a company on somebody else, so the name has to agree with it.
        let is_right = |person: &&PersonName| {
            person.whole().to_lowercase() == words_of(&line.name).to_lowercase()
        };
        let company = words_of(&line.company);
        if people.get(place).filter(is_right).is_some() && !company.is_empty() {
            companies.entry(place).or_insert(company);
        }
    }
    Ok(CompaniesFound {
        companies,
        tokens: answer.tokens,
    })
}

/// Everything that is sent: a name, a surname and a job in each line.
pub fn question(people: &[PersonName]) -> Question {
    let mut lines = vec![
        "# Contacts\n".to_owned(),
        "number | name | surname | job".to_owned(),
    ];
    for (number, person) in (1..).zip(people) {
        lines.push(format!("{number} | {}", person.line()));
    }
    Question {
        instructions: include_str!("../prompts/find_companies.md").to_owned(),
        text: lines.join("\n"),
        pictures: Vec::new(),
        schema: json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["contacts"],
            "properties": { "contacts": { "type": "array", "items": {
                "type": "object",
                "additionalProperties": false,
                "required": ["number", "name", "company"],
                "properties": {
                    "number": { "type": "integer" },
                    "name": { "type": "string" },
                    "company": { "type": "string" },
                },
            } } },
        }),
        is_about_people: true,
    }
}

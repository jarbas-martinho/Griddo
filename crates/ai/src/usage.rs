//! Reading when each app was last used from pictures of the storage screen.

use std::{collections::BTreeSet, slice};

use griddo_core::{cleanup::LastUse, device::InstalledApp, matcher::is_same_name};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::{Date, macros::format_description};

use crate::assistant::{AiError, Assistant, Picture, Question, Tokens, name_to_send};

/// The last use of an app, as read from a picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UsedApp {
    pub bundle_id: String,
    pub name: String,
    pub last_use: LastUse,
}

/// What the AI read. The person checks it before Griddo uses it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UsageReading {
    pub apps: Vec<UsedApp>,
    /// Names in the pictures without a clear date or without an app of the same name.
    pub unclear: Vec<String>,
    pub tokens: Tokens,
}

#[derive(Deserialize)]
struct Reply {
    apps: Vec<Line>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    number: usize,
    name: String,
    last_use: Kind,
    date: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Date,
    Never,
    Unknown,
}

/// Asks the AI to read the pictures.
pub async fn read_usage(
    assistant: &dyn Assistant,
    pictures: Vec<Picture>,
    apps: &[InstalledApp],
    today: Date,
) -> Result<UsageReading, AiError> {
    let answer = assistant.ask(&question(pictures, apps, today)).await?;
    let reply: Reply = answer.read()?;
    let mut seen = BTreeSet::new();
    let mut read = Vec::new();
    let mut unclear = Vec::new();
    for line in reply.apps {
        match (app_of(&line, apps), last_use_of(&line, today)) {
            (Some(app), Some(last_use)) => {
                if seen.insert(&app.bundle_id) {
                    read.push(UsedApp {
                        bundle_id: app.bundle_id.clone(),
                        name: app.name.clone(),
                        last_use,
                    });
                }
            }
            _ => unclear.push(line.name),
        }
    }
    Ok(UsageReading {
        apps: read,
        unclear,
        tokens: answer.tokens,
    })
}

/// Everything that is sent: the names of the installed apps and the pictures.
pub fn question(pictures: Vec<Picture>, apps: &[InstalledApp], today: Date) -> Question {
    let mut lines = vec!["# Installed apps\n".to_owned(), "number | name".to_owned()];
    for (number, app) in (1..).zip(apps) {
        lines.push(format!("{number} | {}", sent_name(app)));
    }
    let instructions = include_str!("../prompts/read_usage.md");
    Question {
        instructions: instructions.replace("{today}", &today.to_string()),
        text: lines.join("\n"),
        pictures,
        schema: json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["apps"],
            "properties": { "apps": { "type": "array", "items": {
                "type": "object",
                "additionalProperties": false,
                "required": ["number", "name", "lastUse", "date"],
                "properties": {
                    "number": { "type": "integer" },
                    "name": { "type": "string" },
                    "lastUse": { "type": "string", "enum": ["date", "never", "unknown"] },
                    "date": { "type": "string" },
                },
            } } },
        }),
        is_about_people: false,
    }
}

fn sent_name(app: &InstalledApp) -> String {
    name_to_send(&app.name, slice::from_ref(&app.bundle_id))
}

/// A wrong number would pin a date on the wrong app, so the name has to agree with it.
fn app_of<'a>(line: &Line, apps: &'a [InstalledApp]) -> Option<&'a InstalledApp> {
    let has_the_name = |app: &&InstalledApp| is_same_name(&sent_name(app), &line.name);
    let numbered = apps.get(line.number.wrapping_sub(1)).filter(has_the_name);
    numbered.or_else(|| {
        let mut same = apps.iter().filter(has_the_name);
        same.next().filter(|_| same.next().is_none())
    })
}

fn last_use_of(line: &Line, today: Date) -> Option<LastUse> {
    match line.last_use {
        Kind::Never => Some(LastUse::Never),
        Kind::Unknown => None,
        Kind::Date => {
            let format = format_description!("[year]-[month]-[day]");
            let date = Date::parse(&line.date, format).ok()?;
            (date <= today).then_some(LastUse::On { date })
        }
    }
}

//! Reading the storage screen.

#![allow(clippy::unwrap_used)]

mod common;

use common::Scripted;
use griddo_ai::{AiError, Picture, read_usage};
use griddo_core::{
    cleanup::LastUse,
    device::{AppSource, InstalledApp},
};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 24);

fn apps() -> Vec<InstalledApp> {
    let names = ["Fazenda Feliz", "Mapa | Ruas", "Notas", "Notas", "Ônibus"];
    let apps = names.iter().enumerate().map(|(index, name)| InstalledApp {
        bundle_id: format!("app{}", index + 1),
        name: (*name).to_owned(),
        version: None,
        source: AppSource::User,
        offloaded: false,
        app_bytes: None,
        genres: Vec::new(),
    });
    apps.collect()
}

fn line(number: usize, name: &str, last_use: &str, date: &str) -> Value {
    json!({ "number": number, "name": name, "lastUse": last_use, "date": date })
}

#[tokio::test]
async fn keeps_only_what_is_clear() {
    let assistant = Scripted::new(&json!({ "apps": [
        line(1, "Fazenda Feliz", "date", "2026-11-02"),
        line(1, "Fazenda Feliz", "never", ""),
        line(2, "onibus", "never", ""),
        line(4, "Notas", "date", "2026-12-24"),
        line(0, "Notas", "never", ""),
        line(2, "Mapa | Ruas", "unknown", ""),
        line(2, "Mapa | Ruas", "date", "2026-12-25"),
        line(2, "Mapa | Ruas", "date", "24/12/2026"),
        line(99, "Outro", "never", ""),
    ] }));

    let reading = read_usage(&assistant, Vec::new(), &apps(), TODAY)
        .await
        .unwrap();

    let read = reading.apps.iter();
    let read: Vec<_> = read.map(|app| (&*app.bundle_id, app.last_use)).collect();
    let on = |date| LastUse::On { date };
    assert_eq!(
        read,
        [
            ("app1", on(date!(2026 - 11 - 02))),
            ("app5", LastUse::Never),
            ("app4", on(TODAY)),
        ]
    );
    let mapa = "Mapa | Ruas";
    assert_eq!(reading.unclear, ["Notas", mapa, mapa, mapa, "Outro"]);
    let question = assistant.question();
    assert!(question.instructions.contains("from 2026-12-24, which"));
    let list = "2 | Mapa   Ruas\n3 | Notas\n4 | Notas\n5 | Ônibus";
    assert!(question.text.ends_with(list), "{}", question.text);
}

#[tokio::test]
async fn sends_only_the_end_of_an_identifier_that_is_all_there_is() {
    let mut apps = apps();
    let id = "com.employer.holidays";
    (apps[0].bundle_id, apps[0].name) = (id.to_owned(), id.to_owned());
    let assistant = Scripted::new(&json!({ "apps": [line(1, "holidays", "never", "")] }));

    let reading = read_usage(&assistant, Vec::new(), &apps, TODAY).await;

    let sent = assistant.question().text;
    assert!(sent.contains("1 | holidays"), "{sent}");
    assert_eq!(reading.unwrap().apps[0].bundle_id, id);
}

#[test]
fn accepts_only_pictures_that_every_ai_reads() {
    for good in [
        &b"\x89PNG\r\n\x1a\n"[..],
        b"\xFF\xD8\xFF\xE0",
        b"RIFF\0\0\0\0WEBPVP8 ",
    ] {
        assert!(Picture::new(good.to_vec()).is_ok());
    }
    for bad in [&b""[..], b"GIF89a", b"RIFF\0\0\0\0WAVE", b"%PDF"] {
        let error = Picture::new(bad.to_vec()).unwrap_err();
        assert_eq!(error, AiError::PictureFormat);
    }
}

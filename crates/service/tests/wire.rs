//! The requests and replies as the interface sees them.

#![allow(clippy::unwrap_used)]

mod common;

use common::Desk;
use griddo_service::Request;
use pretty_assertions::assert_eq;
use serde_json::{Value, json};

fn request(json: Value) -> Request {
    serde_json::from_value(json).unwrap()
}

/// A request that is only a name.
fn plain(name: &str) -> Request {
    request(json!({ "type": name }))
}

#[tokio::test]
async fn requests_and_replies_travel_as_json() {
    let desk = Desk::new();

    let connect = request(json!({ "type": "connect", "id": "SIMULATED-DEMO" }));
    let home = desk.service.answer(connect).await.unwrap();
    let edit = json!({ "type": "moveScreen", "from": 0, "to": 1 });
    let edit = request(json!({ "type": "edit", "edit": edit, "makeRoom": false }));
    let draft = desk.service.answer(edit).await.unwrap();
    let nothing = desk.service.answer(plain("disconnect")).await.unwrap();

    assert_eq!(home["device"]["name"], "iPhone Demo");
    assert_eq!(home["draft"]["changed"], false);
    assert_eq!(draft["canUndo"], true);
    assert_eq!(nothing, Value::Null);
}

#[tokio::test]
async fn tells_the_version_of_the_program() {
    let desk = Desk::new();

    let about = desk.service.answer(plain("about")).await.unwrap();

    assert_eq!(about["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(about["grid"]["columns"], 4);
}

#[tokio::test]
async fn a_failure_has_a_code_for_the_interface() {
    let desk = Desk::new();

    let failure = desk.service.answer(plain("undo")).await.unwrap_err();

    let failure = serde_json::to_value(failure).unwrap();
    assert_eq!(failure["code"], "service.noIphone");
    assert!(failure["detail"].is_string());
}

#[tokio::test]
async fn pictures_come_ready_to_be_shown() {
    let desk = Desk::new();
    desk.connect().await;

    let icon = request(json!({ "type": "icon", "identifier": "com.waze.iphone" }));
    let icon = desk.service.answer(icon).await.unwrap();
    let screen = desk.service.answer(plain("firstScreen")).await.unwrap();

    for picture in [icon, screen] {
        let url = picture.as_str().unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
    }
}

/// Keys, names of apps and pictures are in the requests, and none of it belongs in a log.
#[test]
fn a_request_shows_only_its_name_in_a_log() {
    let key = json!({ "type": "setAiKey", "provider": "other", "key": "secret", "keep": true });

    assert_eq!(format!("{:?}", request(key)), "SetAiKey");

    let login = json!({ "email": "lia@example.com", "password": "secret" });
    let enter = json!({ "type": "enterContacts", "login": login, "keep": true });

    assert_eq!(format!("{:?}", request(enter)), "EnterContacts");
}

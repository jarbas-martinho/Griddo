//! The service as a browser sees it.

#![allow(clippy::unwrap_used)]

use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use griddo_dev_server::{Options, router};
use http_body_util::BodyExt;
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use tower::ServiceExt;

fn server() -> Router {
    router(&Options::default()).unwrap()
}

async fn post(server: &Router, path: &str, body: &Value) -> (StatusCode, Value) {
    let request = Request::post(path)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let reply = server.clone().oneshot(request).await.unwrap();
    let status = reply.status();
    let body = reply.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or_default())
}

/// Asks something that has to go well.
async fn ask(server: &Router, desk: &str, request: &Value) -> Value {
    let (status, reply) = post(server, &format!("/api/{desk}/call"), request).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    reply
}

#[tokio::test]
async fn answers_what_the_window_would_ask() {
    let server = server();

    let about = ask(&server, "main", &json!({ "type": "about" })).await;

    assert_eq!(about["version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn a_failure_keeps_its_code() {
    let request = json!({ "type": "undo" });

    let (status, failure) = post(&server(), "/api/main/call", &request).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(failure["code"], "service.noIphone");
}

#[tokio::test]
async fn a_request_that_does_not_exist_is_refused() {
    let request = json!({ "type": "eraseEverything" });

    let (status, _) = post(&server(), "/api/main/call", &request).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// A page of someone else can make its own name lead to this computer.
#[tokio::test]
async fn answers_only_to_this_computer_or_to_an_address() {
    let site = tempfile::tempdir().unwrap();
    fs::write(site.path().join("index.html"), "<title>Griddo</title>").unwrap();
    let options = Options {
        site: Some(site.path().to_owned()),
        ..Options::default()
    };
    let server = router(&options).unwrap();
    let status = async |host: &str, path: &str| {
        let request = Request::get(path).header(header::HOST, host);
        let request = request.body(Body::empty()).unwrap();
        server.clone().oneshot(request).await.unwrap().status()
    };

    for path in ["/api/main/events", "/"] {
        for host in ["localhost:4870", "LOCALHOST", "127.0.0.1:4870", "[::1]:80"] {
            assert_eq!(status(host, path).await, StatusCode::OK, "{host}");
        }
        for host in ["evil.example:4870", "localhost.example", "1.1.1.1.example"] {
            assert_eq!(status(host, path).await, StatusCode::FORBIDDEN, "{host}");
        }
    }
}

#[tokio::test]
async fn the_iphone_looks_like_one_on_a_real_cable() {
    let devices = ask(&server(), "main", &json!({ "type": "devices" })).await;

    assert_eq!(devices.as_array().unwrap().len(), 1);
    assert_eq!(devices[0]["connection"], "usb");
    assert_eq!(devices[0]["readiness"], "ready");
}

#[tokio::test]
async fn each_desk_has_its_own_iphones() {
    let server = server();
    let devices = json!({ "type": "devices" });
    let id = ask(&server, "a", &devices).await[0]["id"].clone();

    ask(&server, "a", &json!({ "type": "connect", "id": id })).await;
    let (_, elsewhere) = post(&server, "/api/b/call", &json!({ "type": "refresh" })).await;

    assert_eq!(elsewhere["code"], "service.noIphone");
}

#[tokio::test]
async fn things_happen_to_an_iphone_when_asked() {
    let server = server();
    let devices = json!({ "type": "devices" });

    let unplugged = json!({ "connected": false });
    let (status, _) = post(&server, "/api/main/iphones/0", &unplugged).await;
    let none = ask(&server, "main", &devices).await;
    let another = json!({ "connected": true, "readiness": "needsTrust", "faults": ["locked"] });
    post(&server, "/api/main/iphones/1", &another).await;
    let one = ask(&server, "main", &devices).await;
    let (missing, _) = post(&server, "/api/main/iphones/9", &unplugged).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(none, json!([]));
    assert_eq!(one[0]["readiness"], "needsTrust");
    assert_eq!(missing, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_iphone_can_become_slower() {
    let server = server();
    let devices = json!({ "type": "devices" });
    let id = ask(&server, "main", &devices).await[0]["id"].clone();
    ask(&server, "main", &json!({ "type": "connect", "id": id })).await;

    let slower = json!({ "delayMs": 200 });
    let (status, _) = post(&server, "/api/main/iphones/0", &slower).await;
    let start = Instant::now();
    ask(&server, "main", &json!({ "type": "refresh" })).await;

    assert_eq!(status, StatusCode::OK);
    assert!(start.elapsed() >= Duration::from_millis(200));
}

#[tokio::test]
async fn news_arrive_while_a_write_goes_on() {
    let server = server();
    let id = ask(&server, "main", &json!({ "type": "devices" })).await[0]["id"].clone();
    ask(&server, "main", &json!({ "type": "connect", "id": id })).await;
    let events = Request::get("/api/main/events").body(Body::empty());
    let events = server.clone().oneshot(events.unwrap()).await.unwrap();
    let mut events = events.into_body();

    let edit = json!({ "type": "moveScreen", "from": 0, "to": 1 });
    let edit = json!({ "type": "edit", "edit": edit, "makeRoom": false });
    ask(&server, "main", &edit).await;
    let proposal = ask(&server, "main", &json!({ "type": "propose" })).await;
    let write = json!({ "type": "write", "fingerprint": proposal["fingerprint"] });
    ask(&server, "main", &write).await;

    let news = tokio::time::timeout(Duration::from_secs(5), events.frame()).await;
    let news = news.unwrap().unwrap().unwrap().into_data().unwrap();
    let news = String::from_utf8(news.to_vec()).unwrap();
    let news: Value = serde_json::from_str(news.trim().trim_start_matches("data:")).unwrap();
    let expected = json!({ "type": "write", "step": { "type": "reading" } });
    assert_eq!(news, expected);
}

#[tokio::test]
async fn serves_the_interface_under_the_policy_of_the_window() {
    let site = tempfile::tempdir().unwrap();
    fs::write(site.path().join("index.html"), "<title>Griddo</title>").unwrap();
    let options = Options {
        site: Some(site.path().to_owned()),
        ..Options::default()
    };
    let window = Path::new(env!("CARGO_MANIFEST_DIR"));
    let window = window.join("../../apps/desktop/src-tauri/tauri.conf.json");
    let window: Value = serde_json::from_slice(&fs::read(window).unwrap()).unwrap();

    let page = Request::get("/").body(Body::empty()).unwrap();
    let page = router(&options).unwrap().oneshot(page).await.unwrap();

    let policy = page.headers()[header::CONTENT_SECURITY_POLICY].clone();
    assert_eq!(page.status(), StatusCode::OK);
    assert_eq!(policy, window["app"]["security"]["csp"].as_str().unwrap());
    let page = page.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(page, "<title>Griddo</title>");
}

#[tokio::test]
async fn things_happen_to_the_contacts_when_asked() {
    let server = server();
    let enter = json!({
        "type": "enterContacts",
        "login": { "email": "lia@example.com", "password": "abcd-efgh-ijkl-mnop" },
        "keep": false,
    });
    let faults = |faults: Value| json!({ "delayMs": 0, "faults": faults });
    let happen = async |faults: Value| post(&server, "/api/main/contacts", &faults).await.0;

    let status = happen(faults(json!(["refusesPassword"]))).await;
    assert_eq!(status, StatusCode::OK);
    let (_, refused) = post(&server, "/api/main/call", &enter).await;
    assert_eq!(refused["code"], "account.wrongPassword");

    happen(faults(json!([]))).await;
    let contacts = ask(&server, "main", &enter).await;
    assert_eq!(contacts["account"], "lia@example.com");
}

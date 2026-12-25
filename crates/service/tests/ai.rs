//! Help from the AI of each person.

#![allow(clippy::unwrap_used)]

mod common;

use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use common::{Desk, app, demo_id, screens_of, service, without};
use griddo_ai::{AiSettings, ApiKey};
use griddo_core::{cleanup::LastUse, organize::Wishes};
use griddo_service::{AiView, Service, Settings, Vault, VaultError};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use tokio::sync::Notify;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

const KEY: &str = "sk-made-up";
const WAZE: &str = "com.waze.iphone";

/// The settings of someone who uses a compatible provider at this address.
fn settings_for(address: String) -> Settings {
    let provider = "other".to_owned();
    Settings {
        ai: AiSettings {
            models: BTreeMap::from([(provider.clone(), "model-1".to_owned())]),
            addresses: BTreeMap::from([(provider.clone(), address)]),
            provider,
            ..AiSettings::default()
        },
        ..Settings::default()
    }
}

fn answer(content: &Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "choices": [{
            "finish_reason": "stop",
            "message": { "role": "assistant", "content": content.to_string() },
        }],
        "usage": { "prompt_tokens": 100, "completion_tokens": 20 },
    }))
}

/// The usual provider, which is the first of the list.
const CLAUDE: &str = "anthropic";

async fn set_key(service: &Service, provider: &str, key: &str, keep: bool) -> AiView {
    let answer = service.set_ai_key(provider.into(), key.into(), keep);
    answer.await.unwrap()
}

async fn failed_key(service: &Service, provider: &str, key: &str) -> String {
    let answer = service.set_ai_key(provider.into(), key.into(), true);
    answer.await.unwrap_err().code
}

/// An open iPhone and a provider that always gives this answer.
async fn desk_with_ai(response: ResponseTemplate) -> (Desk, MockServer) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(header("authorization", format!("Bearer {KEY}")))
        .respond_with(response)
        .mount(&server)
        .await;
    let desk = Desk::new();
    let settings = settings_for(server.uri());
    desk.service.save_settings(settings).await.unwrap();
    set_key(&desk.service, "other", KEY, true).await;
    desk.connect().await;
    (desk, server)
}

#[tokio::test]
async fn a_key_goes_to_the_vault_and_never_comes_back() {
    let desk = Desk::new();

    let ai = desk.service.ai().await.unwrap();
    assert!(!ai.has_key && !ai.ready);
    let ai = set_key(&desk.service, CLAUDE, &format!(" {KEY}\n"), true).await;

    assert!(ai.has_key && ai.ready);
    assert!(!serde_json::to_string(&ai).unwrap().contains(KEY));
    assert_eq!(desk.vault.get(CLAUDE).unwrap(), ApiKey::new(KEY));
    assert!(desk.restarted().ai().await.unwrap().has_key);

    let ai = desk.service.forget_ai_key(CLAUDE.into()).await.unwrap();
    assert!(!ai.has_key);
    assert_eq!(desk.vault.get(CLAUDE).unwrap(), None);
}

#[tokio::test]
async fn a_key_can_last_only_until_the_app_closes() {
    let desk = Desk::new();

    set_key(&desk.service, CLAUDE, "sk-older", true).await;
    let ai = set_key(&desk.service, CLAUDE, KEY, false).await;

    assert!(ai.has_key && ai.can_keep_key);
    assert_eq!(desk.vault.get(CLAUDE).unwrap(), None);
    assert!(!desk.restarted().ai().await.unwrap().has_key);
}

/// Such as a Linux without a keyring.
#[derive(Debug)]
struct NoPasswordManager;

impl Vault for NoPasswordManager {
    fn get(&self, _: &str) -> Result<Option<ApiKey>, VaultError> {
        Err(VaultError::new("nobody answers"))
    }

    fn set(&self, _: &str, _: &ApiKey) -> Result<(), VaultError> {
        Err(VaultError::new("nobody answers"))
    }

    fn forget(&self, _: &str) -> Result<(), VaultError> {
        Err(VaultError::new("nobody answers"))
    }
}

#[tokio::test]
async fn without_a_password_manager_the_key_lasts_until_the_app_closes() {
    let desk = Desk::new();
    let iphone = [desk.iphone.clone()];
    let service = service(desk.folder.path(), Arc::new(NoPasswordManager), iphone);

    let ai = service.ai().await.unwrap();
    assert!(!ai.has_key && !ai.can_keep_key);
    let code = failed_key(&service, CLAUDE, KEY).await;
    assert_eq!(code, "vault.unavailable");
    let ai = set_key(&service, CLAUDE, KEY, false).await;

    assert!(ai.has_key && ai.ready);
}

#[tokio::test]
async fn an_ai_on_the_computer_needs_no_password_manager() {
    let server = MockServer::start().await;
    let models = json!({ "data": [{ "id": "model-1" }] });
    Mock::given(method("GET"))
        .and(path("/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(models))
        .mount(&server)
        .await;
    let desk = Desk::new();
    let iphone = [desk.iphone.clone()];
    let service = service(desk.folder.path(), Arc::new(NoPasswordManager), iphone);
    let mut settings = settings_for(server.uri());
    settings.ai.addresses = BTreeMap::from([("ollama".to_owned(), server.uri())]);
    settings.ai.provider = "ollama".into();
    service.save_settings(settings).await.unwrap();

    let models = service.ai_models().await.unwrap();

    assert_eq!(models[0].id, "model-1");
}

#[tokio::test]
async fn a_key_can_be_tested_before_it_takes_the_place_of_another() {
    let server = MockServer::start().await;
    let models = json!({ "data": [{ "id": "model-1" }] });
    Mock::given(method("GET"))
        .and(path("/models"))
        .and(header("authorization", "Bearer sk-newer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(models))
        .mount(&server)
        .await;
    let refusal = json!({ "error": { "code": "invalid_api_key", "message": "Wrong" } });
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401).set_body_json(refusal))
        .with_priority(9)
        .mount(&server)
        .await;
    let desk = Desk::new();
    let mut settings = settings_for(server.uri());
    settings.ai.provider = CLAUDE.into();
    desk.service.save_settings(settings).await.unwrap();
    set_key(&desk.service, "other", KEY, true).await;
    let name = format!("other@{}", server.uri());
    let test = async |key: &str| desk.service.test_ai_key("other".into(), key.into()).await;

    let code = async |key: &str| test(key).await.unwrap_err().code;
    assert_eq!(code(" ").await, "ai.noKey");
    assert_eq!(code("sk-wrong").await, "ai.wrongKey");
    let models = test("sk-newer").await.unwrap();

    assert_eq!(models[0].id, "model-1");
    assert_eq!(desk.vault.get(&name).unwrap(), ApiKey::new(KEY));
    assert_eq!(desk.service.ai().await.unwrap().provider, CLAUDE);
}

#[tokio::test]
async fn the_key_of_an_address_never_goes_to_another() {
    let model = json!({ "data": [{ "id": "model-1" }] });
    let mut servers = Vec::new();
    for _ in 0..2 {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(&model))
            .mount(&server)
            .await;
        servers.push(server);
    }
    let desk = Desk::new();
    let go_to = async |server: &MockServer| {
        let settings = settings_for(server.uri());
        desk.service.save_settings(settings).await.unwrap();
        desk.service.ai_models().await.unwrap();
        let requests = server.received_requests().await.unwrap();
        let key = requests.last().unwrap().headers.get("authorization");
        let has_key = desk.service.ai().await.unwrap().has_key;
        (has_key, key.map(|key| key.to_str().unwrap().to_owned()))
    };
    let bearer = Some(format!("Bearer {KEY}"));

    for keep in [true, false] {
        go_to(&servers[0]).await;
        set_key(&desk.service, "other", KEY, keep).await;
        assert_eq!(go_to(&servers[0]).await, (true, bearer.clone()));
        assert_eq!(go_to(&servers[1]).await, (false, None));
        // The key is still there for the address that it was given for, until it is forgotten there.
        assert_eq!(go_to(&servers[0]).await, (true, bearer.clone()));
        desk.service.forget_ai_key("other".into()).await.unwrap();
        assert_eq!(go_to(&servers[0]).await, (false, None));
    }
}

#[tokio::test]
async fn refuses_a_key_for_a_provider_that_does_not_exist() {
    let desk = Desk::new();

    let code = failed_key(&desk.service, "nobody", KEY).await;
    assert_eq!(code, "ai.unknownProvider");
    let code = failed_key(&desk.service, CLAUDE, " ").await;
    assert_eq!(code, "ai.noKey");
}

#[tokio::test]
async fn shows_all_that_will_be_sent_before_sending() {
    let desk = Desk::new();
    desk.connect().await;

    let wishes = Wishes::default();
    let words = "Trabalho com vendas".to_owned();
    let preview = desk.service.ai_preview(wishes, words).await.unwrap();

    assert_eq!(preview.provider.as_deref(), Some("Claude"));
    assert_eq!(preview.address, "https://api.anthropic.com");
    assert!(preview.text.contains("Waze") && preview.text.contains("Trabalho com vendas"));
    let everything = serde_json::to_string(&preview).unwrap();
    assert!(!everything.contains("SIMULATED-DEMO"));
    assert!(!everything.contains("iPhone de demonstração"));
    assert!(!everything.contains(WAZE));
}

#[tokio::test]
async fn a_suggestion_goes_to_the_draft_and_can_be_undone() {
    let reply = json!({ "dock": [], "screens": [], "summary": "Tudo em ordem." });
    let (desk, _server) = desk_with_ai(answer(&reply)).await;

    let suggestion = desk.service.ai_organize(Wishes::default(), String::new());
    let suggestion = suggestion.await.unwrap();

    assert_eq!(suggestion.summary, "Tudo em ordem.");
    assert_eq!(suggestion.tokens.input, 100);
    assert!(suggestion.forgotten.contains(&app(WAZE)));
    assert!(suggestion.draft.changed && suggestion.draft.can_undo);
    assert_eq!(desk.iphone.writes(), 0);
    let undone = desk.service.undo().await.unwrap();
    assert_eq!(screens_of(&undone.layout, WAZE), [0]);
}

#[tokio::test]
async fn an_app_can_leave_while_the_ai_thinks() {
    let reply = json!({ "dock": [], "screens": [], "summary": "" });
    let slow = answer(&reply).set_delay(Duration::from_millis(300));
    let (desk, _server) = desk_with_ai(slow).await;
    let flashlight = "com.example.lanternapro";

    let asking = desk.service.ai_organize(Wishes::default(), String::new());
    let leaving = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        desk.iphone.set_screens(without(&desk.iphone, flashlight));
        desk.service.refresh().await.unwrap()
    };
    let (suggestion, home) = tokio::join!(asking, leaving);

    let draft = suggestion.unwrap().draft;
    assert!(!home.draft.changed && draft.changed);
    assert!(desk.service.propose().await.is_ok());
    assert!(draft.layout.item_ids().all(|id| *id != app(flashlight)));
}

#[tokio::test]
async fn waiting_for_the_ai_can_be_given_up() {
    let slow = answer(&json!({})).set_delay(Duration::from_secs(60));
    let (desk, _server) = desk_with_ai(slow).await;
    let desk = Arc::new(desk);

    let asking = tokio::spawn({
        let desk = desk.clone();
        async move {
            let wishes = Wishes::default();
            desk.service.ai_organize(wishes, String::new()).await
        }
    });
    // Everything else goes on while the AI thinks.
    while !asking.is_finished() {
        desk.service.undo().await.unwrap();
        desk.service.ai_cancel().await.unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    assert_eq!(asking.await.unwrap().unwrap_err().code, "ai.cancelled");
}

/// A password manager that opens a window of its own, and only answers when the person closes it.
#[derive(Debug, Default)]
struct WaitsForThePerson {
    asked: Notify,
    answered: AtomicBool,
}

impl Vault for WaitsForThePerson {
    fn get(&self, _: &str) -> Result<Option<ApiKey>, VaultError> {
        self.asked.notify_one();
        while !self.answered.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(ApiKey::new(KEY))
    }

    fn set(&self, _: &str, _: &ApiKey) -> Result<(), VaultError> {
        Ok(())
    }

    fn forget(&self, _: &str) -> Result<(), VaultError> {
        Ok(())
    }
}

#[tokio::test]
async fn giving_up_works_while_the_password_manager_waits_for_the_person() {
    let server = MockServer::start().await;
    for name in ["organize", "read", "models"] {
        let desk = Desk::new();
        let vault = Arc::new(WaitsForThePerson::default());
        let iphone = [desk.iphone.clone()];
        let service = service(desk.folder.path(), vault.clone(), iphone);
        let settings = settings_for(server.uri());
        service.save_settings(settings).await.unwrap();
        service.connect(demo_id()).await.unwrap();

        let asking = async {
            let failure = match name {
                "organize" => {
                    let suggestion = service.ai_organize(Wishes::default(), String::new());
                    suggestion.await.err()
                }
                "read" => {
                    let picture = b"\x89PNG made up".to_vec();
                    service.ai_read_usage(vec![picture.into()]).await.err()
                }
                _ => service.ai_models().await.err(),
            };
            failure.map(|failure| failure.code)
        };
        let giving_up = async {
            vault.asked.notified().await;
            service.ai_cancel().await.unwrap();
            vault.answered.store(true, Ordering::SeqCst);
        };
        let (code, ()) = tokio::join!(asking, giving_up);

        assert_eq!(code.as_deref(), Some("ai.cancelled"), "{name}");
        assert!(server.received_requests().await.unwrap().is_empty());
    }
}

#[tokio::test]
async fn reads_pictures_and_leaves_the_decision_to_the_person() {
    let line = |name: &str, last_use: &str, date: &str| json!({ "number": 0, "name": name, "lastUse": last_use, "date": date });
    let reply = json!({ "apps": [line("Waze", "date", "2020-01-31"), line("Nada", "never", "")] });
    let (desk, _server) = desk_with_ai(answer(&reply)).await;

    let picture = b"\x89PNG made up".to_vec();
    let reading = desk.service.ai_read_usage(vec![picture.into()]);
    let reading = reading.await.unwrap();

    assert_eq!(reading.apps[0].bundle_id, WAZE);
    assert!(matches!(reading.apps[0].last_use, LastUse::On { .. }));
    assert_eq!(reading.unclear, ["Nada"]);
    let apps = desk.service.cleanup().await.unwrap();
    assert!(apps.iter().all(|app| app.last_use.is_none()));
}

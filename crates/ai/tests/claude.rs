//! Talking to Claude, with a pretend server.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use anthropic::types::beta::messages::BetaMessage;
use common::{assistant, nobody, patient_assistant, question};
use griddo_ai::AiError;
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

/// What the API tells about a model.
fn model(abilities: bool) -> Value {
    let ability = json!({ "supported": abilities });
    let fallbacks = if abilities { vec!["model-0"] } else { vec![] };
    json!({
        "type": "model",
        "id": "model-1",
        "display_name": "Model 1",
        "created_at": "2026-01-01T00:00:00Z",
        "lifecycle": "active",
        "deprecated_at": null,
        "retires_at": null,
        "line": null,
        "max_input_tokens": 1000,
        "max_tokens": 100,
        "allowed_fallback_models": fallbacks,
        "capabilities": {
            "batch": ability,
            "citations": ability,
            "code_execution": ability,
            "compaction": null,
            "context_management": {
                "supported": false,
                "clear_thinking_20251015": null,
                "clear_tool_uses_20250919": null,
                "compact_20260112": null,
            },
            "effort": {
                "supported": abilities,
                "low": ability,
                "medium": ability,
                "high": ability,
                "max": ability,
                "xhigh": null,
            },
            "image_input": ability,
            "pdf_input": ability,
            "structured_outputs": ability,
            "thinking": {
                "supported": false,
                "types": { "adaptive": ability, "enabled": ability },
            },
        },
    })
}

async fn answering(model: Value, status: u16, body: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models/model-1"))
        .and(header("authorization", "Bearer sk-1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(model))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(&server)
        .await;
    server
}

/// Body and beta headers of the question that reached the server.
async fn asked(server: &MockServer) -> (Value, String) {
    let requests = server.received_requests().await.unwrap();
    let request = requests.last().unwrap();
    let betas = request.headers.get_all("anthropic-beta").iter();
    let betas: Vec<&str> = betas.map(|value| value.to_str().unwrap()).collect();
    (request.body_json().unwrap(), betas.join(","))
}

fn reply(text: &str) -> Value {
    let mut message = BetaMessage::mock(text);
    message.usage.input_tokens = 7;
    message.usage.output_tokens = 3;
    json!(message)
}

#[tokio::test]
async fn uses_what_the_model_can_do() {
    let server = answering(model(true), 200, reply("{}")).await;

    let answer = assistant("anthropic", &server.uri()).ask(&question()).await;

    let answer = answer.unwrap();
    assert_eq!(answer.text, "{}");
    assert_eq!((answer.tokens.input, answer.tokens.output), (7, 3));
    let (body, betas) = asked(&server).await;
    assert!(betas.contains("server-side-fallback"), "{betas}");
    let image = json!({ "type": "base64", "media_type": "image/png", "data": "iVBORw==" });
    assert_eq!(
        body,
        json!({
            "model": "model-1",
            "max_tokens": 16_000,
            "system": "Do it.",
            "messages": [{ "role": "user", "content": [
                { "type": "image", "source": image },
                { "type": "text", "text": "Items" },
            ] }],
            "output_config": {
                "effort": "high",
                "format": { "type": "json_schema", "schema": { "type": "object" } },
            },
            "fallbacks": "default",
        })
    );
}

#[tokio::test]
async fn leaves_out_what_an_older_model_does_not_accept() {
    let server = answering(model(false), 200, reply("{}")).await;
    let assistant = assistant("anthropic", &server.uri());
    let mut question = question();

    let with_pictures = assistant.ask(&question).await;
    question.pictures.clear();
    let without = assistant.ask(&question).await;

    assert_eq!(with_pictures, Err(AiError::CannotSee));
    assert_eq!(without.unwrap().text, "{}");
    let (body, betas) = asked(&server).await;
    assert_eq!(betas, "");
    assert_eq!(body.get("fallbacks"), None);
    assert_eq!(body["output_config"].get("effort"), None);
    assert_eq!(body["output_config"].get("format"), None);
}

#[tokio::test]
async fn understands_why_there_is_no_answer() {
    let stopped = |reason: &str| {
        let mut message = reply("{");
        message["stop_reason"] = json!(reason);
        message
    };
    let error = |kind: &str, message: &str| {
        let error = json!({ "type": kind, "message": message });
        json!({ "type": "error", "error": error, "request_id": null })
    };
    let broke = error("invalid_request_error", "Your credit balance is too low");
    let outside_the_schema = stopped("schema_enforcement_failed");
    for (status, body, expected) in [
        (401, error("authentication_error", "x"), AiError::WrongKey),
        (403, error("permission_error", "x"), AiError::NotAllowed),
        (400, broke, AiError::NoCredit),
        (200, stopped("refusal"), AiError::Refused),
        (200, stopped("max_tokens"), AiError::TooLong),
        (200, outside_the_schema, AiError::BadAnswer),
    ] {
        let server = answering(model(true), status, body).await;
        let result = assistant("anthropic", &server.uri()).ask(&question()).await;
        assert_eq!(result, Err(expected));
    }
}

/// The library of Anthropic tries again on its own, and each try waits as long as the first.
#[tokio::test]
async fn waits_no_longer_than_the_person_chose() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(model(true)))
        .mount(&server)
        .await;
    let too_late = ResponseTemplate::new(200)
        .set_body_json(reply("{}"))
        .set_delay(Duration::from_secs(30));
    Mock::given(method("POST"))
        .respond_with(too_late)
        .mount(&server)
        .await;

    let assistant = patient_assistant("anthropic", &server.uri(), 1);
    let result = assistant.ask(&question()).await;

    assert_eq!(result, Err(AiError::TimedOut));
    let requests = server.received_requests().await.unwrap();
    let tries = requests.iter().filter(|one| one.method == "POST").count();
    assert!(tries <= 1, "it tried {tries} times");
}

#[tokio::test]
async fn lists_the_models() {
    let server = MockServer::start().await;
    let page = json!({
        "data": [model(true)],
        "has_more": false,
        "first_id": null,
        "last_id": null,
    });
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(page))
        .mount(&server)
        .await;

    let models = assistant("anthropic", &server.uri()).models().await;

    let models = models.unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!((&*models[0].id, &*models[0].name), ("model-1", "Model 1"));

    let silent = assistant("anthropic", &nobody()).models().await;
    assert_eq!(silent, Err(AiError::Unreachable));
}

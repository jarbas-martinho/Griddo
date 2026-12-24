//! Talking to a provider that speaks like OpenAI, with a pretend server.

#![allow(clippy::unwrap_used)]

mod common;

use common::{assistant, nobody, question};
use griddo_ai::AiError;
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{header, method, path},
};

fn reply(content: &str, finish: &str) -> Value {
    json!({
        "choices": [{
            "message": { "role": "assistant", "content": content },
            "finish_reason": finish,
        }],
        "usage": { "prompt_tokens": 7, "completion_tokens": 3 },
    })
}

async fn answering(status: u16, body: Value) -> MockServer {
    let server = MockServer::start().await;
    let response = ResponseTemplate::new(status).set_body_json(body);
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn sends_the_question_in_the_common_format() {
    let server = answering(200, reply("{\"a\": 1}", "stop")).await;

    let answer = assistant("other", &server.uri()).ask(&question()).await;

    let answer = answer.unwrap();
    assert_eq!(answer.text, "{\"a\": 1}");
    assert_eq!((answer.tokens.input, answer.tokens.output), (7, 3));
    let requests = server.received_requests().await.unwrap();
    let key = requests[0].headers.get("authorization").unwrap();
    assert_eq!(key, "Bearer sk-1");
    let image = json!({ "url": "data:image/png;base64,iVBORw==" });
    assert_eq!(
        requests[0].body_json::<Value>().unwrap(),
        json!({
            "model": "model-1",
            "messages": [
                { "role": "system", "content": "Do it." },
                { "role": "user", "content": [
                    { "type": "image_url", "image_url": image },
                    { "type": "text", "text": "Items" },
                ] },
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": "answer",
                    "strict": true,
                    "schema": { "type": "object" },
                },
            },
        })
    );
}

#[tokio::test]
async fn asks_again_when_the_provider_does_not_know_the_format() {
    let server = MockServer::start().await;
    let respond = |request: &Request| {
        let body: Value = request.body_json().unwrap();
        if body.get("response_format").is_some() {
            let error = json!({ "error": { "message": "unknown field response_format" } });
            return ResponseTemplate::new(400).set_body_json(error);
        }
        let system = body["messages"][0]["content"].as_str().unwrap();
        assert!(system.contains(r#"{"type":"object"}"#));
        ResponseTemplate::new(200).set_body_json(reply("{}", "stop"))
    };
    let mock = Mock::given(method("POST")).respond_with(respond);
    mock.mount(&server).await;

    let answer = assistant("other", &server.uri()).ask(&question()).await;

    assert_eq!(answer.unwrap().text, "{}");
}

#[tokio::test]
async fn lists_the_models() {
    let server = MockServer::start().await;
    let models = json!({ "data": [{ "id": "zeta" }, { "id": "b", "name": "Alfa" }] });
    Mock::given(method("GET"))
        .and(path("/models"))
        .and(header("authorization", "Bearer sk-1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(models))
        .mount(&server)
        .await;

    let models = assistant("other", &server.uri()).models().await.unwrap();

    let models: Vec<_> = models.iter().map(|m| (&*m.id, &*m.name)).collect();
    assert_eq!(models, [("b", "Alfa"), ("zeta", "zeta")]);
}

#[tokio::test]
async fn understands_the_errors_of_each_provider() {
    let refused = json!({ "choices": [{
        "message": { "content": null, "refusal": "No." },
        "finish_reason": "stop",
    }] });
    let error = |code: &str, text: &str| json!({ "error": { "code": code, "message": text } });
    let gemini = json!([{ "error": { "code": 400, "message": "API key not valid." } }]);
    for (status, body, expected) in [
        (401, error("invalid_api_key", "Wrong"), AiError::WrongKey),
        (400, gemini, AiError::WrongKey),
        (429, error("insufficient_quota", "Quota"), AiError::NoCredit),
        (402, json!({ "error": "no money" }), AiError::NoCredit),
        (429, error("rate_limit_exceeded", "Slow"), AiError::Busy),
        (404, error("model_not_found", "None"), AiError::UnknownModel),
        (
            404,
            error("", "No endpoints found that support image input"),
            AiError::CannotSee,
        ),
        (
            400,
            error("", "image_url is only supported by certain models."),
            AiError::CannotSee,
        ),
        (
            500,
            error("", "this model is missing data required for image input"),
            AiError::CannotSee,
        ),
        (400, error("context_length_exceeded", ""), AiError::TooLong),
        (500, json!({}), AiError::Failed("500".into())),
        (307, json!({}), AiError::Failed("307".into())),
        (200, reply("{", "length"), AiError::TooLong),
        (200, reply("", "content_filter"), AiError::Refused),
        (200, refused, AiError::Refused),
        (200, json!({ "choices": [] }), AiError::BadAnswer),
    ] {
        let server = answering(status, body).await;
        let result = assistant("other", &server.uri()).ask(&question()).await;
        assert_eq!(result, Err(expected));
    }
}

#[tokio::test]
async fn tells_a_wrong_address_from_a_silent_one() {
    let server = MockServer::start().await;
    let wrong = assistant("other", &server.uri()).models().await;
    assert_eq!(wrong, Err(AiError::BadAddress));

    let silent = assistant("other", &nobody()).models().await;
    assert_eq!(silent, Err(AiError::Unreachable));
}

//! Talking to a provider that speaks like OpenAI, with a pretend server.

#![allow(clippy::unwrap_used)]

mod common;

use common::{assistant, nobody, question};
use griddo_ai::{AiError, AiSettings, connect};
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
            "reasoning_effort": "high",
            "max_completion_tokens": 16000,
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

const NO_ROOM: &str = "This model's maximum context length is 8192 tokens. However, you requested \
    17000 tokens (1000 in the messages, 16000 in the completion).";
const NO_ROOM_IN_PARTS: &str = "This endpoint's maximum context length is 8192 tokens. However, you \
    requested about 17000 tokens (1000 of text input, 16000 in the output).";
const TOO_FAST: &str = "Request too large on tokens per minute (TPM): Limit 8000, Requested 17000.";

/// What goes with the question, and not every provider takes.
const EXTRAS: [&str; 3] = [
    "response_format",
    "reasoning_effort",
    "max_completion_tokens",
];

/// A server that refuses each of these fields in its own words, one at a time.
async fn refusing(refusals: &[(&'static str, u16, Value)]) -> MockServer {
    let server = MockServer::start().await;
    let refusals = refusals.to_vec();
    let respond = move |request: &Request| {
        let body: Value = request.body_json().unwrap();
        let refused = refusals
            .iter()
            .find(|(field, ..)| body.get(field).is_some());
        match refused {
            Some((_, status, error)) => ResponseTemplate::new(*status).set_body_json(error),
            None => ResponseTemplate::new(200).set_body_json(reply("{}", "stop")),
        }
    };
    let mock = Mock::given(method("POST")).respond_with(respond);
    mock.mount(&server).await;
    server
}

/// The extras that each request had.
async fn extras_of(server: &MockServer) -> Vec<Vec<&'static str>> {
    let requests = server.received_requests().await.unwrap();
    let bodies = requests.iter().map(|request| request.body_json().unwrap());
    bodies
        .map(|body: Value| {
            let sent = EXTRAS.into_iter();
            sent.filter(|field| body.get(field).is_some()).collect()
        })
        .collect()
}

/// Everything went the first time, and all but one the second.
async fn left_only(server: &MockServer, field: &str) {
    let others = EXTRAS.into_iter().filter(|extra| *extra != field);
    let expected = [EXTRAS.to_vec(), others.collect()];
    assert_eq!(extras_of(server).await, expected);
}

#[tokio::test]
async fn asks_again_without_what_the_provider_refuses() {
    let [format, effort, limit] = EXTRAS;
    for (field, status, words) in [
        (format, 400, "unknown field response_format"),
        (format, 400, "No response format `json_schema` here"),
        (effort, 400, "Unsupported value: 'reasoning_effort'"),
        (effort, 400, "Thinking is not supported by this model"),
        (effort, 400, r#"think value "medium" is not supported"#),
        (limit, 400, "Unrecognized: max_completion_tokens"),
        (limit, 400, "max_tokens is too large: 16000"),
        // The question fits. Only the room asked for the answer does not.
        (limit, 400, NO_ROOM),
        (limit, 400, NO_ROOM_IN_PARTS),
        (limit, 413, TOO_FAST),
    ] {
        let refusal = json!({ "error": { "message": words } });
        let server = refusing(&[(field, status, refusal)]).await;

        let answer = assistant("other", &server.uri()).ask(&question()).await;

        assert_eq!(answer.unwrap().text, "{}", "{words}");
        left_only(&server, field).await;
    }
}

/// The limit is how much the person accepts to pay for one answer.
#[tokio::test]
async fn keeps_the_limit_when_the_answer_reached_it() {
    for words in [
        "Could not finish the message because max_tokens or model output limit was reached.",
        "max_completion_tokens was reached before the end of the answer",
    ] {
        let server = answering(400, json!({ "error": { "message": words } })).await;

        let answer = assistant("other", &server.uri()).ask(&question()).await;

        assert_eq!(answer.unwrap_err(), AiError::TooLong, "{words}");
        assert_eq!(extras_of(&server).await.len(), 1, "{words}");
    }
}

#[tokio::test]
async fn finds_the_refused_field_in_a_list_of_places() {
    for field in EXTRAS {
        let place = json!({ "type": "extra_forbidden", "loc": ["body", field] });
        let server = refusing(&[(field, 422, json!({ "detail": [place] }))]).await;

        let answer = assistant("other", &server.uri()).ask(&question()).await;

        assert_eq!(answer.unwrap().text, "{}", "{field}");
        left_only(&server, field).await;
    }
}

#[tokio::test]
async fn gives_up_one_field_at_a_time() {
    let refusals = EXTRAS.map(|field| (field, 400, json!({ "error": format!("no {field}") })));
    let server = refusing(&refusals).await;

    let answer = assistant("other", &server.uri()).ask(&question()).await;

    assert_eq!(answer.unwrap().text, "{}");
    let expected = [&EXTRAS[..], &EXTRAS[1..], &EXTRAS[2..], &[]];
    assert_eq!(extras_of(&server).await, expected);
}

#[tokio::test]
async fn puts_the_format_in_the_instructions_when_the_provider_does_not_take_it() {
    let refusal = json!({ "error": "unknown field response_format" });
    let server = refusing(&[(EXTRAS[0], 400, refusal)]).await;

    let answer = assistant("other", &server.uri()).ask(&question()).await;

    assert!(answer.is_ok());
    let requests = server.received_requests().await.unwrap();
    let system = |request: &Request| {
        let body: Value = request.body_json().unwrap();
        body["messages"][0]["content"].as_str().unwrap().to_owned()
    };
    assert_eq!(system(&requests[0]), "Do it.");
    assert!(system(&requests[1]).contains(r#"{"type":"object"}"#));
}

#[tokio::test]
async fn does_not_ask_for_ever() {
    for (status, text, times) in [
        // It still complains about what did not go any more.
        (400, EXTRAS.join(" "), 2),
        // The reason is another one, whatever the words.
        (429, "Too many reasoning tokens".to_owned(), 1),
        (401, "No key for max_tokens".to_owned(), 1),
        (500, "The model stopped".to_owned(), 1),
    ] {
        let server = answering(status, json!({ "error": text })).await;

        let answer = assistant("other", &server.uri()).ask(&question()).await;

        assert!(answer.is_err());
        assert_eq!(extras_of(&server).await.len(), times, "{text}");
    }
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

#[tokio::test]
async fn a_question_about_people_asks_openrouter_for_who_keeps_nothing() {
    let server = answering(200, reply("{}", "stop")).await;
    let openrouter = assistant("openrouter", &server.uri());
    let mut question = question();

    openrouter.ask(&question).await.unwrap();
    question.is_about_people = true;
    openrouter.ask(&question).await.unwrap();

    let requests = server.received_requests().await.unwrap();
    let sent = |place: usize| requests[place].body_json::<Value>().unwrap()["provider"].clone();
    assert_eq!(sent(0), Value::Null);
    assert_eq!(sent(1), json!({ "zdr": true, "data_collection": "deny" }));
}

#[tokio::test]
async fn a_question_about_people_never_reaches_a_model_that_keeps_it() {
    let settings = AiSettings {
        provider: "ollama".to_owned(),
        models: [("ollama".to_owned(), "gpt-oss:120b-cloud".to_owned())].into(),
        addresses: [("ollama".to_owned(), nobody())].into(),
        ..AiSettings::default()
    };
    let mut question = question();
    question.is_about_people = true;

    let answer = connect(&settings, None).unwrap().ask(&question).await;

    assert_eq!(answer.unwrap_err(), AiError::KeepsData);
}

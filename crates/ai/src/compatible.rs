//! Every provider that speaks like OpenAI: ChatGPT, Gemini, OpenRouter, Ollama and many others.

use std::time::Duration;

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, RequestBuilder, redirect::Policy};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    assistant::{
        AiError, Answer, ApiKey, Assistant, ModelChoice, Picture, Question, Tokens, listing,
    },
    provider::needs_no_proxy,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug)]
pub(crate) struct Compatible {
    client: Client,
    address: String,
    key: Option<ApiKey>,
    model: Option<String>,
}

#[derive(Deserialize)]
struct Models {
    data: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    id: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Completion {
    choices: Vec<Choice>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
    refusal: Option<String>,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
}

impl Compatible {
    pub(crate) fn new(
        address: String,
        key: Option<ApiKey>,
        model: Option<String>,
        timeout: Duration,
    ) -> Result<Self, AiError> {
        // A redirect could take the names of the apps to a place that nobody chose.
        let mut client = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(timeout)
            .redirect(Policy::none());
        if needs_no_proxy(&address) {
            client = client.no_proxy();
        }
        Ok(Self {
            client: client.build().map_err(|_| AiError::BadAddress)?,
            address,
            key,
            model,
        })
    }

    async fn send<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, AiError> {
        let request = match &self.key {
            Some(key) => request.bearer_auth(key.reveal()),
            None => request,
        };
        let reply = request.send().await.map_err(|error| error_of(&error))?;
        let status = reply.status();
        let body = reply.text().await.map_err(|error| error_of(&error))?;
        if status.is_success() {
            serde_json::from_str(&body).map_err(|_| AiError::BadAnswer)
        } else {
            Err(AiError::from_status(status.as_u16(), &message_of(&body)))
        }
    }

    async fn complete(&self, body: &Value) -> Result<Completion, AiError> {
        let url = format!("{}/chat/completions", self.address);
        self.send(self.client.post(url).json(body)).await
    }
}

#[async_trait]
impl Assistant for Compatible {
    async fn ask(&self, question: &Question) -> Result<Answer, AiError> {
        let model = self.model.as_deref().ok_or(AiError::NoModel)?;
        let mut content: Vec<Value> = question.pictures.iter().map(picture).collect();
        content.push(json!({ "type": "text", "text": question.text }));
        let body = |instructions: &str| {
            json!({
                "model": model,
                "messages": [
                    { "role": "system", "content": instructions },
                    { "role": "user", "content": content },
                ],
            })
        };
        let mut strict = body(&question.instructions);
        strict["response_format"] = json!({
            "type": "json_schema",
            "json_schema": { "name": "answer", "strict": true, "schema": question.schema },
        });
        let completion = match self.complete(&strict).await {
            Err(AiError::Failed(message)) if message.contains("response_format") => {
                let instructions = format!(
                    "{}\nAnswer only with JSON that follows this schema:\n{}\n",
                    question.instructions, question.schema
                );
                self.complete(&body(&instructions)).await?
            }
            other => other?,
        };

        let choice = completion.choices.into_iter().next();
        let choice = choice.ok_or(AiError::BadAnswer)?;
        match choice.finish_reason.as_deref() {
            Some("length") => return Err(AiError::TooLong),
            Some("content_filter") => return Err(AiError::Refused),
            _ if choice.message.refusal.is_some() => return Err(AiError::Refused),
            _ => {}
        }
        let tokens = completion.usage.map(|usage| Tokens {
            input: usage.prompt_tokens,
            output: usage.completion_tokens,
        });
        Ok(Answer {
            text: choice.message.content.ok_or(AiError::BadAnswer)?,
            tokens: tokens.unwrap_or_default(),
        })
    }

    async fn models(&self) -> Result<Vec<ModelChoice>, AiError> {
        let url = format!("{}/models", self.address);
        let models = self.send::<Models>(self.client.get(url)).await;
        let models = models.map_err(listing)?;
        let models = models.data.into_iter();
        let models = models.map(|model| ModelChoice {
            name: model.name.unwrap_or_else(|| model.id.clone()),
            id: model.id,
        });
        let mut models: Vec<ModelChoice> = models.collect();
        models.sort_by_cached_key(|model| model.name.to_lowercase());
        Ok(models)
    }
}

fn picture(picture: &Picture) -> Value {
    let data = STANDARD.encode(&picture.bytes);
    let url = format!("data:{};base64,{data}", picture.media_type);
    json!({ "type": "image_url", "image_url": { "url": url } })
}

/// Finds the message in the formats that providers use for errors.
fn message_of(body: &str) -> String {
    let body: Value = match serde_json::from_str(body) {
        Ok(Value::Array(errors)) => errors.into_iter().next().unwrap_or_default(),
        Ok(value) => value,
        Err(_) => return String::new(),
    };
    let error = body.get("error").unwrap_or(&body);
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let message = text(error, "message").or_else(|| error.as_str().map(str::to_owned));
    let parts = [text(error, "code"), message];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    parts.join(" ")
}

fn error_of(error: &reqwest::Error) -> AiError {
    if error.is_timeout() {
        AiError::TimedOut
    } else {
        AiError::Unreachable
    }
}

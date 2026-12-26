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
    provider::{AiSettings, Effort, needs_no_proxy},
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug)]
pub(crate) struct Compatible {
    client: Client,
    address: String,
    key: Option<ApiKey>,
    model: Option<String>,
    /// What goes in a question about people, for nobody to keep it.
    promise: Option<Value>,
    effort: Effort,
    max_tokens: u32,
}

/// What goes with the question, and not every provider, or model, takes.
#[derive(Clone, Copy, Debug)]
enum Extra {
    /// The shape of the answer. Without it, the instructions tell the shape.
    Format,
    Effort,
    /// The room for the answer, with what the model thinks.
    Limit,
}

impl Extra {
    const ALL: [Self; 3] = [Self::Format, Self::Effort, Self::Limit];

    /// Whether a refusal is about it. Each provider has its own words, here in small letters.
    fn is_in(self, refusal: &str) -> bool {
        let clues: &[&str] = match self {
            Self::Format => &["response_format", "response format"],
            Self::Effort => &["reasoning", "thinking", "think value"],
            Self::Limit => &[
                "max_completion_tokens",
                "max_tokens",
                "completion tokens",
                "in the completion",
                "in the output",
                "tokens per minute",
            ],
        };
        clues.iter().any(|clue| refusal.contains(clue))
    }
}

/// How a provider says that the answer reached the limit, which it did take.
const REACHED: [&str; 2] = ["output limit was reached", "tokens was reached"];

/// A reply that is not an answer.
struct Refusal {
    error: AiError,
    /// All that the provider said, in small letters. It may name what it does not take only here.
    words: String,
}

impl From<AiError> for Refusal {
    fn from(error: AiError) -> Self {
        let words = String::new();
        Self { error, words }
    }
}

impl From<Refusal> for AiError {
    fn from(refusal: Refusal) -> Self {
        refusal.error
    }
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
        promise: Option<Value>,
        settings: &AiSettings,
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
            promise,
            effort: settings.effort,
            max_tokens: settings.max_output_tokens,
        })
    }

    async fn send<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, Refusal> {
        let request = match &self.key {
            Some(key) => request.bearer_auth(key.reveal()),
            None => request,
        };
        let reply = request.send().await.map_err(|error| error_of(&error))?;
        let status = reply.status();
        let body = reply.text().await.map_err(|error| error_of(&error))?;
        if status.is_success() {
            return serde_json::from_str(&body).map_err(|_| AiError::BadAnswer.into());
        }
        Err(Refusal {
            error: AiError::from_status(status.as_u16(), &message_of(&body)),
            words: body.to_lowercase(),
        })
    }

    /// Asks with all the extras, and again without the ones that the provider says no to.
    async fn complete(&self, model: &str, question: &Question) -> Result<Completion, AiError> {
        let url = format!("{}/chat/completions", self.address);
        let mut extras = Extra::ALL.to_vec();
        loop {
            let body = self.body(model, question, &extras);
            let refusal = match self.send(self.client.post(&url).json(&body)).await {
                Ok(completion) => return Ok(completion),
                Err(refusal) => refusal,
            };
            let sent = extras.len();
            if matches!(refusal.error, AiError::Failed(_) | AiError::TooLong) {
                if REACHED.iter().any(|words| refusal.words.contains(words)) {
                    return Err(AiError::TooLong);
                }
                extras.retain(|extra| !extra.is_in(&refusal.words));
            }
            if extras.len() == sent {
                return Err(refusal.into());
            }
        }
    }

    fn body(&self, model: &str, question: &Question, extras: &[Extra]) -> Value {
        let mut content: Vec<Value> = question.pictures.iter().map(picture).collect();
        content.push(json!({ "type": "text", "text": question.text }));
        let mut body = json!({
            "model": model,
            "messages": [
                { "role": "system", "content": question.instructions },
                { "role": "user", "content": content },
            ],
        });
        // Not an extra: a provider that does not take it does not get the question.
        if question.is_about_people {
            let promise = self.promise.iter().filter_map(Value::as_object).flatten();
            for (name, value) in promise {
                body[name] = value.clone();
            }
        }
        for extra in extras {
            match extra {
                Extra::Format => {
                    body["response_format"] = json!({
                        "type": "json_schema",
                        "json_schema": { "name": "answer", "strict": true, "schema": question.schema },
                    });
                }
                Extra::Effort => body["reasoning_effort"] = json!(self.effort),
                Extra::Limit => body["max_completion_tokens"] = json!(self.max_tokens),
            }
        }
        if body.get("response_format").is_none() {
            body["messages"][0]["content"] = json!(format!(
                "{}\nAnswer only with JSON that follows this schema:\n{}\n",
                question.instructions, question.schema
            ));
        }
        body
    }
}

#[async_trait]
impl Assistant for Compatible {
    async fn ask(&self, question: &Question) -> Result<Answer, AiError> {
        let model = self.model.as_deref().ok_or(AiError::NoModel)?;
        let completion = self.complete(model, question).await?;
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
        let models = models.map_err(|refusal| listing(refusal.into()))?;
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

//! An assistant that answers what the test wants, and the real ones talking to a pretend server.

#![allow(dead_code, clippy::unwrap_used)]

use std::sync::Mutex;

use async_trait::async_trait;
use griddo_ai::{
    AiError, AiSettings, Answer, ApiKey, Assistant, Effort, ModelChoice, Picture, Question, Tokens,
    connect,
};
use serde_json::{Value, json};

#[derive(Debug)]
pub struct Scripted {
    answer: Result<String, AiError>,
    asked: Mutex<Option<Question>>,
}

impl Scripted {
    pub fn new(answer: &Value) -> Self {
        Self::saying(answer.to_string())
    }

    pub fn saying(answer: impl Into<String>) -> Self {
        Self {
            answer: Ok(answer.into()),
            asked: Mutex::default(),
        }
    }

    pub fn failing(error: AiError) -> Self {
        Self {
            answer: Err(error),
            asked: Mutex::default(),
        }
    }

    pub fn question(&self) -> Question {
        self.asked.lock().unwrap().clone().unwrap()
    }
}

#[async_trait]
impl Assistant for Scripted {
    async fn ask(&self, question: &Question) -> Result<Answer, AiError> {
        *self.asked.lock().unwrap() = Some(question.clone());
        let text = self.answer.clone()?;
        let tokens = Tokens {
            input: 100,
            output: 20,
        };
        Ok(Answer { text, tokens })
    }

    async fn models(&self) -> Result<Vec<ModelChoice>, AiError> {
        Ok(Vec::new())
    }
}

/// The assistant of a provider that answers at another address.
pub fn assistant(provider: &str, address: &str) -> Box<dyn Assistant> {
    let usual = AiSettings::default().timeout_seconds;
    patient_assistant(provider, address, usual)
}

pub fn patient_assistant(provider: &str, address: &str, seconds: u32) -> Box<dyn Assistant> {
    let settings = AiSettings {
        provider: provider.to_owned(),
        models: [(provider.to_owned(), "model-1".to_owned())].into(),
        addresses: [(provider.to_owned(), address.to_owned())].into(),
        effort: Effort::High,
        timeout_seconds: seconds,
        ..AiSettings::default()
    };
    connect(&settings, ApiKey::new("sk-1").as_ref()).unwrap()
}

/// An address where nobody answers.
pub fn nobody() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

pub fn question() -> Question {
    Question {
        instructions: "Do it.".to_owned(),
        text: "Items".to_owned(),
        pictures: vec![Picture::new(b"\x89PNG".to_vec()).unwrap()],
        schema: json!({ "type": "object" }),
        is_about_people: false,
    }
}

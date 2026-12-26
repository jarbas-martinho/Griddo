//! What Griddo needs from any AI.

use std::fmt;

use async_trait::async_trait;
use griddo_core::names::end_of_identifier;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use thiserror::Error;

/// The key that a person got from an AI company. It opens their account, so it never shows up in
/// a log and never goes back to the interface.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Takes off the spaces that come along when a key is pasted.
    pub fn new(key: &str) -> Option<Self> {
        let key = key.trim();
        (!key.is_empty()).then(|| Self(key.to_owned()))
    }

    /// The key itself, to be sent to the company or saved in the vault of the system.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ApiKey(…)")
    }
}

/// A picture in one of the formats that every AI reads.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub(crate) media_type: &'static str,
    pub(crate) bytes: Vec<u8>,
}

impl Picture {
    /// Accepts PNG, JPEG and WebP, by their content.
    pub fn new(bytes: Vec<u8>) -> Result<Self, AiError> {
        let media_type = if bytes.starts_with(b"\x89PNG") {
            "image/png"
        } else if bytes.starts_with(b"\xFF\xD8\xFF") {
            "image/jpeg"
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "image/webp"
        } else {
            return Err(AiError::PictureFormat);
        };
        Ok(Self { media_type, bytes })
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let size = self.bytes.len();
        write!(formatter, "Picture({}, {size} bytes)", self.media_type)
    }
}

/// Everything that is sent to the AI in one go. The person can read it before it leaves.
#[derive(Clone, Debug)]
pub struct Question {
    /// How to do the job. It is the same for everyone.
    pub instructions: String,
    /// What the AI needs to know about this iPhone.
    pub text: String,
    pub pictures: Vec<Picture>,
    /// Format of the answer, as a JSON schema.
    pub schema: Value,
    /// Whether it has the data of people who were not asked. It only goes where nobody keeps it.
    pub is_about_people: bool,
}

/// How much was read and written, which is what the companies charge for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The text of the answer, which should be JSON.
    pub text: String,
    pub tokens: Tokens,
}

impl Answer {
    /// Reads the JSON, ignoring what some models write around it.
    pub(crate) fn read<T: DeserializeOwned>(&self) -> Result<T, AiError> {
        let start = self.text.find('{').ok_or(AiError::BadAnswer)?;
        let end = self.text.rfind('}').ok_or(AiError::BadAnswer)?;
        let json = self.text.get(start..=end).ok_or(AiError::BadAnswer)?;
        serde_json::from_str(json).map_err(|_| AiError::BadAnswer)
    }
}

/// A model that the key gives access to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ModelChoice {
    pub id: String,
    pub name: String,
}

/// An AI ready to answer.
#[async_trait]
pub trait Assistant: fmt::Debug + Send + Sync {
    async fn ask(&self, question: &Question) -> Result<Answer, AiError>;

    /// Models that the person can choose. It costs nothing, so it also tells if the key works.
    async fn models(&self) -> Result<Vec<ModelChoice>, AiError>;
}

/// When a list of models is not found, what is wrong is the address.
pub(crate) fn listing(error: AiError) -> AiError {
    match error {
        AiError::UnknownModel => AiError::BadAddress,
        error => error,
    }
}

/// What can go wrong with an AI. The interface shows its own text, picked by [`AiError::code`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AiError {
    #[error("there is no such provider: {0}")]
    UnknownProvider(String),
    #[error("the address of the provider is not valid")]
    BadAddress,
    /// Without encryption, anyone on the way could read the key.
    #[error("the address of the provider does not use https")]
    InsecureAddress,
    #[error("no key was given")]
    NoKey,
    #[error("no model was chosen")]
    NoModel,
    #[error("the model keeps what it receives, and the question is about people")]
    KeepsData,
    #[error("the picture is not PNG, JPEG or WebP")]
    PictureFormat,
    #[error("the key was not accepted")]
    WrongKey,
    #[error("the key has no permission for this")]
    NotAllowed,
    #[error("the account has no credit left")]
    NoCredit,
    #[error("the model does not exist or is not available for this key")]
    UnknownModel,
    #[error("the model does not read pictures")]
    CannotSee,
    #[error("the provider is too busy")]
    Busy,
    #[error("the provider could not be reached")]
    Unreachable,
    #[error("the provider took too long")]
    TimedOut,
    #[error("the model refused to answer")]
    Refused,
    #[error("the question or the answer is too long for the model")]
    TooLong,
    #[error("the answer did not have the expected format")]
    BadAnswer,
    #[error("the provider reported an error: {0}")]
    Failed(String),
}

impl AiError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownProvider(_) => "ai.unknownProvider",
            Self::BadAddress => "ai.badAddress",
            Self::InsecureAddress => "ai.insecureAddress",
            Self::NoKey => "ai.noKey",
            Self::NoModel => "ai.noModel",
            Self::KeepsData => "ai.keepsData",
            Self::PictureFormat => "ai.pictureFormat",
            Self::WrongKey => "ai.wrongKey",
            Self::NotAllowed => "ai.notAllowed",
            Self::NoCredit => "ai.noCredit",
            Self::UnknownModel => "ai.unknownModel",
            Self::CannotSee => "ai.cannotSee",
            Self::Busy => "ai.busy",
            Self::Unreachable => "ai.unreachable",
            Self::TimedOut => "ai.timedOut",
            Self::Refused => "ai.refused",
            Self::TooLong => "ai.tooLong",
            Self::BadAnswer => "ai.badAnswer",
            Self::Failed(_) => "ai.failed",
        }
    }

    /// Reads the status and the message that the companies use for the same problems.
    pub(crate) fn from_status(status: u16, message: &str) -> Self {
        let says = |words: &[&str]| {
            let message = message.to_lowercase();
            words.iter().any(|word| message.contains(word))
        };
        match status {
            401 => Self::WrongKey,
            _ if says(&["api key not valid", "invalid api key", "incorrect api key"]) => {
                Self::WrongKey
            }
            402 => Self::NoCredit,
            _ if says(&["credit balance", "insufficient_quota"]) => Self::NoCredit,
            403 => Self::NotAllowed,
            _ if says(&["image input", "image_url is only supported"]) => Self::CannotSee,
            404 => Self::UnknownModel,
            408 | 504 => Self::TimedOut,
            413 => Self::TooLong,
            _ if says(&["context_length", "context length", "prompt is too long"]) => Self::TooLong,
            429 | 502 | 503 | 529 => Self::Busy,
            _ => {
                let short: String = message.chars().take(200).collect();
                Self::Failed(format!("{status} {short}").trim_end().to_owned())
            }
        }
    }
}

/// A name as it goes to the AI, in a table. An app that came without one is called by its
/// identifier, which can tell whose the app is, so only the end of it goes.
pub(crate) fn name_to_send(name: &str, bundle_ids: &[String]) -> String {
    let whole = name.to_owned();
    let name = bundle_ids.iter().fold(whole, |name, bundle_id| {
        name.replace(bundle_id.as_str(), end_of_identifier(bundle_id))
    });
    in_a_table(&name)
}

/// A text that takes one cell of a table, whatever it has.
pub(crate) fn in_a_table(text: &str) -> String {
    text.replace(['\n', '|'], " ")
}

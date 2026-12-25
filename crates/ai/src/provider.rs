//! The companies and programs that offer an AI, and how to reach each one.

use std::{collections::BTreeMap, sync::LazyLock, time::Duration};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::time::timeout;
use url::{Host, Url};

use crate::{
    assistant::{AiError, Answer, ApiKey, Assistant, ModelChoice, Question},
    claude::Claude,
    compatible::Compatible,
};

/// The language that a provider speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Protocol {
    /// Messages API of Anthropic.
    Anthropic,
    /// Chat completions of OpenAI, which most of the others copied.
    OpenAi,
}

/// A choice in the settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Provider {
    pub id: String,
    /// `None` for the provider that the person describes.
    pub name: Option<String>,
    pub company: Option<String>,
    pub protocol: Protocol,
    /// Where it answers. The person can change it in the settings.
    pub address: String,
    /// Page where a key is created.
    pub key_page: Option<String>,
    pub needs_key: bool,
    /// Model to start with. Without one, the person picks from the list.
    #[serde(default)]
    pub model: Option<String>,
}

#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
static PROVIDERS: LazyLock<Vec<Provider>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/providers.json")).expect("valid providers")
});

pub fn providers() -> &'static [Provider] {
    &PROVIDERS
}

pub fn provider(id: &str) -> Result<&'static Provider, AiError> {
    let mut providers = PROVIDERS.iter();
    providers
        .find(|provider| provider.id == id)
        .ok_or_else(|| AiError::UnknownProvider(id.to_owned()))
}

/// How much a model thinks before it answers. More takes longer and costs more.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
}

/// Choices of the person about the AI. The keys are not here: they stay in the vault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AiSettings {
    /// Id of the provider in use.
    pub provider: String,
    /// Chosen model of each provider.
    pub models: BTreeMap<String, String>,
    /// Address of each provider that is not at the usual one.
    pub addresses: BTreeMap<String, String>,
    pub effort: Effort,
    pub max_output_tokens: u32,
    pub timeout_seconds: u32,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: PROVIDERS[0].id.clone(),
            models: BTreeMap::new(),
            addresses: BTreeMap::new(),
            effort: Effort::default(),
            max_output_tokens: 16_000,
            timeout_seconds: 300,
        }
    }
}

impl AiSettings {
    /// The model in use, if there is one already.
    pub fn model<'a>(&'a self, provider: &'a Provider) -> Option<&'a str> {
        let chosen = self.models.get(&provider.id).or(provider.model.as_ref());
        chosen
            .map(|model| model.trim())
            .filter(|model| !model.is_empty())
    }

    /// The name of the key of a provider in the vault.
    ///
    /// A key is only good for the place that it was given for, so an address of the person has a
    /// name of its own.
    pub fn key_name(&self, provider: &Provider) -> String {
        let place = |address: &str| {
            let url = Url::parse(address).ok()?;
            Some(url.origin().ascii_serialization())
        };
        let usual = place(&provider.address);
        let now = self.address(provider).ok();
        match now.and_then(|address| place(&address)) {
            Some(now) if Some(&now) != usual.as_ref() => format!("{}@{now}", provider.id),
            _ => provider.id.clone(),
        }
    }

    /// Where the provider answers, without a slash at the end.
    pub fn address(&self, provider: &Provider) -> Result<String, AiError> {
        let own = self.addresses.get(&provider.id);
        let own = own.filter(|address| !address.trim().is_empty());
        let address = own.unwrap_or(&provider.address).trim();
        let address = address.trim_end_matches('/');
        let url = Url::parse(address).map_err(|_| AiError::BadAddress)?;
        match (url.scheme(), url.host()) {
            ("https", Some(_)) => Ok(address.to_owned()),
            ("http", Some(host)) if is_nearby(&host) => Ok(address.to_owned()),
            ("http", Some(_)) => Err(AiError::InsecureAddress),
            _ => Err(AiError::BadAddress),
        }
    }
}

/// Whether requests go straight to the address, whatever the proxy of the system. What is for this
/// computer or for the house may have no encryption, and the person was told that it stays there.
pub(crate) fn needs_no_proxy(address: &str) -> bool {
    let url = Url::parse(address);
    url.is_ok_and(|url| url.host().is_some_and(|host| is_nearby(&host)))
}

/// Whether the address is this computer or one in the same house.
fn is_nearby(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => *name == "localhost" || name.ends_with(".local"),
        Host::Ipv4(address) => address.is_loopback() || address.is_private(),
        Host::Ipv6(address) => address.is_loopback() || address.is_unique_local(),
    }
}

/// Prepares the AI chosen in the settings. Nothing is sent yet.
pub fn connect(settings: &AiSettings, key: Option<&ApiKey>) -> Result<Box<dyn Assistant>, AiError> {
    let provider = provider(&settings.provider)?;
    let address = settings.address(provider)?;
    if provider.needs_key && key.is_none() {
        return Err(AiError::NoKey);
    }
    let model = settings.model(provider).map(str::to_owned);
    let limit = Duration::from_secs(settings.timeout_seconds.into());
    let assistant: Box<dyn Assistant> = match provider.protocol {
        Protocol::Anthropic => {
            let key = key.ok_or(AiError::NoKey)?;
            let client = Claude::client(key, &address, limit)?;
            Box::new(Claude::new(client, model, settings))
        }
        Protocol::OpenAi => {
            let key = key.cloned();
            Box::new(Compatible::new(address, key, model, settings, limit)?)
        }
    };
    Ok(Box::new(Patient { assistant, limit }))
}

/// Waits as long as the person chose, however many requests an answer takes. Both protocols may
/// ask more than once, and the limit of the connection starts again each time.
#[derive(Debug)]
struct Patient {
    assistant: Box<dyn Assistant>,
    limit: Duration,
}

#[async_trait]
impl Assistant for Patient {
    async fn ask(&self, question: &Question) -> Result<Answer, AiError> {
        let answer = timeout(self.limit, self.assistant.ask(question)).await;
        answer.unwrap_or(Err(AiError::TimedOut))
    }

    async fn models(&self) -> Result<Vec<ModelChoice>, AiError> {
        let models = timeout(self.limit, self.assistant.models()).await;
        models.unwrap_or(Err(AiError::TimedOut))
    }
}

//! Claude, through the official library of Anthropic.

use std::time::Duration;

use anthropic::{
    CallError, Client,
    types::beta::{
        messages::{
            BetaBase64ImageSourceMediaType, BetaContentBlockParam, BetaEffortLevel,
            BetaFallbacksParam, BetaImageBlockParam, BetaJsonOutputFormat, BetaMessageParam,
            BetaOutputConfig, BetaStopReason, MessageCreateParams,
        },
        models::ModelListParams,
    },
};
use async_trait::async_trait;

use crate::{
    assistant::{
        AiError, Answer, ApiKey, Assistant, ModelChoice, Picture, Question, Tokens, listing,
    },
    provider::{AiSettings, Effort, needs_no_proxy},
};

/// Lets the API pick another model when the chosen one declines a harmless question.
const FALLBACK: &str = "server-side-fallback-2026-07-01";

#[derive(Debug)]
pub(crate) struct Claude {
    client: Client,
    model: Option<String>,
    effort: Effort,
    max_tokens: u32,
}

impl Claude {
    pub(crate) fn client(
        key: &ApiKey,
        address: &str,
        timeout: Duration,
    ) -> Result<Client, AiError> {
        // A redirect could take the names of the apps to a place that nobody chose.
        let mut client = Client::builder()
            .api_key(key.reveal())
            .base_url(address)
            .timeout(timeout)
            .max_redirects(0);
        if needs_no_proxy(address) {
            client = client.no_proxy();
        }
        client.build().map_err(|_| AiError::BadAddress)
    }

    pub(crate) fn new(client: Client, model: Option<String>, settings: &AiSettings) -> Self {
        Self {
            client,
            model,
            effort: settings.effort,
            max_tokens: settings.max_output_tokens,
        }
    }
}

#[async_trait]
impl Assistant for Claude {
    async fn ask(&self, question: &Question) -> Result<Answer, AiError> {
        let model = self.model.as_deref().ok_or(AiError::NoModel)?;
        // Each model accepts different options, and the API says which.
        let info = self.client.beta().models().retrieve(model).await;
        let info = info.map_err(error_of)?;
        let abilities = info.capabilities.as_ref();
        if !question.pictures.is_empty()
            && abilities.is_some_and(|abilities| !abilities.image_input.supported)
        {
            return Err(AiError::CannotSee);
        }
        let mut output = BetaOutputConfig::new();
        if abilities.is_none_or(|abilities| abilities.structured_outputs.supported) {
            output = output.format(BetaJsonOutputFormat::new(question.schema.clone()));
        }
        if abilities.is_some_and(|abilities| abilities.effort.supported) {
            output = output.effort(match self.effort {
                Effort::Low => BetaEffortLevel::Low,
                Effort::Medium => BetaEffortLevel::Medium,
                Effort::High => BetaEffortLevel::High,
            });
        }

        let mut content: Vec<BetaContentBlockParam> =
            question.pictures.iter().map(picture).collect();
        content.push(BetaContentBlockParam::text(&question.text));
        let message = BetaMessageParam::user(content);
        let mut params = MessageCreateParams::new(model, [message], self.max_tokens.into())
            .system(question.instructions.as_str())
            .output_config(output);
        let fallbacks = info.allowed_fallback_models.as_ref();
        if fallbacks.is_some_and(|models| !models.is_empty()) {
            params = params
                .add_beta(FALLBACK)
                .fallbacks(BetaFallbacksParam::Default);
        }

        let reply = self.client.beta().messages().create(params).await;
        let reply = reply.map_err(error_of)?;
        match reply.stop_reason {
            Some(BetaStopReason::Refusal) => return Err(AiError::Refused),
            Some(BetaStopReason::MaxTokens | BetaStopReason::ModelContextWindowExceeded) => {
                return Err(AiError::TooLong);
            }
            Some(BetaStopReason::SchemaEnforcementFailed) => return Err(AiError::BadAnswer),
            _ => {}
        }
        let count = |tokens: i64| u64::try_from(tokens).unwrap_or_default();
        Ok(Answer {
            text: reply.text(),
            tokens: Tokens {
                input: count(reply.usage.input_tokens),
                output: count(reply.usage.output_tokens),
            },
        })
    }

    async fn models(&self) -> Result<Vec<ModelChoice>, AiError> {
        let list = ModelListParams::new().limit(1000);
        let page = self.client.beta().models().list(list).await;
        let page = page.map_err(|error| listing(error_of(error)))?;
        let models = page.data.iter().map(|model| ModelChoice {
            id: model.id.clone(),
            name: model.display_name.clone(),
        });
        Ok(models.collect())
    }
}

fn picture(picture: &Picture) -> BetaContentBlockParam {
    let media_type = match picture.media_type {
        "image/jpeg" => BetaBase64ImageSourceMediaType::Jpeg,
        "image/webp" => BetaBase64ImageSourceMediaType::WebP,
        _ => BetaBase64ImageSourceMediaType::Png,
    };
    BetaImageBlockParam::from_bytes(&picture.bytes, media_type).into()
}

fn error_of(error: CallError) -> AiError {
    match error {
        CallError::Api(error) => {
            let message = error.message().unwrap_or_default();
            AiError::from_status(error.status().as_u16(), message)
        }
        CallError::Timeout(_) => AiError::TimedOut,
        CallError::Connection(_) => AiError::Unreachable,
        CallError::Decode(_) => AiError::BadAnswer,
        error => AiError::Failed(error.to_string()),
    }
}

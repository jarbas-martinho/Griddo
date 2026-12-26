//! The AI of each person. It only suggests: what it says goes to the draft or to the screen.

use griddo_ai::{
    AiError, AiSettings, ApiKey, Assistant, ModelChoice, PersonName, Picture, Request,
    UsageReading, companies_question, find_companies, organize_question,
};
use griddo_contacts::Fields;
use griddo_core::organize::Wishes;

use crate::{
    contact_view::{CompanyAnswer, CompanyQuestion},
    failure::{Failure, ServiceError},
    file::FileContent,
    service::{Service, now},
    vault::{Vault, VaultError},
    view::{AiPreview, AiSuggestion, AiView},
};

impl Service {
    /// The AI in use and what is left to set up. Keys never come back from here.
    pub async fn ai(&self) -> Result<AiView, Failure> {
        let settings = self.chosen().ai;
        let provider = griddo_ai::provider(&settings.provider)?;
        let key = self.key_of(settings.key_name(provider)).await;
        let has_key = matches!(key, Ok(Some(_)));
        let model = settings.model(provider).map(str::to_owned);
        let has_address = settings.address(provider).is_ok();
        Ok(AiView {
            providers: griddo_ai::providers().to_vec(),
            provider: provider.id.clone(),
            ready: model.is_some() && has_address && (has_key || !provider.needs_key),
            model,
            has_key,
            can_keep_key: key.is_ok(),
        })
    }

    /// Takes a key, which is only good for the address that the provider has now. When it is not
    /// to be kept, it lasts until the program closes and any other that was kept is forgotten.
    pub async fn set_ai_key(
        &self,
        provider: String,
        key: String,
        keep: bool,
    ) -> Result<AiView, Failure> {
        let name = self.key_name(&provider)?;
        let key = ApiKey::new(&key).ok_or(AiError::NoKey)?;
        if keep {
            let kept = name.clone();
            self.ask_vault(move |vault| vault.set(&kept, &key)).await?;
            self.passing_keys.forget(&name)?;
        } else {
            self.passing_keys.set(&name, &key)?;
            // Without a password manager there is nothing kept to forget.
            drop(self.ask_vault(move |vault| vault.forget(&name)).await);
        }
        self.ai().await
    }

    pub async fn forget_ai_key(&self, provider: String) -> Result<AiView, Failure> {
        let name = self.key_name(&provider)?;
        self.passing_keys.forget(&name)?;
        self.ask_vault(move |vault| vault.forget(&name)).await?;
        self.ai().await
    }

    /// Asks the provider about a key and gives the models that it opens. The key is not kept, and
    /// the one in use stays.
    pub async fn test_ai_key(
        &self,
        provider: String,
        key: String,
    ) -> Result<Vec<ModelChoice>, Failure> {
        let key = ApiKey::new(&key).ok_or(AiError::NoKey)?;
        let settings = AiSettings {
            provider,
            ..self.chosen().ai
        };
        let assistant = griddo_ai::connect(&settings, Some(&key))?;
        self.unless_given_up(async { Ok(assistant.models().await?) })
            .await
    }

    /// The models that the key gives access to.
    pub async fn ai_models(&self) -> Result<Vec<ModelChoice>, Failure> {
        self.unless_given_up(async { Ok(self.assistant(&self.chosen().ai).await?.models().await?) })
            .await
    }

    /// Everything that [`Service::ai_organize`] would send. Nothing is sent, so no key is needed.
    pub async fn ai_preview(&self, wishes: Wishes, words: String) -> Result<AiPreview, Failure> {
        let chosen = self.chosen();
        let settings = chosen.ai;
        let provider = griddo_ai::provider(&settings.provider)?;
        let work = self.work().await?;
        let question = organize_question(&Request {
            snapshot: work.draft.snapshot(),
            layout: work.draft.layout(),
            apps: &work.apps,
            grid: work.draft.grid(),
            wishes: &wishes,
            options: chosen.organize,
            words: &words,
            language: self.language(),
        });
        Ok(AiPreview {
            provider: provider.name.clone(),
            address: settings.address(provider)?,
            model: settings.model(provider).map(str::to_owned),
            instructions: question.instructions,
            text: question.text,
        })
    }

    /// Asks the AI for a layout, which becomes one more step of the draft.
    pub async fn ai_organize(
        &self,
        wishes: Wishes,
        words: String,
    ) -> Result<AiSuggestion, Failure> {
        self.unless_given_up(self.organize_with_ai(wishes, words))
            .await
    }

    async fn organize_with_ai(
        &self,
        wishes: Wishes,
        words: String,
    ) -> Result<AiSuggestion, Failure> {
        let assistant = self.assistant(&self.chosen().ai).await?;
        // The answer may take minutes, and the rest of the program does not wait for it.
        let work = self.work().await?;
        let (device, draft) = (work.device.id.clone(), work.draft.clone());
        let apps = work.apps.clone();
        drop(work);
        let request = Request {
            snapshot: draft.snapshot(),
            layout: draft.layout(),
            apps: &apps,
            grid: draft.grid(),
            wishes: &wishes,
            options: self.chosen().organize,
            words: &words,
            language: self.language(),
        };
        let suggestion = griddo_ai::organize(&*assistant, &request).await?;

        let mut work = self.work().await?;
        if work.device.id != device {
            return Err(ServiceError::Cancelled.into());
        }
        let read = draft.snapshot();
        let layout = &suggestion.layout;
        let carried = work.carry(layout, read, read.layout(), self.folder_name())?;
        work.draft.replace(&carried.layout)?;
        Ok(AiSuggestion {
            draft: work.after_a_change(),
            summary: suggestion.summary,
            forgotten: suggestion.forgotten,
            tokens: suggestion.tokens,
        })
    }

    /// Asks the AI to read pictures of the storage screen. The person checks what it read
    /// before anything uses it.
    pub async fn ai_read_usage(&self, files: Vec<FileContent>) -> Result<UsageReading, Failure> {
        let pictures = files
            .into_iter()
            .map(|file| Picture::new(file.into_bytes()))
            .collect::<Result<_, _>>()?;
        self.unless_given_up(async {
            let assistant = self.assistant(&self.chosen().ai).await?;
            let apps = self.work().await?.apps.clone();
            let today = now().date();
            Ok(griddo_ai::read_usage(&*assistant, pictures, &apps, today).await?)
        })
        .await
    }

    /// The models that may get a question about people.
    pub async fn models_for_people(&self) -> Result<Vec<ModelChoice>, Failure> {
        let provider = griddo_ai::provider(&self.chosen().ai.provider)?;
        let mut models = self.ai_models().await?;
        models.retain(|model| provider.is_for_people(&model.id));
        Ok(models)
    }

    /// Everything that [`Service::ask_companies`] would send. Nothing is sent.
    pub async fn company_question(&self) -> Result<CompanyQuestion, Failure> {
        let settings = self.chosen().ai.about_people()?;
        let provider = griddo_ai::provider(&settings.provider)?;
        let people = names_of(self.agenda().await?.for_ai());
        let names: Vec<PersonName> = people.into_iter().map(|(_, name)| name).collect();
        let question = companies_question(&names);
        Ok(CompanyQuestion {
            provider: provider.name.clone(),
            address: settings.address(provider)?,
            model: settings.model(provider).map(str::to_owned),
            instructions: question.instructions,
            text: question.text,
            names: names.iter().map(PersonName::line).collect(),
        })
    }

    /// Asks the AI for companies in the names of the contacts. Each one becomes a suggestion that
    /// starts without the yes of the person.
    pub async fn ask_companies(&self) -> Result<CompanyAnswer, Failure> {
        self.unless_given_up(async {
            let assistant = self.assistant(&self.chosen().ai.about_people()?).await?;
            // The answer may take minutes, and the rest of the program does not wait for it.
            let agenda = self.agenda().await?;
            let owner = agenda.account.owner().to_owned();
            let people = names_of(agenda.for_ai());
            drop(agenda);
            let (ids, names): (Vec<String>, Vec<PersonName>) = people.into_iter().unzip();
            let found = find_companies(&*assistant, &names).await?;

            let mut agenda = self.agenda().await?;
            if agenda.account.owner() != owner {
                return Err(ServiceError::Cancelled.into());
            }
            let companies = found.companies.into_iter();
            let companies = companies.filter_map(|(place, company)| {
                let id = ids.get(place)?;
                Some((id.clone(), company))
            });
            let heard = agenda.hear_ai(companies.collect());
            Ok(CompanyAnswer {
                contacts: agenda.some(&heard),
                tokens: found.tokens,
            })
        })
        .await
    }

    /// Gives up on the AI, whatever it is doing.
    pub async fn ai_cancel(&self) -> Result<(), Failure> {
        self.given_up.notify_waiters();
        Ok(())
    }

    /// Everything that waits has to be inside, since the password manager and the iPhone may take
    /// long too, and a cancel that nobody waits for is lost.
    async fn unless_given_up<T>(
        &self,
        work: impl Future<Output = Result<T, Failure>>,
    ) -> Result<T, Failure> {
        tokio::select! {
            result = work => result,
            () = self.given_up.notified() => Err(ServiceError::Cancelled.into()),
        }
    }

    async fn assistant(&self, settings: &AiSettings) -> Result<Box<dyn Assistant>, Failure> {
        let provider = griddo_ai::provider(&settings.provider)?;
        // An AI on the computer itself needs neither a key nor the password manager.
        let key = match self.key_of(settings.key_name(provider)).await {
            Err(_) if !provider.needs_key => None,
            key => key?,
        };
        Ok(griddo_ai::connect(settings, key.as_ref())?)
    }

    fn key_name(&self, provider: &str) -> Result<String, Failure> {
        let provider = griddo_ai::provider(provider)?;
        Ok(self.chosen().ai.key_name(provider))
    }

    pub(crate) async fn key_of(&self, name: String) -> Result<Option<ApiKey>, VaultError> {
        match self.passing_keys.get(&name)? {
            Some(key) => Ok(Some(key)),
            None => self.ask_vault(move |vault| vault.get(&name)).await,
        }
    }

    /// The password manager may open a window of its own and wait for the person.
    pub(crate) async fn ask_vault<T: Send + 'static>(
        &self,
        question: impl FnOnce(&dyn Vault) -> Result<T, VaultError> + Send + 'static,
    ) -> Result<T, VaultError> {
        let vault = self.vault.clone();
        match tokio::task::spawn_blocking(move || question(&*vault)).await {
            Ok(answer) => answer,
            Err(error) => Err(VaultError::new(error)),
        }
    }
}

/// Of each contact, only what the AI needs.
fn names_of(people: Vec<(String, Fields)>) -> Vec<(String, PersonName)> {
    let joined = |parts: [&str; 3]| {
        let parts = parts.iter().filter(|part| !part.is_empty());
        parts.copied().collect::<Vec<&str>>().join(" ")
    };
    let named = people.into_iter().map(|(id, own)| {
        let name = PersonName {
            name: joined([&own.prefix, &own.first, &own.middle]),
            surname: joined([&own.last, &own.suffix, ""]),
            job: own.job,
        };
        (id, name)
    });
    named.collect()
}

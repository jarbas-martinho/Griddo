//! An account of contacts made up in memory.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use griddo_contacts::{
    AccountError, ApprovedCard, Card, CardFile, CardId, ContactAccount, Contents, StoredCard,
};
use serde::Deserialize;

/// Ways in which a real account lets somebody down.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountFault {
    /// Does not take the password.
    RefusesPassword,
    /// The internet goes away after this many cards are written, in the middle of the next one.
    GoesAwayAfter(usize),
    /// Somebody changes this contact in the iPhone just before it is written.
    ChangesFirst(String),
    /// Does not want this contact.
    Refuses(String),
}

#[derive(Debug, Default)]
struct State {
    cards: Vec<StoredCard>,
    faults: Vec<AccountFault>,
    delay: Duration,
    written: usize,
    is_away: bool,
}

/// Keeps the cards that it receives. Clones are the same account.
#[derive(Clone, Debug)]
pub struct SimulatedAccount {
    state: Arc<Mutex<State>>,
    owner: String,
}

impl SimulatedAccount {
    /// With made-up people, some of them with things to tidy.
    pub fn demo(delay: Duration) -> Self {
        let file = CardFile::read(include_str!("../data/contacts.vcf"));
        let account = Self::with(file.cards);
        account.state().delay = delay;
        account
    }

    pub fn with(cards: Vec<Card>) -> Self {
        let cards = cards.into_iter().enumerate();
        let cards = cards.map(|(place, card)| StoredCard {
            id: CardId::new(format!("https://contacts.example.com/1/card/{place}.vcf")),
            version: "\"1\"".to_owned(),
            card,
        });
        let state = State {
            cards: cards.collect(),
            ..State::default()
        };
        Self {
            state: Arc::new(Mutex::new(state)),
            owner: "lia@example.com".to_owned(),
        }
    }

    /// The same account, for somebody who entered with this e-mail.
    pub async fn enter(&self, email: &str) -> Result<Self, AccountError> {
        self.wait().await?;
        if self.has(&AccountFault::RefusesPassword) {
            return Err(AccountError::WrongPassword);
        }
        Ok(Self {
            state: self.state.clone(),
            owner: email.to_owned(),
        })
    }

    /// These take the place of the faults from before, and the internet comes back.
    pub fn set_faults(&self, faults: Vec<AccountFault>) {
        let mut state = self.state();
        state.faults = faults;
        state.written = 0;
        state.is_away = false;
    }

    pub fn set_delay(&self, delay: Duration) {
        self.state().delay = delay;
    }

    pub fn cards(&self) -> Vec<Card> {
        let state = self.state();
        state.cards.iter().map(|own| own.card.clone()).collect()
    }

    fn has(&self, fault: &AccountFault) -> bool {
        self.state().faults.contains(fault)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn wait(&self) -> Result<(), AccountError> {
        let delay = self.state().delay;
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        if self.state().is_away {
            Err(AccountError::Unreachable)
        } else {
            Ok(())
        }
    }
}

/// How many cards come at a time.
const BATCH: usize = 20;

#[async_trait]
impl ContactAccount for SimulatedAccount {
    fn owner(&self) -> &str {
        &self.owner
    }

    async fn read(
        &self,
        progress: &(dyn Fn(usize, usize) + Send + Sync),
    ) -> Result<Contents, AccountError> {
        let cards = self.state().cards.clone();
        let mut contents = Contents::default();
        progress(0, cards.len());
        for batch in cards.chunks(BATCH) {
            self.wait().await?;
            contents.cards.extend_from_slice(batch);
            progress(contents.cards.len(), cards.len());
        }
        Ok(contents)
    }

    async fn read_some(&self, ids: &[CardId]) -> Result<Contents, AccountError> {
        self.wait().await?;
        let mut cards = self.state().cards.clone();
        cards.retain(|own| ids.contains(&own.id));
        Ok(Contents {
            cards,
            unreadable: 0,
        })
    }

    async fn write_card(&self, card: ApprovedCard) -> Result<(), AccountError> {
        self.wait().await?;
        let mut state = self.state();
        let state = &mut *state;
        let goes_away = |fault: &AccountFault| *fault == AccountFault::GoesAwayAfter(state.written);
        if state.faults.iter().any(goes_away) {
            state.is_away = true;
            return Err(AccountError::Unreachable);
        }
        let own = state.cards.iter_mut().find(|own| own.id == *card.id());
        let own = own.ok_or(AccountError::Changed)?;
        let name = own.card.full_name();
        if state.faults.contains(&AccountFault::Refuses(name.clone())) {
            return Err(AccountError::Refused(400));
        }
        let first = AccountFault::ChangesFirst(name);
        if let Some(place) = state.faults.iter().position(|fault| *fault == first) {
            state.faults.remove(place);
            own.version = "\"phone\"".to_owned();
        }
        if own.version != card.version() {
            return Err(AccountError::Changed);
        }
        own.card = Card::read(card.text()).map_err(|_| AccountError::Refused(400))?;
        state.written += 1;
        own.version = format!("\"{}+\"", own.version.trim_matches('"'));
        Ok(())
    }
}

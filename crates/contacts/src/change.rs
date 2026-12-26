//! What is going to change in an account, for the person to look at and say yes to.

use thiserror::Error;

use crate::{
    account::{AccountError, CardId, StoredCard},
    card::{Card, CardError, Edit},
    compare::{Difference, differences},
    copies::{CopyError, sha256},
    fields::Fields,
    suggest::{Fix, Suggestion},
};

/// What the person accepted in one card.
#[derive(Clone, Copy, Debug)]
pub struct Accepted<'a> {
    pub card: &'a StoredCard,
    pub wanted: Wanted<'a>,
}

/// How the person wants a card.
#[derive(Clone, Copy, Debug)]
pub enum Wanted<'a> {
    Suggestions(&'a [Suggestion]),
    /// As the person filled it in, starting from this same card. `region` is where new addresses
    /// are, such as `BR`.
    Fields {
        fields: &'a Fields,
        region: &'a str,
    },
}

impl Wanted<'_> {
    /// The card as it would be, with nothing else different in it.
    pub fn apply(self, card: &Card) -> Result<Card, ChangeError> {
        let suggestions = match self {
            Self::Suggestions(suggestions) => suggestions,
            Self::Fields { fields, region } => return Ok(card.with_fields(fields, region)?),
        };
        // What only writes a line again goes first, while every line is in its place.
        let mut after = card.clone();
        let mut edits: Vec<Edit> = Vec::new();
        for suggestion in suggestions {
            if let Fix::Lines(own) = &suggestion.fix {
                after.accept(suggestion)?;
                edits.extend(own.iter().cloned());
            }
        }
        if !card.is_the_same_but_for(&after, &edits) {
            return Err(ChangeError::LostLines);
        }
        for suggestion in suggestions {
            if matches!(suggestion.fix, Fix::Names { .. }) {
                after.accept(suggestion)?;
            }
        }
        Ok(after)
    }
}

/// A card that is going to change.
#[derive(Clone, Debug)]
pub struct Change {
    pub(crate) id: CardId,
    pub(crate) version: String,
    pub(crate) before: Card,
    pub(crate) after: Card,
}

impl Change {
    /// The name that the contact has now.
    pub fn name(&self) -> String {
        self.before.full_name()
    }

    pub fn id(&self) -> &CardId {
        &self.id
    }

    pub fn before(&self) -> &Card {
        &self.before
    }

    pub fn after(&self) -> &Card {
        &self.after
    }

    /// What to show to the person before asking for a yes.
    pub fn differences(&self) -> Vec<Difference> {
        differences(&self.before, &self.after)
    }
}

/// Changes that are ready to be shown to the person, who decides whether they are written.
#[derive(Clone, Debug)]
pub struct ChangePlan {
    changes: Vec<Change>,
    fingerprint: String,
}

impl ChangePlan {
    /// Applies what the person accepted to copies of the cards, and checks that nothing else
    /// changed in them.
    pub fn new(accepted: &[Accepted<'_>]) -> Result<Self, ChangeError> {
        let mut changes = Vec::with_capacity(accepted.len());
        for Accepted { card, wanted } in accepted {
            changes.push(change(card, wanted.apply(&card.card)?)?);
        }
        Self::of(changes)
    }

    /// Takes the cards back to what a copy has. A card that is not in the account any more is not
    /// created again: how many there are comes along.
    pub fn restore(copy: &[Card], now: &[StoredCard]) -> Result<(Self, usize), ChangeError> {
        let mut gone = 0;
        let mut changes = Vec::new();
        for card in copy {
            let identity = card.identity().ok_or(ChangeError::NoIdentity)?;
            let is_it = |own: &&StoredCard| own.card.identity().as_ref() == Some(&identity);
            let mut found = now.iter().filter(is_it);
            match (found.next(), found.next()) {
                (None, _) => gone += 1,
                (Some(own), None) => changes.push(change(own, card.clone())?),
                (Some(_), Some(_)) => return Err(ChangeError::NoIdentity),
            }
        }
        Ok((Self::of(changes)?, gone))
    }

    fn of(changes: Vec<Change>) -> Result<Self, ChangeError> {
        let is_change = |change: &Change| !change.differences().is_empty();
        let changes: Vec<Change> = changes.into_iter().filter(is_change).collect();
        if changes.is_empty() {
            return Err(ChangeError::NothingChanges);
        }
        let mut ids: Vec<&CardId> = changes.iter().map(|change| &change.id).collect();
        ids.sort();
        if ids.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(ChangeError::SameCardTwice);
        }
        let texts = changes.iter().flat_map(|change| {
            let texts = [change.before.to_string(), change.after.to_string()];
            [change.id.as_str().to_owned(), change.version.clone()]
                .into_iter()
                .chain(texts)
        });
        // The size keeps the end of a text from passing for the start of the next one.
        let whole: String = texts.map(|text| format!("{}:{text}", text.len())).collect();
        let fingerprint = sha256(whole.as_bytes());
        Ok(Self {
            changes,
            fingerprint,
        })
    }

    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    /// Says exactly which changes these are. The approval has to repeat it.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Takes the yes of the person, who has to have seen these changes and not others.
    pub fn approve(&self, fingerprint: &str) -> Result<ApprovedChanges, ChangeError> {
        if fingerprint == self.fingerprint {
            Ok(ApprovedChanges(self.changes.clone()))
        } else {
            Err(ChangeError::NotApproved)
        }
    }
}

/// Changes that the person said yes to.
#[derive(Debug)]
#[must_use = "approved changes do nothing until they are written"]
pub struct ApprovedChanges(pub(crate) Vec<Change>);

/// The checks that every card goes through, whatever the reason for the change.
fn change(now: &StoredCard, after: Card) -> Result<Change, ChangeError> {
    let before = &now.card;
    if before.is_list() || after.is_list() {
        return Err(ChangeError::IsList);
    }
    // Without it, there would be no way back from a copy.
    if before.identity().is_none() || before.identity() != after.identity() {
        return Err(ChangeError::NoIdentity);
    }
    // What is sent has to be read again as the same card.
    let sent = Card::read(&after.file_text())?;
    if !differences(&sent, &after).is_empty() {
        return Err(ChangeError::LostLines);
    }
    Ok(Change {
        id: now.id.clone(),
        version: now.version.clone(),
        before: before.clone(),
        after,
    })
}

#[derive(Debug, Error)]
pub enum ChangeError {
    #[error("nothing would change")]
    NothingChanges,
    #[error("a card shows up twice")]
    SameCardTwice,
    #[error("a list of contacts is not changed")]
    IsList,
    #[error("the card cannot be told from the others")]
    NoIdentity,
    #[error("something in the card would be lost")]
    LostLines,
    #[error(transparent)]
    Card(#[from] CardError),
    #[error("these are not the changes that were approved")]
    NotApproved,
    #[error("the copy failed, so nothing was written: {0}")]
    Copy(#[from] CopyError),
    #[error("nothing was written: {0}")]
    Account(#[from] AccountError),
}

impl ChangeError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NothingChanges => "contacts.nothingChanges",
            Self::SameCardTwice => "contacts.sameCardTwice",
            Self::IsList => "contacts.isList",
            Self::NoIdentity => "contacts.noIdentity",
            Self::LostLines => "contacts.lostLines",
            Self::Card(CardError::NoName) => "contacts.noName",
            Self::Card(CardError::BadDate) => "contacts.badDate",
            Self::Card(CardError::DoesNotFit) => "contacts.lostLines",
            Self::Card(CardError::Changed | CardError::NotACard) => "contacts.cardChanged",
            Self::NotApproved => "contacts.notApproved",
            Self::Copy(error) => error.code(),
            Self::Account(error) => error.code(),
        }
    }
}

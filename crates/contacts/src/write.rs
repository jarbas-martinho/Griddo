//! Writing the approved changes, one card at a time, and reading them again to see what the
//! account really kept.

use std::{ops::ControlFlow, time::Duration};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{
    account::{AccountError, ApprovedCard, CardId, ContactAccount, Contents, StoredCard},
    card::Card,
    change::{ApprovedChanges, Change, ChangeError},
    compare::{Difference, differences},
    copies::{Copy, CopyStore},
};

/// How patient to be while the account shows what was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Patience {
    /// How many times to read before saying that a card did not change.
    pub reads: u32,
    /// Time between two reads, in milliseconds.
    pub wait_ms: u64,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            reads: 5,
            wait_ms: 1000,
        }
    }
}

/// What is being done, for the person who waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ChangeStep {
    Copying,
    Writing {
        /// Counted from one.
        number: usize,
        total: usize,
    },
    Checking,
}

/// What became of a card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "ContactFate"))]
pub enum Fate {
    /// It says what was approved.
    Changed,
    /// It arrived, and the account keeps something different from what was approved.
    Adjusted { differences: Vec<Difference> },
    /// It is as it was. `code` says why.
    Unchanged { code: &'static str },
    /// Somebody changed it in the meantime, and Griddo did not write over that.
    Overtaken,
    /// It is not in the account any more.
    Gone,
    /// The work stopped before its turn, and it was not touched.
    NotTried,
    /// The account did not say, or the connection was lost.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedCard {
    pub id: CardId,
    pub fate: Fate,
}

#[derive(Debug)]
pub struct ChangeReport {
    /// In the order of the plan.
    pub cards: Vec<ChangedCard>,
    /// The cards as they were. There is none when there was nothing left to write.
    pub copy: Option<Copy>,
    /// What made the work stop before the end.
    pub stopped_by: Option<AccountError>,
}

/// Writes the approved changes.
///
/// Each card goes once. One that the account refuses does not stop the others. Any other problem
/// does, and so does `progress` when it breaks at the turn of a card.
pub async fn write(
    account: &dyn ContactAccount,
    copies: &CopyStore,
    ApprovedChanges(changes): ApprovedChanges,
    patience: Patience,
    now: OffsetDateTime,
    progress: &(dyn Fn(ChangeStep) -> ControlFlow<()> + Send + Sync),
) -> Result<ChangeReport, ChangeError> {
    let _ = progress(ChangeStep::Copying);
    let ids: Vec<CardId> = changes.iter().map(|change| change.id.clone()).collect();
    let current = account.read_some(&ids).await?;
    let is_ready = |change: &Change| {
        let now = find(&current, &change.id);
        now.is_some_and(|now| now.version == change.version)
    };
    let ready: Vec<Card> = changes
        .iter()
        .filter(|change| is_ready(change))
        .map(|change| change.before.clone())
        .collect();
    let copy = if ready.is_empty() {
        None
    } else {
        Some(copies.save(account.owner(), &ready, now)?)
    };

    let total = ready.len();
    let mut number = 0;
    let mut stopped_by = None;
    let mut is_stopped = false;
    let mut turns = Vec::with_capacity(changes.len());
    for change in &changes {
        if !is_ready(change) {
            turns.push(Turn::NotReady);
            continue;
        }
        number += 1;
        is_stopped |= progress(ChangeStep::Writing { number, total }).is_break();
        if is_stopped {
            turns.push(Turn::NotTried);
            continue;
        }
        let card = ApprovedCard::new(change.id.clone(), change.version.clone(), &change.after);
        let sent = account.write_card(card).await;
        if let Err(error) = &sent
            && !error.is_about_one_card()
        {
            stopped_by = Some(error.clone());
            is_stopped = true;
        }
        turns.push(Turn::Sent(sent));
    }

    let _ = progress(ChangeStep::Checking);
    let sent = changes.iter().zip(&turns).filter_map(|(change, turn)| {
        let Turn::Sent(sent) = turn else { return None };
        let may_show = sent
            .as_ref()
            .err()
            .is_none_or(AccountError::may_have_arrived);
        Some((change, may_show))
    });
    let sent: Vec<(&Change, bool)> = sent.collect();
    let after = read_until_shown(account, &sent, patience).await;
    let cards = changes
        .iter()
        .zip(turns)
        .map(|(change, turn)| ChangedCard {
            id: change.id.clone(),
            fate: match turn {
                Turn::NotTried => Fate::NotTried,
                Turn::NotReady if is_gone(&current, &change.id) => Fate::Gone,
                Turn::NotReady => Fate::Overtaken,
                Turn::Sent(sent) => fate(change, &sent, after.as_ref()),
            },
        })
        .collect();
    Ok(ChangeReport {
        cards,
        copy,
        stopped_by,
    })
}

enum Turn {
    /// It was not the approved card any more, before anything was written.
    NotReady,
    NotTried,
    Sent(Result<(), AccountError>),
}

fn find<'a>(contents: &'a Contents, id: &CardId) -> Option<&'a StoredCard> {
    contents.cards.iter().find(|card| card.id == *id)
}

/// A card that Griddo cannot read is still there.
fn is_gone(contents: &Contents, id: &CardId) -> bool {
    contents.unreadable == 0 && find(contents, id).is_none()
}

/// Decides from what the account shows now, and only then from what it answered.
fn fate(change: &Change, sent: &Result<(), AccountError>, after: Option<&Contents>) -> Fate {
    let is_overtaken = matches!(sent, Err(AccountError::Changed));
    let Some(after) = after else {
        return match sent {
            Err(AccountError::Changed) => Fate::Overtaken,
            Err(error) if !error.may_have_arrived() => Fate::Unchanged { code: error.code() },
            _ => Fate::Unknown,
        };
    };
    if is_gone(after, &change.id) {
        return Fate::Gone;
    }
    if is_overtaken {
        return Fate::Overtaken;
    }
    let Some(now) = find(after, &change.id) else {
        return Fate::Unknown;
    };
    let left = differences(&change.after, &now.card);
    if left.is_empty() {
        return Fate::Changed;
    }
    let is_as_before = differences(&change.before, &now.card).is_empty();
    match sent {
        Err(error) if !error.may_have_arrived() && is_as_before => {
            Fate::Unchanged { code: error.code() }
        }
        Err(error) if !error.may_have_arrived() => Fate::Overtaken,
        // It may still be on its way.
        _ if is_as_before => Fate::Unknown,
        _ => Fate::Adjusted { differences: left },
    }
}

/// Reads until no card that may have arrived is as before, because an account may take a while to
/// show it.
async fn read_until_shown(
    account: &dyn ContactAccount,
    sent: &[(&Change, bool)],
    patience: Patience,
) -> Option<Contents> {
    if sent.is_empty() {
        return Some(Contents::default());
    }
    let ids: Vec<CardId> = sent.iter().map(|(change, _)| change.id.clone()).collect();
    let mut last = None;
    for read in 0..patience.reads.max(1) {
        if read > 0 {
            tokio::time::sleep(Duration::from_millis(patience.wait_ms)).await;
        }
        let Ok(contents) = account.read_some(&ids).await else {
            continue;
        };
        let is_awaited = |(change, may_show): &(&Change, bool)| {
            let now = find(&contents, &change.id);
            *may_show && now.is_some_and(|now| now.version == change.version)
        };
        let is_shown = !sent.iter().any(is_awaited);
        last = Some(contents);
        if is_shown {
            break;
        }
    }
    last
}

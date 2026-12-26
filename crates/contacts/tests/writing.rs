//! From what the person accepted to what the account kept, with an account in memory that can go
//! wrong in the ways of a real one.

#![allow(clippy::unwrap_used)]

use std::{
    ops::ControlFlow,
    sync::{Mutex, MutexGuard},
};

use async_trait::async_trait;
use griddo_contacts::{
    Accepted, AccountError, ApprovedCard, Card, CardId, ChangeError, ChangePlan, Companies,
    ContactAccount, Contents, CopyStore, PhoneRules, StoredCard, Wanted, suggestions,
    write::{ChangeReport, ChangeStep, Fate, Patience, write},
};
use pretty_assertions::assert_eq;
use tempfile::TempDir;
use time::{OffsetDateTime, macros::datetime};

const LIVIA: &str = include_str!("fixtures/livia.vcf");
const NOW: OffsetDateTime = datetime!(2026-12-26 12:00 UTC);
const PATIENCE: Patience = Patience {
    reads: 3,
    wait_ms: 0,
};

/// What goes wrong when a certain card is written.
#[derive(Clone, Debug)]
enum Fault {
    /// It does not arrive, and this is the answer.
    Refuses(AccountError),
    /// It arrives, and the answer is lost.
    LosesTheAnswer,
    /// The person changes it in the iPhone just before.
    ChangedInTheMeantime,
    /// Reading shows it as it was, this many times.
    TakesLong(u32),
    /// The account writes it again in its own way.
    WritesInItsWay,
    /// The account keeps something else.
    Loses(&'static str),
}

#[derive(Default)]
struct State {
    cards: Vec<StoredCard>,
    faults: Vec<(usize, Fault)>,
    /// How many times to show the cards as they were, and how they were.
    old: (u32, Vec<StoredCard>),
    reads: usize,
    /// From this read on, nothing answers.
    silent_after: Option<usize>,
    written: Vec<String>,
}

#[derive(Default)]
struct Account(Mutex<State>);

impl Account {
    fn new(cards: &[&str]) -> Self {
        let cards = cards.iter().enumerate().map(|(place, text)| StoredCard {
            id: CardId::new(format!("card-{place}")),
            version: "1".to_owned(),
            card: Card::read(text).unwrap(),
        });
        let state = State {
            cards: cards.collect(),
            ..State::default()
        };
        Self(Mutex::new(state))
    }

    fn with(self, place: usize, fault: Fault) -> Self {
        self.state().faults.push((place, fault));
        self
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }

    fn cards(&self) -> Vec<StoredCard> {
        self.state().cards.clone()
    }

    fn texts(&self) -> Vec<String> {
        self.cards()
            .iter()
            .map(|stored| stored.card.to_string())
            .collect()
    }
}

#[async_trait]
impl ContactAccount for Account {
    fn owner(&self) -> &str {
        "lia@example.com"
    }

    async fn read(
        &self,
        _: &(dyn Fn(usize, usize) + Send + Sync),
    ) -> Result<Contents, AccountError> {
        let ids: Vec<CardId> = self.cards().into_iter().map(|card| card.id).collect();
        self.read_some(&ids).await
    }

    async fn read_some(&self, ids: &[CardId]) -> Result<Contents, AccountError> {
        let mut state = self.state();
        state.reads += 1;
        if state.silent_after.is_some_and(|last| state.reads > last) {
            return Err(AccountError::Unreachable);
        }
        let mut cards = state.cards.clone();
        if state.old.0 > 0 {
            state.old.0 -= 1;
            cards.clone_from(&state.old.1);
        }
        cards.retain(|card| ids.contains(&card.id));
        Ok(Contents {
            cards,
            unreadable: 0,
        })
    }

    async fn write_card(&self, card: ApprovedCard) -> Result<(), AccountError> {
        let mut state = self.state();
        state.written.push(card.id().as_str().to_owned());
        let place = state
            .cards
            .iter()
            .position(|own| own.id == *card.id())
            .unwrap();
        let fault = state.faults.iter().find(|(own, _)| *own == place);
        let fault = fault.map(|(_, fault)| fault.clone());
        let mut text = card.text().to_owned();
        match &fault {
            Some(Fault::Refuses(error)) => return Err(error.clone()),
            Some(Fault::ChangedInTheMeantime) => state.cards[place].version = "phone".to_owned(),
            Some(Fault::TakesLong(reads)) => state.old = (*reads, state.cards.clone()),
            Some(Fault::WritesInItsWay) => {
                text = text
                    .replace("TEL;type=CELL;type=VOICE:", "TEL;TYPE=voice,cell:")
                    .replace("item1.", "item9.")
                    .replace("PRODID:", "REV:2026-12-26T12:00:00Z\r\nPRODID:other ")
                    .replace("\r\n", "\n");
            }
            Some(Fault::Loses(what)) => {
                text = text
                    .split_inclusive('\n')
                    .filter(|line| !line.contains(what))
                    .collect();
            }
            Some(Fault::LosesTheAnswer) | None => {}
        }
        let own = &mut state.cards[place];
        if own.version != card.version() {
            return Err(AccountError::Changed);
        }
        own.version.push('+');
        own.card = Card::read(&text).unwrap();
        match fault {
            Some(Fault::LosesTheAnswer) => Err(AccountError::TimedOut),
            _ => Ok(()),
        }
    }
}

/// A made-up contact with a phone to correct.
fn contact(name: &str) -> String {
    format!(
        "BEGIN:VCARD\nVERSION:3.0\nN:;{name};;;\nFN:{name}\nTEL:11 90000-1234\nUID:{name}\nEND:VCARD\n"
    )
}

/// Accepts everything that is suggested.
fn plan(cards: &[StoredCard]) -> Result<ChangePlan, ChangeError> {
    let found: Vec<_> = cards
        .iter()
        .map(|stored| suggestions(&stored.card, &PhoneRules::default(), &Companies::default()))
        .collect();
    let accepted: Vec<Accepted<'_>> = cards
        .iter()
        .zip(&found)
        .map(|(card, suggestions)| Accepted {
            card,
            wanted: Wanted::Suggestions(suggestions),
        })
        .collect();
    ChangePlan::new(&accepted)
}

async fn run(account: &Account, folder: &TempDir) -> ChangeReport {
    let plan = plan(&account.cards()).unwrap();
    let approved = plan.approve(plan.fingerprint()).unwrap();
    let copies = CopyStore::new(folder.path());
    let go_on = |_: ChangeStep| ControlFlow::Continue(());
    write(account, &copies, approved, PATIENCE, NOW, &go_on)
        .await
        .unwrap()
}

fn fates(report: ChangeReport) -> Vec<Fate> {
    report.cards.into_iter().map(|card| card.fate).collect()
}

#[tokio::test]
async fn writes_what_was_approved_and_keeps_a_copy_of_how_it_was() {
    let account = Account::new(&[LIVIA, &contact("Ana")]);
    let folder = TempDir::new().unwrap();

    let report = run(&account, &folder).await;

    let copy = report.copy.clone().unwrap();
    assert_eq!(report.stopped_by, None);
    assert_eq!(fates(report), [Fate::Changed, Fate::Changed]);
    let texts = account.texts();
    assert!(texts[0].contains("\r\nitem1.TEL;type=pref:+55 11 90000-1234\r\n"));
    assert!(
        texts[1].contains("\r\nTEL:+55 11 90000-1234\r\n"),
        "every line ends as in a file"
    );
    let saved = CopyStore::new(folder.path())
        .read("lia@example.com", &copy.id)
        .unwrap();
    let saved: Vec<String> = saved.iter().map(Card::to_string).collect();
    assert_eq!(
        saved,
        [LIVIA.to_owned(), contact("Ana").replace('\n', "\r\n")]
    );
}

#[tokio::test]
async fn a_copy_takes_the_cards_back() {
    let account = Account::new(&[LIVIA, &contact("Ana"), &contact("Bia")]);
    let folder = TempDir::new().unwrap();
    let copy = run(&account, &folder).await.copy.unwrap();
    let copies = CopyStore::new(folder.path());
    let cards = copies.read(account.owner(), &copy.id).unwrap();
    account.state().cards.pop();

    let (plan, gone) = ChangePlan::restore(&cards, &account.cards()).unwrap();

    assert_eq!((plan.changes().len(), gone), (2, 1));
    let approved = plan.approve(plan.fingerprint()).unwrap();
    let go_on = |_: ChangeStep| ControlFlow::Continue(());
    let report = write(&account, &copies, approved, PATIENCE, NOW, &go_on)
        .await
        .unwrap();
    assert_eq!(fates(report), [Fate::Changed, Fate::Changed]);
    assert_eq!(account.texts()[0], LIVIA);
    // The two copies were made in the same second.
    let ids: Vec<String> = copies
        .list(account.owner())
        .unwrap()
        .into_iter()
        .map(|copy| copy.id)
        .collect();
    assert_eq!(ids, ["2026-12-26T12-00-00Z-2", "2026-12-26T12-00-00Z"]);
    let again = ChangePlan::restore(&cards, &account.cards());
    assert!(matches!(again, Err(ChangeError::NothingChanges)));
}

#[tokio::test]
async fn the_way_of_writing_of_the_account_is_not_a_difference() {
    let folder = TempDir::new().unwrap();
    let account = Account::new(&[LIVIA]).with(0, Fault::WritesInItsWay);
    assert_eq!(fates(run(&account, &folder).await), [Fate::Changed]);

    let account = Account::new(&[LIVIA]).with(0, Fault::Loses("X-GRIDDO-DESCONHECIDO"));
    let fates = fates(run(&account, &folder).await);
    let [Fate::Adjusted { differences }] = &fates[..] else {
        panic!("{fates:?}");
    };
    assert_eq!(differences.len(), 1);
    assert_eq!(differences[0].property, "X-GRIDDO-DESCONHECIDO");
    assert_eq!(differences[0].before, ["fica como está"]);
    assert_eq!(differences[0].after, [""; 0]);
}

#[tokio::test]
async fn what_changed_in_the_iphone_is_never_written_over() {
    let account = Account::new(&[
        &contact("Ana"),
        &contact("Bia"),
        &contact("Caio"),
        &contact("Duda"),
    ])
    .with(1, Fault::ChangedInTheMeantime);
    let plan = plan(&account.cards()).unwrap();
    // After the person saw the plan: one is changed and another is deleted.
    account.state().cards[0].version = "phone".to_owned();
    account.state().cards.remove(2);
    let folder = TempDir::new().unwrap();
    let approved = plan.approve(plan.fingerprint()).unwrap();
    let go_on = |_: ChangeStep| ControlFlow::Continue(());

    let copies = CopyStore::new(folder.path());
    let report = write(&account, &copies, approved, PATIENCE, NOW, &go_on)
        .await
        .unwrap();

    assert_eq!(report.copy.as_ref().unwrap().cards, 2);
    assert_eq!(
        fates(report),
        [Fate::Overtaken, Fate::Overtaken, Fate::Gone, Fate::Changed]
    );
    assert_eq!(account.state().written, ["card-1", "card-3"]);
    assert!(account.texts()[1].contains("TEL:11 90000-1234"));
}

#[tokio::test]
async fn a_refusal_is_about_one_card_and_anything_else_stops() {
    let three = [contact("Ana"), contact("Bia"), contact("Caio")];
    let three: Vec<&str> = three.iter().map(String::as_str).collect();
    let folder = TempDir::new().unwrap();

    let account = Account::new(&three).with(1, Fault::Refuses(AccountError::Refused(415)));
    let report = run(&account, &folder).await;
    assert_eq!(report.stopped_by, None);
    let refused = Fate::Unchanged {
        code: "account.refused",
    };
    assert_eq!(fates(report), [Fate::Changed, refused, Fate::Changed]);

    let account = Account::new(&three).with(1, Fault::Refuses(AccountError::Busy(None)));
    let report = run(&account, &folder).await;
    assert_eq!(report.stopped_by, Some(AccountError::Busy(None)));
    let busy = Fate::Unchanged {
        code: "account.busy",
    };
    assert_eq!(fates(report), [Fate::Changed, busy, Fate::NotTried]);
    assert_eq!(account.state().written.len(), 2);
}

#[tokio::test]
async fn a_lost_answer_is_looked_up_and_never_sent_again() {
    let two = [contact("Ana"), contact("Bia")];
    let two: Vec<&str> = two.iter().map(String::as_str).collect();
    let folder = TempDir::new().unwrap();

    let arrived = Account::new(&two).with(0, Fault::LosesTheAnswer);
    let report = run(&arrived, &folder).await;
    assert_eq!(report.stopped_by, Some(AccountError::TimedOut));
    assert_eq!(fates(report), [Fate::Changed, Fate::NotTried]);
    assert_eq!(arrived.state().written, ["card-0"]);

    let lost = Account::new(&two).with(0, Fault::Refuses(AccountError::TimedOut));
    assert_eq!(
        fates(run(&lost, &folder).await),
        [Fate::Unknown, Fate::NotTried]
    );

    let silent = Account::new(&two);
    silent.state().silent_after = Some(1);
    assert_eq!(
        fates(run(&silent, &folder).await),
        [Fate::Unknown, Fate::Unknown]
    );
}

#[tokio::test]
async fn waits_for_an_account_that_takes_long_to_show() {
    let folder = TempDir::new().unwrap();
    let account = Account::new(&[LIVIA]).with(0, Fault::TakesLong(2));
    assert_eq!(fates(run(&account, &folder).await), [Fate::Changed]);

    let account = Account::new(&[LIVIA]).with(0, Fault::TakesLong(9));
    assert_eq!(fates(run(&account, &folder).await), [Fate::Unknown]);
}

#[tokio::test]
async fn nothing_is_written_without_a_copy() {
    let account = Account::new(&[LIVIA]);
    let folder = TempDir::new().unwrap();
    let taken = folder.path().join("taken");
    std::fs::write(&taken, "a file where the folder should be").unwrap();
    let plan = plan(&account.cards()).unwrap();
    let approved = plan.approve(plan.fingerprint()).unwrap();
    let go_on = |_: ChangeStep| ControlFlow::Continue(());

    let result = write(
        &account,
        &CopyStore::new(taken),
        approved,
        PATIENCE,
        NOW,
        &go_on,
    )
    .await;

    assert_eq!(result.unwrap_err().code(), "contactCopy.file");
    assert_eq!(account.state().written.len(), 0);
}

#[tokio::test]
async fn the_person_can_stop_between_two_cards() {
    let account = Account::new(&[&contact("Ana"), &contact("Bia")]);
    let folder = TempDir::new().unwrap();
    let plan = plan(&account.cards()).unwrap();
    let approved = plan.approve(plan.fingerprint()).unwrap();
    let stop = |step: ChangeStep| match step {
        ChangeStep::Writing {
            number: 2,
            total: 2,
        } => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    };

    let copies = CopyStore::new(folder.path());
    let report = write(&account, &copies, approved, PATIENCE, NOW, &stop)
        .await
        .unwrap();

    assert_eq!(fates(report), [Fate::Changed, Fate::NotTried]);
}

#[test]
fn a_plan_is_only_approved_as_it_was_seen() {
    let account = Account::new(&[LIVIA]);
    let seen = plan(&account.cards()).unwrap();
    let mut cards = account.cards();
    cards[0].version = "2".to_owned();
    let other = plan(&cards).unwrap();

    assert!(matches!(
        seen.approve(other.fingerprint()),
        Err(ChangeError::NotApproved)
    ));
    let differences = seen.changes()[0].differences();
    let shown: Vec<(&str, &[String], &[String])> = differences
        .iter()
        .map(|item| (item.property.as_str(), &item.before[..], &item.after[..]))
        .collect();
    assert_eq!(shown.len(), 3);
    assert_eq!(shown[1].0, "FN");
    assert_eq!(shown[1].1, ["LÍVIA DA ARAÚJO"]);
    assert_eq!(shown[1].2, ["Lívia da Araújo"]);
    assert_eq!(
        format!("{differences:?}"),
        "[Difference(N, …), Difference(FN, …), Difference(TEL, …)]"
    );
}

#[test]
fn a_card_with_no_way_back_does_not_change() {
    let refused = |text: &str| plan(&Account::new(&[text]).cards()).unwrap_err().code();
    let nameless = contact("Ana").replace("UID:Ana\n", "");
    let tidy = contact("Ana").replace("11 90000", "+55 11 90000");

    assert_eq!(refused(&nameless), "contacts.noIdentity");
    assert_eq!(refused(&tidy), "contacts.nothingChanges");
    let mut twice = Account::new(&[LIVIA]).cards();
    twice.extend(twice.clone());
    assert_eq!(plan(&twice).unwrap_err().code(), "contacts.sameCardTwice");
}

#[test]
fn a_damaged_copy_is_refused() {
    let folder = TempDir::new().unwrap();
    let copies = CopyStore::new(folder.path());
    let card = Card::read(LIVIA).unwrap();
    let copy = copies.save("lia@example.com", &[card], NOW).unwrap();
    let code = |id: &str| copies.read("lia@example.com", id).unwrap_err().code();

    let own = copies.folder_of("lia@example.com");
    assert!(!own.display().to_string().contains("lia"));
    let path = own.join(format!("{}.vcf", copy.id));
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("90000", "90001")).unwrap();

    assert_eq!(code(&copy.id), "contactCopy.damaged");
    assert_eq!(code("../other"), "contactCopy.notFound");
    assert_eq!(code("2020-01-01T00-00-00Z"), "contactCopy.notFound");
    assert_eq!(copies.list("ana@example.com").unwrap(), []);
}

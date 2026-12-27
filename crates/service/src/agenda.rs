//! The open account of contacts and what the person wants to change in it.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use griddo_contacts::{
    Accepted, Card, CardId, ChangeError, ChangePlan, Companies, ContactAccount, Contents, Fields,
    PhoneRules, StoredCard, Suggestion, Wanted,
    name::plain,
    phone,
    repeated::{Repeated, repeated},
    suggest::company_from_ai,
    suggestions,
};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{
    contact_view::{ContactView, RepeatedView, TipView},
    contacts::Cards,
};

/// Everything about the open account.
pub(crate) struct Agenda {
    pub(crate) account: Arc<dyn ContactAccount>,
    rules: PhoneRules,
    people: Vec<Person>,
    /// Who is in each list, by their identities.
    lists: Vec<(String, BTreeSet<String>)>,
    pub(crate) unreadable: usize,
    repeated: Vec<Repeated>,
    /// What was shown for approval. Any change to the choices takes it back.
    pub(crate) plan: Option<ChangePlan>,
    /// Names of who changed in the account, which took away what the person had filled in.
    pub(crate) lost_edits: Vec<String>,
}

/// A contact and the choices about it.
struct Person {
    /// The one of the account may have its number, so this is what goes to the interface.
    id: String,
    stored: StoredCard,
    tips: Vec<Suggestion>,
    choices: Choices,
}

#[derive(Clone, Default)]
struct Choices {
    /// The suggestions where the person said something else than what they came with.
    turned: BTreeSet<String>,
    /// What an AI says that is the company.
    from_ai: Option<String>,
    own: Option<Own>,
}

/// A contact as the person filled it in.
#[derive(Clone)]
struct Own {
    fields: Fields,
    is_picked: bool,
}

/// Something that the interface asks for and that is not here any more.
#[derive(Debug, Error)]
#[error("this contact, or this suggestion, is not here any more")]
pub(crate) struct NoSuchContact;

impl NoSuchContact {
    /// Stable identifier used to pick the translated text.
    pub(crate) fn code(&self) -> &'static str {
        "contacts.notHere"
    }
}

impl Agenda {
    pub(crate) fn new(
        account: Arc<dyn ContactAccount>,
        contents: Contents,
        rules: PhoneRules,
    ) -> Self {
        let mut agenda = Self {
            account,
            rules,
            people: Vec::new(),
            lists: Vec::new(),
            unreadable: 0,
            repeated: Vec::new(),
            plan: None,
            lost_edits: Vec::new(),
        };
        agenda.take_in(contents);
        agenda
    }

    /// Brings to this read what the person chose over an older one of the same account.
    pub(crate) fn keep_from(&mut self, old: Self) {
        let mut old: BTreeMap<CardId, Person> = old
            .people
            .into_iter()
            .map(|person| (person.stored.id.clone(), person))
            .collect();
        for person in &mut self.people {
            if let Some(old) = old.remove(&person.stored.id) {
                person.keep_from(old, &mut self.lost_edits);
            }
        }
        let gone = old.into_values().filter(|old| old.choices.own.is_some());
        let gone = gone.map(|old| old.stored.card.full_name());
        self.lost_edits.extend(gone);
        self.look();
    }

    /// Replaces every card.
    fn take_in(&mut self, contents: Contents) {
        self.unreadable = contents.unreadable;
        let (lists, people): (Vec<_>, Vec<_>) = contents
            .cards
            .into_iter()
            .partition(|stored| stored.card.is_list());
        let lists = lists.into_iter().map(|list| list.card);
        self.lists = lists
            .map(|list| (list.full_name(), list.members().collect()))
            .collect();
        self.lists.sort();
        self.people = people.into_iter().map(Person::new).collect();
        self.people.sort_by_cached_key(|person| {
            let name = person.stored.card.full_name();
            (name.is_empty(), plain(&name))
        });
        self.look();
    }

    /// Takes in how some cards are after a write. One that is not there any more leaves.
    pub(crate) fn see_written(&mut self, ids: &Cards, now: Contents, overtaken: &Cards) {
        let mut now: BTreeMap<CardId, StoredCard> = now
            .cards
            .into_iter()
            .map(|stored| (stored.id.clone(), stored))
            .collect();
        let mut lost = Vec::new();
        self.people.retain_mut(|person| {
            if !ids.contains(&person.stored.id) {
                return true;
            }
            let Some(stored) = now.remove(&person.stored.id) else {
                return false;
            };
            let old = std::mem::replace(person, Person::new(stored));
            let is_overtaken = overtaken.contains(&person.stored.id);
            let mut written = Vec::new();
            person.keep_from(
                old,
                if is_overtaken {
                    &mut lost
                } else {
                    &mut written
                },
            );
            true
        });
        self.lost_edits.extend(lost);
        self.look();
    }

    /// Looks for what could be tidier in everybody, since a company of one is a clue about the
    /// others.
    fn look(&mut self) {
        self.plan = None;
        let cards: Vec<Card> = self
            .people
            .iter()
            .map(|own| own.stored.card.clone())
            .collect();
        let companies = Companies::of(&cards);
        for person in &mut self.people {
            person.look(&self.rules, &companies);
        }
        self.repeated = repeated(&cards, &self.rules);
    }

    pub(crate) fn set_rules(&mut self, rules: PhoneRules) {
        if self.rules != rules {
            self.rules = rules;
            self.look();
        }
    }

    /// Phones that only miss an area code, when the person did not say which one is theirs.
    pub(crate) fn without_area_code(&self) -> usize {
        let phones = self.people.iter().flat_map(|own| own.stored.card.phones());
        let is_missing = |text: &str| {
            let reading = phone::read(text, &self.rules);
            reading == phone::PhoneReading::NoAreaCode
        };
        phones.filter(|(_, text)| is_missing(text)).count()
    }

    pub(crate) fn repeated(&self) -> Vec<RepeatedView> {
        let id = |place: &usize| self.people.get(*place).map(|own| own.id.clone());
        let cases = self.repeated.iter().map(|case| RepeatedView {
            contacts: case.cards.iter().filter_map(id).collect(),
            common: case.common.iter().copied().collect(),
        });
        cases.collect()
    }

    pub(crate) fn everybody(&self) -> Vec<ContactView> {
        self.people.iter().map(|own| self.view(own)).collect()
    }

    pub(crate) fn some(&self, ids: &[String]) -> Vec<ContactView> {
        let people = self.people.iter().filter(|own| ids.contains(&own.id));
        people.map(|own| self.view(own)).collect()
    }

    pub(crate) fn id_of(&self, card: &CardId) -> Option<String> {
        let mut people = self.people.iter();
        let person = people.find(|own| own.stored.id == *card)?;
        Some(person.id.clone())
    }

    fn view(&self, person: &Person) -> ContactView {
        let card = &person.stored.card;
        let now = Fields::of(card);
        let after = person.after().filter(|after| *after != now);
        let identity = card.identity();
        let lists = self.lists.iter().filter(|(_, members)| {
            let identity = identity.as_ref();
            identity.is_some_and(|identity| members.contains(identity))
        });
        ContactView {
            id: person.id.clone(),
            name: shown(card, &now),
            now,
            after,
            is_edited: person.choices.own.is_some(),
            is_picked: person.choices.own.as_ref().is_some_and(|own| own.is_picked),
            tips: person.tip_views(),
            lists: lists.map(|(name, _)| name.clone()).collect(),
            has_photo: card.has_photo(),
        }
    }

    fn person(&mut self, id: &str) -> Result<&mut Person, NoSuchContact> {
        self.plan = None;
        let mut people = self.people.iter_mut();
        people.find(|person| person.id == id).ok_or(NoSuchContact)
    }

    /// Says yes or no to a suggestion, or to what the person filled in when there is no `tip`.
    pub(crate) fn pick(
        &mut self,
        id: &str,
        tip: Option<&str>,
        is_on: bool,
    ) -> Result<(), NoSuchContact> {
        let person = self.person(id)?;
        match tip {
            None => {
                let own = person.choices.own.as_mut().ok_or(NoSuchContact)?;
                own.is_picked = is_on;
            }
            Some(key) => {
                let mut tips = person.tips.iter();
                let tip = tips.find(|tip| tip.key() == key).ok_or(NoSuchContact)?;
                if is_on == is_on_by_itself(tip) {
                    person.choices.turned.remove(key);
                } else {
                    person.choices.turned.insert(key.to_owned());
                }
            }
        }
        Ok(())
    }

    /// The contact to be filled in, with what was already accepted, and this suggestion too.
    pub(crate) fn fields(&mut self, id: &str, tip: Option<&str>) -> Result<Fields, NoSuchContact> {
        let person = self.person(id)?;
        if let Some(own) = &person.choices.own {
            return Ok(own.fields.clone());
        }
        let is_wanted = |own: &&Suggestion| person.is_on(own) || Some(own.key().as_str()) == tip;
        let wanted: Vec<Suggestion> = person.tips.iter().filter(is_wanted).cloned().collect();
        Ok(person.with(&wanted))
    }

    /// Keeps a contact as the person filled it in, if it can be written like that. One that is
    /// what the account has is not a change.
    pub(crate) fn fill_in(
        &mut self,
        id: &str,
        fields: Fields,
    ) -> Result<Result<(), ChangeError>, NoSuchContact> {
        let region = self.rules.region.clone();
        let person = self.person(id)?;
        let wanted = Wanted::Fields {
            fields: &fields,
            region: &region,
        };
        let card = &person.stored.card;
        let after = match wanted.apply(card) {
            Ok(after) => after,
            Err(error) => return Ok(Err(error)),
        };
        let is_change = after.to_string() != card.to_string();
        person.choices.own = is_change.then(|| Own {
            fields: fields.tidy(),
            is_picked: true,
        });
        Ok(Ok(()))
    }

    /// Gives up what the person filled in. The suggestions come back.
    pub(crate) fn drop_own(&mut self, id: &str) -> Result<(), NoSuchContact> {
        self.person(id)?.choices.own = None;
        Ok(())
    }

    /// The contacts where only a person, or an AI, would find a company.
    pub(crate) fn for_ai(&self) -> Vec<(String, Fields)> {
        let people = self.people.iter().filter(|person| {
            let has_tip = person.tips.iter().any(|tip| tip.company.is_some());
            !has_tip && person.choices.own.is_none()
        });
        let people = people.map(|person| (person.id.clone(), Fields::of(&person.stored.card)));
        people
            .filter(|(_, own)| own.company.is_empty() && own.person().contains(' '))
            .collect()
    }

    /// Takes in what an AI said. Gives who got a suggestion.
    pub(crate) fn hear_ai(&mut self, found: Vec<(String, String)>) -> Vec<String> {
        let mut heard = Vec::new();
        for (id, company) in found {
            let Ok(person) = self.person(&id) else {
                continue;
            };
            if let Some(tip) = company_from_ai(&person.stored.card, &company) {
                // One name, one suggestion about it.
                person.tips.retain(|own| own.company.is_none());
                person.tips.push(tip);
                person.choices.from_ai = Some(company);
                heard.push(id);
            }
        }
        heard
    }

    /// Prepares everything that the person chose.
    pub(crate) fn propose(&mut self) -> Result<&ChangePlan, ChangeError> {
        let region = &self.rules.region;
        let chosen = self.people.iter().filter_map(|person| {
            let own = person.choices.own.as_ref();
            let tips = person.tips.iter().filter(|tip| person.is_on(tip));
            let tips: Vec<Suggestion> = tips.cloned().collect();
            let has_changes = own.map_or(!tips.is_empty(), |own| own.is_picked);
            has_changes.then_some((person, own, tips))
        });
        let chosen: Vec<_> = chosen.collect();
        let accepted: Vec<Accepted<'_>> = chosen
            .iter()
            .map(|(person, own, tips)| Accepted {
                card: &person.stored,
                wanted: match own {
                    Some(own) => Wanted::Fields {
                        fields: &own.fields,
                        region,
                    },
                    None => Wanted::Suggestions(tips),
                },
            })
            .collect();
        let plan = ChangePlan::new(&accepted)?;
        Ok(self.plan.insert(plan))
    }

    /// Prepares going back to the cards of a copy, and says how many are not in the account.
    pub(crate) fn propose_copy(
        &mut self,
        copy: &[Card],
    ) -> Result<(&ChangePlan, usize), ChangeError> {
        let (plan, gone) = ChangePlan::restore(copy, &self.stored())?;
        Ok((self.plan.insert(plan), gone))
    }

    /// How many contacts are not as in a copy.
    pub(crate) fn differ_from(&self, copy: &[Card]) -> usize {
        match ChangePlan::restore(copy, &self.stored()) {
            Ok((plan, _)) => plan.changes().len(),
            Err(_) => 0,
        }
    }

    fn stored(&self) -> Vec<StoredCard> {
        self.people.iter().map(|own| own.stored.clone()).collect()
    }
}

impl Person {
    fn new(stored: StoredCard) -> Self {
        let id = Sha256::digest(stored.id.as_str().as_bytes());
        let id = id.iter().take(8).map(|byte| format!("{byte:02x}"));
        Self {
            id: id.collect(),
            stored,
            tips: Vec::new(),
            choices: Choices::default(),
        }
    }

    /// What the person said about the suggestions goes on, and the ones that do not exist any more
    /// make no difference. What they filled in is only good while the contact says the same.
    fn keep_from(&mut self, old: Self, lost: &mut Vec<String>) {
        self.choices = old.choices;
        if self.stored.card.to_string() != old.stored.card.to_string()
            && let Some(own) = self.choices.own.take()
            && !Fields::of(&self.stored.card).is_same(&own.fields)
        {
            lost.push(self.stored.card.full_name());
        }
    }

    fn look(&mut self, rules: &PhoneRules, companies: &Companies) {
        let card = &self.stored.card;
        self.tips = suggestions(card, rules, companies);
        if self.tips.iter().all(|tip| tip.company.is_none()) {
            let company = self.choices.from_ai.as_ref();
            let tip = company.and_then(|company| company_from_ai(card, company));
            self.tips.extend(tip);
        }
    }

    fn is_on(&self, tip: &Suggestion) -> bool {
        is_on_by_itself(tip) != self.choices.turned.contains(&tip.key())
    }

    fn with(&self, tips: &[Suggestion]) -> Fields {
        let card = &self.stored.card;
        // They were made for this same card, so there is nothing to refuse.
        let after = Wanted::Suggestions(tips).apply(card);
        Fields::of(after.as_ref().unwrap_or(card))
    }

    /// The contact as it would be written, or `None` when the person wants it as it is.
    fn after(&self) -> Option<Fields> {
        if let Some(own) = &self.choices.own {
            return own.is_picked.then(|| own.fields.clone());
        }
        let tips = self.tips.iter().filter(|tip| self.is_on(tip));
        let tips: Vec<Suggestion> = tips.cloned().collect();
        (!tips.is_empty()).then(|| self.with(&tips))
    }

    /// What the person filled in takes the place of every suggestion.
    fn tip_views(&self) -> Vec<TipView> {
        if self.choices.own.is_some() {
            return Vec::new();
        }
        let tips = self.tips.iter().map(|tip| TipView {
            id: tip.key(),
            reason: tip.reason,
            before: tip.before.clone(),
            after: tip.after.clone(),
            company: tip.company.clone(),
            is_guess: tip.is_guess,
            is_on: self.is_on(tip),
        });
        tips.collect()
    }
}

/// A guess waits for somebody to look at it.
fn is_on_by_itself(tip: &Suggestion) -> bool {
    !tip.is_guess
}

/// What to call a contact, which may have only a phone.
pub(crate) fn shown(card: &Card, fields: &Fields) -> String {
    let name = card.full_name();
    let mut others = fields.phones.iter().chain(&fields.emails);
    if name.is_empty() {
        let first = others.next().map(|own| own.value.clone());
        first.unwrap_or_default()
    } else {
        name
    }
}

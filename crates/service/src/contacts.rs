//! The contacts of an account: entering, reading, choosing, writing and going back to a copy.
//!
//! The rules are in [`griddo_contacts`]: nothing here writes a card without the fingerprint of what
//! the person approved.

use std::{
    collections::BTreeSet,
    fmt,
    ops::ControlFlow,
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
};

use async_trait::async_trait;
use griddo_ai::ApiKey;
use griddo_contacts::{
    AccountError, CardId, ChangeError, ContactAccount, CopyStore, Fields, PhoneRules, copies::Copy,
    label::known_labels, write, write::ChangeStep, write::Fate,
};
use griddo_contacts_icloud::{AddressBook, AppPassword, Login, Options, Server};
use griddo_simulator::SimulatedAccount;
use serde::Deserialize;
use tokio::sync::MappedMutexGuard;

use crate::{
    agenda::{Agenda, NoSuchContact, shown},
    contact_view::{
        ContactCopies, ContactCopyView, ContactView, ContactsDoor, ContactsPlan, ContactsView,
        ContactsWritten, PlannedContact, TipPick,
    },
    event::{ContactsStep, Event},
    failure::{Failure, ServiceError},
    service::{Change, Service, now},
    settings::ContactSettings,
    vault::Vault,
};

/// Where a person asks Apple for a password that is only for one app.
pub const PASSWORD_PAGE: &str = "https://account.apple.com";

/// The way to the accounts.
#[async_trait]
pub trait AddressBooks: fmt::Debug + Send + Sync {
    async fn enter(
        &self,
        login: Login,
        settings: &ContactSettings,
    ) -> Result<Arc<dyn ContactAccount>, AccountError>;
}

/// The accounts of Apple.
#[derive(Clone, Copy, Debug, Default)]
pub struct ICloud;

#[async_trait]
impl AddressBooks for ICloud {
    async fn enter(
        &self,
        login: Login,
        settings: &ContactSettings,
    ) -> Result<Arc<dyn ContactAccount>, AccountError> {
        let options = Options {
            timeout: settings.timeout(),
            batch: settings.batch as usize,
        };
        let book = AddressBook::open(settings.server()?, login, options).await?;
        Ok(Arc::new(book))
    }
}

#[async_trait]
impl AddressBooks for SimulatedAccount {
    async fn enter(
        &self,
        login: Login,
        _settings: &ContactSettings,
    ) -> Result<Arc<dyn ContactAccount>, AccountError> {
        Ok(Arc::new(Self::enter(self, &login.email).await?))
    }
}

/// What the person typed to enter.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TypedLogin {
    pub email: String,
    pub password: String,
}

impl TypedLogin {
    fn read(&self) -> Result<Login, ServiceError> {
        let email = self.email.trim();
        if !email.contains('@') || email.contains(char::is_whitespace) {
            return Err(ServiceError::BadEmail);
        }
        let password = AppPassword::new(&self.password).ok_or(ServiceError::NotAppPassword)?;
        Ok(Login {
            email: email.to_owned(),
            password,
        })
    }
}

/// It has the password.
impl fmt::Debug for TypedLogin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TypedLogin(…)")
    }
}

/// Both parts go together in the vault, so that the e-mail is not in any file.
fn secret_of(login: &Login) -> Option<ApiKey> {
    ApiKey::new(&format!("{}\n{}", login.email, login.password.reveal()))
}

fn login_of(secret: &ApiKey) -> Option<Login> {
    let (email, password) = secret.reveal().split_once('\n')?;
    Some(Login {
        email: email.to_owned(),
        password: AppPassword::new(password)?,
    })
}

impl Service {
    /// What there is to enter with. The password never comes back from here.
    pub async fn contacts_door(&self) -> Result<ContactsDoor, Failure> {
        let secret = self.key_of(self.chosen().contacts.vault_name()).await;
        let can_keep = secret.is_ok();
        let login = secret.ok().flatten().as_ref().and_then(login_of);
        Ok(ContactsDoor {
            kept: login.map(|login| login.email),
            can_keep,
        })
    }

    /// Enters an account and reads its contacts. Without a `login`, it is the one that was kept.
    ///
    /// A password that is not to be kept lasts until the program closes.
    pub async fn enter_contacts(
        &self,
        login: Option<TypedLogin>,
        keep: bool,
    ) -> Result<ContactsView, Failure> {
        self.enough_contacts.store(false, Ordering::Relaxed);
        let settings = self.chosen().contacts;
        let name = settings.vault_name();
        let work = async {
            self.tell_contacts(ContactsStep::Entering);
            let typed = login.as_ref().map(TypedLogin::read).transpose()?;
            let login = match &typed {
                Some(login) => login.clone(),
                None => {
                    let secret = self.key_of(name.clone()).await?;
                    let login = secret.as_ref().and_then(login_of);
                    login.ok_or(ServiceError::NoLogin)?
                }
            };
            let account = self.address_books.enter(login, &settings).await?;
            if let Some(secret) = typed.as_ref().and_then(secret_of) {
                self.remember(name.clone(), secret, keep).await?;
            }
            self.read_account(account).await
        };
        self.unless_enough(work).await
    }

    async fn remember(&self, name: String, secret: ApiKey, keep: bool) -> Result<(), Failure> {
        if keep {
            let (kept, key) = (name.clone(), secret.clone());
            let kept = self.ask_vault(move |vault| vault.set(&kept, &key)).await;
            if kept.is_ok() {
                self.passing_keys.forget(&name)?;
                return Ok(());
            }
            // The person is inside already, and will be asked again another day.
            tracing::warn!("the password of the contacts could not be kept");
        } else {
            let old = name.clone();
            // Without a password manager there is nothing kept to forget.
            drop(self.ask_vault(move |vault| vault.forget(&old)).await);
        }
        Ok(self.passing_keys.set(&name, &secret)?)
    }

    /// Reads the open account again. What the person chose goes on where it still makes sense.
    pub async fn read_contacts(&self) -> Result<ContactsView, Failure> {
        self.enough_contacts.store(false, Ordering::Relaxed);
        let account = self.agenda().await?.account.clone();
        self.unless_enough(self.read_account(account)).await
    }

    async fn read_account(
        &self,
        account: Arc<dyn ContactAccount>,
    ) -> Result<ContactsView, Failure> {
        let progress = |number, total| self.tell_contacts(ContactsStep::Reading { number, total });
        let contents = account.read(&progress).await?;
        self.tell_contacts(ContactsStep::Looking);
        let mut open = self.agenda.lock().await;
        let rules = self.chosen().contacts.rules();
        let mut agenda = Agenda::new(account, contents, rules);
        if let Some(old) = open.take()
            && old.account.owner() == agenda.account.owner()
        {
            agenda.keep_from(old);
        }
        self.show_contacts(open.insert(agenda))
    }

    /// The open account, as it was read.
    pub async fn contacts(&self) -> Result<Option<ContactsView>, Failure> {
        match self.agenda().await {
            Ok(mut agenda) => Ok(Some(self.show_contacts(&mut agenda)?)),
            Err(ServiceError::NoAccount) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Closes the account and forgets its password. The copies stay.
    pub async fn leave_contacts(&self) -> Result<(), Failure> {
        let name = self.chosen().contacts.vault_name();
        *self.agenda.lock().await = None;
        self.passing_keys.forget(&name)?;
        // Without a password manager there is nothing kept to forget.
        drop(self.ask_vault(move |vault| vault.forget(&name)).await);
        Ok(())
    }

    fn show_contacts(&self, agenda: &mut Agenda) -> Result<ContactsView, Failure> {
        let account = agenda.account.owner().to_owned();
        Ok(ContactsView {
            contacts: agenda.everybody(),
            repeated: agenda.repeated(),
            unreadable: agenda.unreadable,
            without_area_code: agenda.without_area_code(),
            labels: known_labels(),
            copies: self.contact_copies.list(&account)?.len(),
            lost_edits: std::mem::take(&mut agenda.lost_edits),
            account,
        })
    }

    /// Says yes or no to some suggestions.
    pub async fn pick_tips(
        &self,
        picks: Vec<TipPick>,
        is_on: bool,
    ) -> Result<Vec<ContactView>, Failure> {
        let mut agenda = self.agenda().await?;
        for TipPick { contact, tip } in &picks {
            agenda.pick(contact, tip.as_deref(), is_on)?;
        }
        let ids: Vec<String> = picks.into_iter().map(|pick| pick.contact).collect();
        Ok(agenda.some(&ids))
    }

    /// A contact ready to be filled in: with what was accepted, and with this suggestion too.
    pub async fn contact_fields(&self, id: String, tip: Option<String>) -> Result<Fields, Failure> {
        Ok(self.agenda().await?.fields(&id, tip.as_deref())?)
    }

    /// Takes in a contact as the person filled it in. Nothing goes to the account yet.
    pub async fn edit_contact(&self, id: String, fields: Fields) -> Result<ContactView, Failure> {
        let mut agenda = self.agenda().await?;
        agenda.fill_in(&id, fields)??;
        one_of(&agenda, id)
    }

    /// Gives up what the person filled in, and the suggestions come back.
    pub async fn drop_contact_edit(&self, id: String) -> Result<ContactView, Failure> {
        let mut agenda = self.agenda().await?;
        agenda.drop_own(&id)?;
        one_of(&agenda, id)
    }

    /// Puts the same company in some contacts.
    pub async fn fill_company(
        &self,
        ids: Vec<String>,
        company: String,
    ) -> Result<Vec<ContactView>, Failure> {
        let mut agenda = self.agenda().await?;
        for id in &ids {
            let fields = agenda.fields(id, None)?;
            let fields = griddo_contacts::company::with_company(&fields, &company);
            agenda.fill_in(id, fields)??;
        }
        Ok(agenda.some(&ids))
    }

    /// Prepares everything that was chosen for the person to say yes or no.
    pub async fn plan_contacts(&self) -> Result<ContactsPlan, Failure> {
        let mut agenda = self.agenda().await?;
        agenda.propose()?;
        self.show_plan(&agenda, 0)
    }

    pub async fn contact_copies(&self) -> Result<ContactCopies, Failure> {
        let agenda = self.agenda().await?;
        let owner = agenda.account.owner();
        let copies = self.contact_copies.list(owner)?;
        let look = |copy: Copy| match self.contact_copies.read(owner, &copy.id) {
            Ok(cards) => ContactCopyView {
                copy,
                names: cards
                    .iter()
                    .map(|card| shown(card, &Fields::of(card)))
                    .collect(),
                different: agenda.differ_from(&cards),
                is_damaged: false,
            },
            Err(_) => ContactCopyView {
                copy,
                names: Vec::new(),
                different: 0,
                is_damaged: true,
            },
        };
        Ok(ContactCopies {
            folder: self.contact_copies.folder_of(owner).display().to_string(),
            copies: copies.into_iter().map(look).collect(),
        })
    }

    /// Where the copies of the open account are. It only exists after the first one.
    pub async fn contact_copies_folder(&self) -> Result<PathBuf, Failure> {
        let agenda = self.agenda().await?;
        Ok(self.contact_copies.folder_of(agenda.account.owner()))
    }

    /// Prepares going back to a copy, for the person to say yes or no.
    pub async fn plan_contact_copy(&self, id: String) -> Result<ContactsPlan, Failure> {
        let mut agenda = self.agenda().await?;
        let copy = self.contact_copies.read(agenda.account.owner(), &id)?;
        let (_, gone) = agenda.propose_copy(&copy)?;
        self.show_plan(&agenda, gone)
    }

    fn show_plan(&self, agenda: &Agenda, gone: usize) -> Result<ContactsPlan, Failure> {
        // Here and not when the writing starts, which may be after the person asks it to stop.
        self.enough_contacts.store(false, Ordering::Relaxed);
        let plan = agenda.plan.as_ref().ok_or(ChangeError::NothingChanges)?;
        let contacts = plan.changes().iter().filter_map(|change| {
            let before = Fields::of(change.before());
            Some(PlannedContact {
                id: agenda.id_of(change.id())?,
                name: shown(change.before(), &before),
                after: Fields::of(change.after()),
                before,
            })
        });
        Ok(ContactsPlan {
            fingerprint: plan.fingerprint().to_owned(),
            contacts: contacts.collect(),
            gone,
        })
    }

    /// Writes the plan that the person approved, which is the one with this fingerprint. The yes is
    /// good for one time.
    pub async fn write_contacts(&self, fingerprint: String) -> Result<ContactsWritten, Failure> {
        let mut agenda = self.agenda().await?;
        let plan = agenda.plan.take().ok_or(ChangeError::NotApproved)?;
        let approved = plan.approve(&fingerprint)?;
        let progress = |step| {
            let is_a_turn = matches!(step, ChangeStep::Writing { .. });
            if is_a_turn && self.enough_contacts.load(Ordering::Relaxed) {
                return ControlFlow::Break(());
            }
            self.tell_contacts(ContactsStep::Writing { step });
            ControlFlow::Continue(())
        };
        let (account, patience) = (agenda.account.clone(), self.chosen().contacts.patience());
        let copies: &CopyStore = &self.contact_copies;
        let change = Change::begin(&self.changing);
        let report = write::write(&*account, copies, approved, patience, now(), &progress).await?;
        let ids: Vec<CardId> = report.cards.iter().map(|card| card.id.clone()).collect();
        let now = account.read_some(&ids).await;
        drop(change);
        let now = match now {
            Ok(now) => {
                let overtaken = report.cards.iter();
                let overtaken = overtaken.filter(|card| card.fate == Fate::Overtaken);
                let overtaken = overtaken.map(|card| card.id.clone()).collect();
                agenda.see_written(&ids.into_iter().collect(), now, &overtaken);
                Some(self.show_contacts(&mut agenda)?)
            }
            Err(_) => None,
        };
        Ok(ContactsWritten {
            fates: report.cards.into_iter().map(|card| card.fate).collect(),
            copy: report.copy,
            stopped_by: report.stopped_by.map(|error| error.code().to_owned()),
            now,
        })
    }

    /// Lets the writing going on finish the contact of the moment and leave the others alone. A
    /// reading ends at once.
    pub async fn stop_contacts(&self) -> Result<(), Failure> {
        self.enough_contacts.store(true, Ordering::Relaxed);
        self.contacts_given_up.notify_waiters();
        Ok(())
    }

    async fn unless_enough<T>(
        &self,
        work: impl Future<Output = Result<T, Failure>>,
    ) -> Result<T, Failure> {
        tokio::select! {
            result = work => result,
            () = self.contacts_given_up.notified() => Err(ServiceError::Cancelled.into()),
        }
    }

    /// The open account. Requests that change it wait for one another here.
    pub(crate) async fn agenda(&self) -> Result<MappedMutexGuard<'_, Agenda>, ServiceError> {
        let agenda = self.agenda.lock().await;
        let mut agenda = tokio::sync::MutexGuard::try_map(agenda, Option::as_mut)
            .map_err(|_| ServiceError::NoAccount)?;
        // The settings are saved without waiting for a writing to end, so this is where the
        // account hears of them.
        agenda.set_rules(self.chosen().contacts.rules());
        Ok(agenda)
    }

    fn tell_contacts(&self, step: ContactsStep) {
        self.tell(Event::Contacts { step });
    }
}

fn one_of(agenda: &Agenda, id: String) -> Result<ContactView, Failure> {
    let contact = agenda.some(&[id]).pop();
    Ok(contact.ok_or(NoSuchContact)?)
}

impl ContactSettings {
    fn rules(&self) -> PhoneRules {
        let area_code = self.area_code.trim();
        PhoneRules {
            region: self.region.clone(),
            area_code: (!area_code.is_empty()).then(|| area_code.to_owned()),
        }
    }

    /// Where the chosen server is, or the one of Apple.
    pub(crate) fn server(&self) -> Result<Server, AccountError> {
        match self.address.trim() {
            "" => Server::icloud(),
            address => Server::at(address),
        }
    }

    /// The name of the password in the vault. It is only good for the server that it was given for.
    fn vault_name(&self) -> String {
        let address = url::Url::parse(self.address.trim());
        match address {
            Ok(address) => format!("contacts:{}", address.origin().ascii_serialization()),
            Err(_) => "contacts:icloud".to_owned(),
        }
    }
}

/// The ones to look at after a write.
pub(crate) type Cards = BTreeSet<CardId>;

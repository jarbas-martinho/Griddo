//! The contacts of an account, from entering to going back.

#![allow(clippy::unwrap_used)]

mod common;

use std::{collections::BTreeMap, fs, time::Duration};

use common::Desk;
use griddo_ai::AiSettings;
use griddo_contacts::{suggest::Reason, write::ChangeStep, write::Fate};
use griddo_service::{
    ContactSettings, ContactView, ContactsStep, ContactsView, ContactsWritten, Event, Service,
    Settings, TipPick, TypedLogin, Vault,
};
use griddo_simulator::AccountFault;
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

const EMAIL: &str = "lia@example.com";
const PASSWORD: &str = "abcd-efgh-ijkl-mnop";
const IN_THE_VAULT: &str = "contacts:icloud";

fn typed(email: &str, password: &str) -> Option<TypedLogin> {
    Some(TypedLogin {
        email: email.to_owned(),
        password: password.to_owned(),
    })
}

async fn enter(service: &Service) -> ContactsView {
    let login = typed(EMAIL, PASSWORD);
    service.enter_contacts(login, false).await.unwrap()
}

async fn now(service: &Service) -> ContactsView {
    service.contacts().await.unwrap().unwrap()
}

fn named<'a>(contacts: &'a ContactsView, name: &str) -> &'a ContactView {
    let mut contacts = contacts.contacts.iter();
    contacts.find(|contact| contact.name == name).unwrap()
}

/// Leaves only these contacts with something to write.
async fn pick_only(service: &Service, names: &[&str]) {
    let contacts = now(service).await;
    for (is_on, is_wanted) in [(false, false), (true, true)] {
        let chosen = contacts.contacts.iter();
        let chosen = chosen.filter(|own| names.contains(&&*own.name) == is_wanted);
        let picks = chosen.flat_map(|own| {
            let tips = own.tips.iter().map(|tip| TipPick {
                contact: own.id.clone(),
                tip: Some(tip.id.clone()),
            });
            tips.collect::<Vec<TipPick>>()
        });
        service.pick_tips(picks.collect(), is_on).await.unwrap();
    }
}

async fn write(service: &Service) -> ContactsWritten {
    let plan = service.plan_contacts().await.unwrap();
    service.write_contacts(plan.fingerprint).await.unwrap()
}

async fn save(service: &Service, contacts: ContactSettings) {
    let settings = Settings {
        contacts,
        ..Settings::default()
    };
    service.save_settings(settings).await.unwrap();
}

fn impatient() -> ContactSettings {
    ContactSettings {
        reads: 1,
        wait_ms: 50,
        ..ContactSettings::default()
    }
}

#[tokio::test]
async fn a_kept_password_opens_the_account_another_day_and_never_comes_back() {
    let desk = Desk::new();
    let door = desk.service.contacts_door().await.unwrap();
    assert_eq!((door.kept, door.can_keep), (None, true));

    let login = typed(&format!(" {EMAIL} "), PASSWORD);
    let contacts = desk.service.enter_contacts(login, true).await.unwrap();

    assert_eq!(contacts.account, EMAIL);
    assert!(!serde_json::to_string(&contacts).unwrap().contains(PASSWORD));
    let another_day = desk.restarted();
    let door = another_day.contacts_door().await.unwrap();
    assert_eq!(door.kept.as_deref(), Some(EMAIL));
    another_day.enter_contacts(None, true).await.unwrap();

    another_day.leave_contacts().await.unwrap();
    assert!(another_day.contacts().await.unwrap().is_none());
    assert_eq!(another_day.contacts_door().await.unwrap().kept, None);
    assert_eq!(desk.vault.get(IN_THE_VAULT).unwrap(), None);
}

#[tokio::test]
async fn a_password_can_last_only_until_the_app_closes() {
    let desk = Desk::new();
    let login = typed("old@example.com", PASSWORD);
    desk.service.enter_contacts(login, true).await.unwrap();

    enter(&desk.service).await;

    let door = desk.service.contacts_door().await.unwrap();
    assert_eq!(door.kept.as_deref(), Some(EMAIL));
    let door = desk.restarted().contacts_door().await.unwrap();
    assert_eq!(door.kept, None);
}

#[tokio::test]
async fn only_what_opens_the_account_is_kept() {
    let desk = Desk::new();
    let failed = async |login| {
        let answer = desk.service.enter_contacts(login, true).await;
        answer.unwrap_err().code
    };

    assert_eq!(failed(None).await, "contacts.noLogin");
    assert_eq!(failed(typed("lia", PASSWORD)).await, "contacts.badEmail");
    let own = typed(EMAIL, "the password of everything");
    assert_eq!(failed(own).await, "contacts.notAppPassword");
    desk.account.set_faults(vec![AccountFault::RefusesPassword]);
    let refused = typed(EMAIL, PASSWORD);
    assert_eq!(failed(refused).await, "account.wrongPassword");

    assert_eq!(desk.vault.get(IN_THE_VAULT).unwrap(), None);
    assert!(desk.service.contacts().await.unwrap().is_none());
    let plan = desk.service.plan_contacts().await;
    assert_eq!(plan.unwrap_err().code, "contacts.noAccount");
}

#[tokio::test]
async fn tells_how_the_reading_goes_and_can_be_stopped() {
    let desk = Desk::new();
    let mut news = desk.service.events();

    let contacts = enter(&desk.service).await;

    let mut steps = Vec::new();
    while let Ok(event) = news.try_recv() {
        if let Event::Contacts { step } = event {
            steps.push(step);
        }
    }
    let total = desk.account.cards().len();
    assert_eq!(steps[0], ContactsStep::Entering);
    assert_eq!(steps[1], ContactsStep::Reading { number: 0, total });
    let last = ContactsStep::Reading {
        number: total,
        total,
    };
    assert_eq!(steps[steps.len() - 2..], [last, ContactsStep::Looking]);
    // The three lists are not contacts.
    assert_eq!(contacts.contacts.len(), total - 3);

    desk.account.set_delay(Duration::from_secs(60));
    let service = desk.service.clone();
    let reading = tokio::spawn(async move { service.read_contacts().await });
    while !matches!(news.recv().await, Ok(Event::Contacts { .. })) {}
    desk.service.stop_contacts().await.unwrap();
    assert_eq!(reading.await.unwrap().unwrap_err().code, "ai.cancelled");
    assert_eq!(now(&desk.service).await, contacts);
}

#[tokio::test]
async fn guesses_start_without_the_yes_of_the_person() {
    let desk = Desk::new();

    let contacts = enter(&desk.service).await;

    let tips = contacts.contacts.iter().flat_map(|own| &own.tips);
    let (guesses, sure): (Vec<_>, Vec<_>) = tips.partition(|tip| tip.is_guess);
    assert!(!guesses.is_empty() && !sure.is_empty());
    assert!(guesses.iter().all(|tip| !tip.is_on));
    assert!(sure.iter().all(|tip| tip.is_on));
    assert_eq!(contacts.repeated.len(), 2);
    let bruno = named(&contacts, "Bruno Teles");
    let after = bruno.after.as_ref().unwrap();
    assert_eq!(bruno.now.phones[0].value, "61 90000-0031");
    assert_eq!(after.phones[0].value, "+55 61 90000-0031");
    assert!(!contacts.labels.is_empty());
}

#[tokio::test]
async fn the_area_code_of_the_person_completes_the_phones() {
    let desk = Desk::new();
    let contacts = enter(&desk.service).await;
    assert!(contacts.without_area_code > 0);
    assert!(named(&contacts, "Marcos Vidal").tips.is_empty());

    let settings = ContactSettings {
        area_code: " (61) ".to_owned(),
        ..ContactSettings::default()
    };
    save(&desk.service, settings).await;

    let contacts = now(&desk.service).await;
    assert_eq!(contacts.without_area_code, 0);
    let tip = &named(&contacts, "Marcos Vidal").tips[0];
    assert_eq!(tip.reason, Reason::AreaCode);
    assert_eq!(tip.after, "+55 61 90000-0116");
    assert!(!tip.is_on);
}

#[tokio::test]
async fn writes_what_was_approved_once_and_after_a_copy() {
    let desk = Desk::new();
    enter(&desk.service).await;
    pick_only(&desk.service, &["Bruno Teles"]).await;
    let plan = desk.service.plan_contacts().await.unwrap();
    assert_eq!(plan.contacts.len(), 1);
    assert_eq!(plan.contacts[0].name, "Bruno Teles");

    let other = desk.service.write_contacts("something else".into()).await;
    assert_eq!(other.unwrap_err().code, "contacts.notApproved");
    let used = desk.service.write_contacts(plan.fingerprint).await;
    assert_eq!(used.unwrap_err().code, "contacts.notApproved");
    let written = write(&desk.service).await;

    assert_eq!(written.fates, [Fate::Changed]);
    assert_eq!(written.copy.unwrap().cards, 1);
    assert_eq!(written.stopped_by, None);
    let contacts = written.now.unwrap();
    let bruno = named(&contacts, "Bruno Teles");
    assert_eq!(bruno.now.phones[0].value, "+55 61 90000-0031");
    assert!(bruno.tips.is_empty() && bruno.after.is_none());
    assert_eq!(contacts.copies, 1);
}

#[tokio::test]
async fn a_choice_takes_back_what_was_approved() {
    let desk = Desk::new();
    let contacts = enter(&desk.service).await;
    let plan = desk.service.plan_contacts().await.unwrap();

    let id = named(&contacts, "Bruno Teles").id.clone();
    desk.service.contact_fields(id, None).await.unwrap();

    let old = desk.service.write_contacts(plan.fingerprint).await;
    assert_eq!(old.unwrap_err().code, "contacts.notApproved");
}

#[tokio::test]
async fn a_contact_filled_in_takes_the_place_of_the_suggestions() {
    let desk = Desk::new();
    let contacts = enter(&desk.service).await;
    let davi = named(&contacts, "davi nogueira").id.clone();
    let mut fields = desk
        .service
        .contact_fields(davi.clone(), None)
        .await
        .unwrap();
    assert_eq!(fields.first, "Davi", "what was accepted comes along");
    fields.job = " Fotógrafo ".to_owned();

    let edited = desk
        .service
        .edit_contact(davi.clone(), fields.clone())
        .await;

    let edited = edited.unwrap();
    assert!(edited.is_edited && edited.is_picked);
    assert_eq!(edited.after.unwrap().job, "Fotógrafo");
    fields.phones[0].value = "not a phone".repeat(400);
    fields.phones[0].line = Some(999);
    let wrong = desk.service.edit_contact(davi.clone(), fields).await;
    assert_eq!(wrong.unwrap_err().code, "contacts.cardChanged");

    pick_only(&desk.service, &[]).await;
    let written = write(&desk.service).await;
    assert_eq!(written.fates, [Fate::Changed]);
    let contacts = written.now.unwrap();
    let davi = named(&contacts, "Davi Nogueira");
    assert_eq!(davi.now.job, "Fotógrafo");
    assert!(!davi.is_edited);
    assert!(contacts.lost_edits.is_empty());
}

#[tokio::test]
async fn an_edit_can_be_left_for_later_or_given_up() {
    let desk = Desk::new();
    let contacts = enter(&desk.service).await;
    pick_only(&desk.service, &[]).await;
    let id = named(&contacts, "André Pires").id.clone();
    let mut fields = named(&contacts, "André Pires").now.clone();
    fields.nickname = "Dedé".to_owned();
    let service = &desk.service;
    service.edit_contact(id.clone(), fields).await.unwrap();

    let pick = TipPick {
        contact: id.clone(),
        tip: None,
    };
    let left = service.pick_tips(vec![pick], false).await.unwrap();
    assert!(left[0].is_edited && !left[0].is_picked);
    let plan = service.plan_contacts().await;
    assert_eq!(plan.unwrap_err().code, "contacts.nothingChanges");

    let back = service.drop_contact_edit(id).await.unwrap();
    assert!(!back.is_edited && back.after.is_none());
}

#[tokio::test]
async fn a_company_goes_to_many_at_once() {
    let desk = Desk::new();
    let contacts = enter(&desk.service).await;
    let names = ["Aline Nortelar", "André Pires"];
    let ids = names.map(|name| named(&contacts, name).id.clone()).to_vec();

    let filled = desk.service.fill_company(ids, " Nortelar ".into()).await;

    let filled = filled.unwrap();
    assert_eq!(filled.len(), 2);
    for contact in &filled {
        assert_eq!(contact.after.as_ref().unwrap().company, "Nortelar");
    }
    let aline = filled.iter().find(|own| own.name == names[0]).unwrap();
    let after = aline.after.as_ref().unwrap();
    assert_eq!((&*after.first, &*after.last), ("Aline", ""));
}

#[tokio::test]
async fn nothing_goes_over_what_changed_in_the_iphone() {
    let desk = Desk::new();
    save(&desk.service, impatient()).await;
    let contacts = enter(&desk.service).await;
    pick_only(&desk.service, &["Bruno Teles"]).await;
    let mut fields = named(&contacts, "André Pires").now.clone();
    fields.nickname = "Dedé".to_owned();
    let id = named(&contacts, "André Pires").id.clone();
    desk.service.edit_contact(id, fields).await.unwrap();
    let changes = AccountFault::ChangesFirst("André Pires".into());
    desk.account.set_faults(vec![changes]);

    let written = write(&desk.service).await;

    assert!(written.fates.contains(&Fate::Overtaken));
    assert!(written.fates.contains(&Fate::Changed));
    let contacts = written.now.unwrap();
    assert_eq!(named(&contacts, "André Pires").now.nickname, "");
}

#[tokio::test]
async fn without_the_internet_the_rest_waits_and_nothing_is_said_about_the_account() {
    let desk = Desk::new();
    save(&desk.service, impatient()).await;
    enter(&desk.service).await;
    pick_only(
        &desk.service,
        &["Bruno Teles", "davi nogueira", "Elisa Fontes"],
    )
    .await;
    desk.account
        .set_faults(vec![AccountFault::GoesAwayAfter(1)]);

    let written = write(&desk.service).await;

    assert_eq!(written.stopped_by.as_deref(), Some("account.unreachable"));
    assert!(written.now.is_none());
    assert_eq!(written.fates.last(), Some(&Fate::NotTried));
    assert!(!desk.service.is_changing());

    desk.account.set_faults(Vec::new());
    let contacts = desk.service.read_contacts().await.unwrap();
    assert!(named(&contacts, "Bruno Teles").tips.is_empty());
    let rest = desk.service.plan_contacts().await.unwrap();
    assert_eq!(rest.contacts.len(), written.fates.len() - 1);
}

#[tokio::test]
async fn stopping_ends_the_contact_of_the_moment_and_leaves_the_others() {
    let desk = Desk::new();
    enter(&desk.service).await;
    let plan = desk.service.plan_contacts().await.unwrap();
    let mut news = desk.service.events();
    desk.account.set_delay(Duration::from_millis(20));
    let service = desk.service.clone();
    let writing = tokio::spawn(async move { service.write_contacts(plan.fingerprint).await });

    let first = |event: &Event| {
        let step = ChangeStep::Writing {
            number: 1,
            total: plan.contacts.len(),
        };
        *event
            == Event::Contacts {
                step: ContactsStep::Writing { step },
            }
    };
    while !first(&news.recv().await.unwrap()) {}
    assert!(desk.service.is_changing());
    desk.service.stop_contacts().await.unwrap();

    let written = writing.await.unwrap().unwrap();
    let count = |fate: Fate| written.fates.iter().filter(|own| **own == fate).count();
    assert_eq!(count(Fate::Changed), 1);
    assert_eq!(count(Fate::NotTried), written.fates.len() - 1);
    assert_eq!(written.stopped_by, None);
}

#[tokio::test]
async fn the_settings_do_not_wait_for_the_writing_to_end() {
    let desk = Desk::new();
    enter(&desk.service).await;
    let plan = desk.service.plan_contacts().await.unwrap();
    let mut news = desk.service.events();
    desk.account.set_delay(Duration::from_millis(20));
    let service = desk.service.clone();
    let writing = tokio::spawn(async move { service.write_contacts(plan.fingerprint).await });
    news.recv().await.unwrap();

    let settings = ContactSettings {
        area_code: "61".to_owned(),
        ..ContactSettings::default()
    };
    save(&desk.service, settings).await;
    assert!(desk.service.is_changing());

    writing.await.unwrap().unwrap();
    assert_eq!(now(&desk.service).await.without_area_code, 0);
}

#[tokio::test]
async fn a_copy_takes_the_contacts_back() {
    let desk = Desk::new();
    enter(&desk.service).await;
    let before = desk.account.cards();
    pick_only(&desk.service, &["Bruno Teles", "davi nogueira"]).await;
    let written = write(&desk.service).await;
    let id = written.copy.unwrap().id;

    let copies = desk.service.contact_copies().await.unwrap();
    assert_eq!(copies.copies.len(), 1);
    let copy = &copies.copies[0];
    assert_eq!((copy.different, copy.is_damaged), (2, false));
    assert_eq!(copy.names, ["Bruno Teles", "davi nogueira"]);
    assert!(!copies.folder.contains(EMAIL));

    let plan = desk.service.plan_contact_copy(id).await.unwrap();
    assert_eq!((plan.contacts.len(), plan.gone), (2, 0));
    let back = desk.service.write_contacts(plan.fingerprint).await.unwrap();
    assert_eq!(back.fates, [Fate::Changed, Fate::Changed]);
    for (now, before) in desk.account.cards().iter().zip(&before) {
        assert_eq!(now.file_text(), before.file_text());
    }
    // Going back can also be undone.
    assert_eq!(back.now.unwrap().copies, 2);
}

#[tokio::test]
async fn a_damaged_copy_is_shown_and_does_not_go_back() {
    let desk = Desk::new();
    enter(&desk.service).await;
    pick_only(&desk.service, &["Bruno Teles"]).await;
    write(&desk.service).await;
    let folder = desk.service.contact_copies_folder().await.unwrap();
    for file in fs::read_dir(folder).unwrap() {
        let file = file.unwrap().path();
        if file.extension().is_some_and(|end| end == "vcf") {
            fs::write(file, "BEGIN:VCARD\r\nEND:VCARD\r\n").unwrap();
        }
    }

    let copies = desk.service.contact_copies().await.unwrap().copies;

    assert!(copies[0].is_damaged && copies[0].names.is_empty());
    let id = copies[0].copy.id.clone();
    let plan = desk.service.plan_contact_copy(id).await;
    assert_eq!(plan.unwrap_err().code, "contactCopy.damaged");
}

#[tokio::test]
async fn an_unsafe_address_is_not_saved() {
    let desk = Desk::new();
    for address in ["contacts.example.com", "http://contacts.example.com"] {
        let settings = Settings {
            contacts: ContactSettings {
                address: address.to_owned(),
                ..ContactSettings::default()
            },
            ..Settings::default()
        };
        let failure = desk.service.save_settings(settings).await.unwrap_err();
        assert_eq!(failure.code, "settings.badContactsAddress");
    }
}

/// The password of one server is never offered to another.
#[tokio::test]
async fn each_server_has_its_own_password() {
    let desk = Desk::new();
    let login = typed(EMAIL, PASSWORD);
    desk.service.enter_contacts(login, true).await.unwrap();

    let elsewhere = ContactSettings {
        address: "https://contacts.example.com/dav".to_owned(),
        ..ContactSettings::default()
    };
    save(&desk.service, elsewhere).await;

    assert_eq!(desk.service.contacts_door().await.unwrap().kept, None);
}

/// Provider, address and model in use.
async fn with_ai(desk: &Desk, answer: Value) -> MockServer {
    let server = MockServer::start().await;
    let reply = json!({
        "choices": [{
            "finish_reason": "stop",
            "message": { "role": "assistant", "content": answer.to_string() },
        }],
        "usage": { "prompt_tokens": 100, "completion_tokens": 20 },
    });
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(reply))
        .mount(&server)
        .await;
    let provider = "other".to_owned();
    let settings = Settings {
        ai: AiSettings {
            models: BTreeMap::from([(provider.clone(), "usual".to_owned())]),
            models_for_people: BTreeMap::from([(provider.clone(), "private".to_owned())]),
            addresses: BTreeMap::from([(provider.clone(), server.uri())]),
            provider,
            ..AiSettings::default()
        },
        ..Settings::default()
    };
    desk.service.save_settings(settings).await.unwrap();
    server
}

#[tokio::test]
async fn an_ai_only_sees_names_and_only_suggests() {
    let desk = Desk::new();
    enter(&desk.service).await;
    let _server = with_ai(&desk, json!({ "contacts": [] })).await;
    let question = desk.service.company_question().await.unwrap();
    assert_eq!(question.model.as_deref(), Some("private"));
    for private in ["90000", "@", "BDAY"] {
        assert!(!question.text.contains(private), "{private}");
    }
    let place = question
        .names
        .iter()
        .position(|name| name.contains("Pires"));
    let answer = json!({ "contacts": [
        { "number": place.unwrap() + 1, "name": "André Pires", "company": "Pires" },
        { "number": place.unwrap() + 2, "name": "Somebody Else", "company": "Else" },
    ] });
    let server = with_ai(&desk, answer).await;

    let found = desk.service.ask_companies().await.unwrap();

    assert_eq!((found.contacts.len(), found.tokens.input), (1, 100));
    let tip = &found.contacts[0].tips[0];
    assert_eq!(tip.company.as_ref().unwrap().name, "Pires");
    assert!(tip.is_guess && !tip.is_on);
    let sent = server.received_requests().await.unwrap();
    let sent: Value = sent[0].body_json().unwrap();
    assert_eq!(sent["messages"][1]["content"][0]["text"], question.text);
}

#[tokio::test]
async fn an_ai_that_keeps_what_it_gets_is_not_asked() {
    let desk = Desk::new();
    enter(&desk.service).await;
    let usual = desk.service.company_question().await.unwrap();
    assert_eq!(usual.model.as_deref(), Some("claude-sonnet-5-6"));

    let model = "claude-opus-5-6".to_owned();
    let settings = Settings {
        ai: AiSettings {
            models_for_people: BTreeMap::from([("anthropic".to_owned(), model)]),
            ..AiSettings::default()
        },
        ..Settings::default()
    };
    desk.service.save_settings(settings).await.unwrap();

    let refused = desk.service.company_question().await.unwrap_err();
    assert_eq!(refused.code, "ai.keepsData");
}

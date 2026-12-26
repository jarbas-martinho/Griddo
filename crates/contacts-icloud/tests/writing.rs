//! Writing to a pretend iCloud that keeps the cards, from the yes of the person to what stays there.

#![allow(clippy::unwrap_used)]

use std::{
    collections::BTreeMap,
    ops::ControlFlow,
    sync::{Arc, Mutex},
};

use griddo_contacts::{
    Accepted, AccountError, ApprovedCard, Card, CardId, ChangePlan, Companies, ContactAccount,
    CopyStore, PhoneRules, StoredCard, Wanted, suggestions,
    write::{Fate, Patience, write},
};
use griddo_contacts_icloud::{AddressBook, AppPassword, Login, Options, Server};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};

const BOOK: &str = "/1234/carddavhome/card/";
const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";
const PATIENCE: Patience = Patience {
    reads: 2,
    wait_ms: 0,
};

/// The cards by address, with how many times each one was written.
#[derive(Clone, Default)]
struct ICloud(Arc<Mutex<BTreeMap<String, (u32, String)>>>);

impl ICloud {
    async fn start(cards: &[(&str, String)]) -> (Self, MockServer) {
        let cards = cards
            .iter()
            .map(|(name, card)| (format!("{BOOK}{name}"), (1, card.clone())));
        let icloud = Self(Arc::new(Mutex::new(cards.collect())));
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(icloud.clone())
            .mount(&server)
            .await;
        (icloud, server)
    }

    fn card(&self, name: &str) -> (u32, String) {
        self.0.lock().unwrap()[&format!("{BOOK}{name}")].clone()
    }

    fn change(&self, name: &str, from: &str, to: &str) {
        let mut cards = self.0.lock().unwrap();
        let (version, card) = cards.get_mut(&format!("{BOOK}{name}")).unwrap();
        *version += 1;
        *card = card.replace(from, to);
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('\r', "&#13;")
}

fn response(link: &str, properties: &str) -> String {
    format!(
        "<response><href>{link}</href><propstat><prop>{properties}</prop><status>HTTP/1.1 200 OK</status></propstat></response>"
    )
}

impl Respond for ICloud {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let mut cards = self.0.lock().unwrap();
        let place = request.url.path();
        let body = String::from_utf8(request.body.clone()).unwrap();
        let etag = |version: &u32| format!("<getetag>\"{version}\"</getetag>");
        let answer = match (request.method.as_str(), place) {
            ("PROPFIND", "/") => response(
                place,
                "<current-user-principal><href>/1234/principal/</href></current-user-principal>",
            ),
            ("PROPFIND", "/1234/principal/") => response(
                place,
                &format!(
                    r#"<C:addressbook-home-set xmlns:C="{CARDDAV}"><href>/1234/carddavhome/</href></C:addressbook-home-set>"#
                ),
            ),
            ("PROPFIND", "/1234/carddavhome/") => response(
                BOOK,
                &format!(
                    r#"<resourcetype><collection/><C:addressbook xmlns:C="{CARDDAV}"/></resourcetype>"#
                ),
            ),
            ("PROPFIND", BOOK) => cards
                .iter()
                .map(|(link, (version, _))| response(link, &etag(version)))
                .collect(),
            ("REPORT", BOOK) => {
                let links = body
                    .split("<D:href>")
                    .skip(1)
                    .filter_map(|part| part.split('<').next());
                links
                    .map(|link| match cards.get(link) {
                        Some((version, card)) => response(
                            link,
                            &format!(r#"{}<C:address-data xmlns:C="{CARDDAV}">{}</C:address-data>"#, etag(version), escaped(card)),
                        ),
                        None => format!("<response><href>{link}</href><status>HTTP/1.1 404 Not Found</status></response>"),
                    })
                    .collect()
            }
            ("PUT", link) => {
                assert_eq!(
                    request.headers.get("content-type").unwrap(),
                    "text/vcard; charset=utf-8"
                );
                let approved = request.headers.get("if-match").unwrap().to_str().unwrap();
                let Some((version, card)) = cards.get_mut(link) else {
                    return ResponseTemplate::new(412);
                };
                if approved != format!("\"{version}\"") {
                    return ResponseTemplate::new(412);
                }
                *version += 1;
                *card = body;
                return ResponseTemplate::new(204);
            }
            other => panic!("nobody should ask for {other:?}"),
        };
        ResponseTemplate::new(207).set_body_string(format!(
            r#"<multistatus xmlns="DAV:">{answer}</multistatus>"#
        ))
    }
}

fn contact(name: &str) -> String {
    format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nN:;{name};;;\r\nFN:{name}\r\nTEL:11 90000-1234\r\nNOTE:a & b < c\r\nUID:{name}\r\nEND:VCARD\r\n"
    )
}

async fn enter(server: &MockServer) -> AddressBook {
    let login = Login {
        email: "lia@example.com".to_owned(),
        password: AppPassword::new("abcd-efgh-ijkl-mnop").unwrap(),
    };
    let server = Server::at(&server.uri()).unwrap();
    AddressBook::open(server, login, Options::default())
        .await
        .unwrap()
}

#[tokio::test]
async fn an_approved_change_reaches_the_account_and_comes_back_from_the_copy() {
    let (icloud, server) =
        ICloud::start(&[("ana.vcf", contact("Ana")), ("bia.vcf", contact("Bia"))]).await;
    let account = enter(&server).await;
    let cards = account.read(&|_, _| {}).await.unwrap().cards;
    let found: Vec<_> = cards
        .iter()
        .map(|own| suggestions(&own.card, &PhoneRules::default(), &Companies::default()))
        .collect();
    let accepted: Vec<Accepted<'_>> = cards
        .iter()
        .zip(&found)
        .map(|(card, suggestions)| Accepted {
            card,
            wanted: Wanted::Suggestions(suggestions),
        })
        .collect();
    let plan = ChangePlan::new(&accepted).unwrap();
    // While the person reads the plan, one of them changes in the iPhone.
    icloud.change("bia.vcf", "FN:Bia", "FN:Bia Lima");
    let folder = tempfile::tempdir().unwrap();
    let copies = CopyStore::new(folder.path());
    let now = datetime!(2026-12-26 12:00 UTC);
    let go_on = |_| ControlFlow::Continue(());

    let approved = plan.approve(plan.fingerprint()).unwrap();
    let report = write(&account, &copies, approved, PATIENCE, now, &go_on)
        .await
        .unwrap();

    let fates: Vec<Fate> = report.cards.into_iter().map(|card| card.fate).collect();
    assert_eq!(fates, [Fate::Changed, Fate::Overtaken]);
    let expected = contact("Ana").replace("TEL:11", "TEL:+55 11");
    assert_eq!(icloud.card("ana.vcf"), (2, expected));
    assert!(
        icloud
            .card("bia.vcf")
            .1
            .contains("FN:Bia Lima\r\nTEL:11 90000-1234")
    );

    let copy = copies
        .read(account.owner(), &report.copy.unwrap().id)
        .unwrap();
    let (back, gone) =
        ChangePlan::restore(&copy, &account.read(&|_, _| {}).await.unwrap().cards).unwrap();
    assert_eq!((back.changes().len(), gone), (1, 0));
    let approved = back.approve(back.fingerprint()).unwrap();
    let report = write(&account, &copies, approved, PATIENCE, now, &go_on)
        .await
        .unwrap();
    assert_eq!(report.cards[0].fate, Fate::Changed);
    assert_eq!(icloud.card("ana.vcf"), (3, contact("Ana")));
}

#[tokio::test]
async fn an_old_version_is_refused_and_nothing_is_created() {
    let (icloud, server) = ICloud::start(&[("ana.vcf", contact("Ana"))]).await;
    let account = enter(&server).await;
    let ana = account.read(&|_, _| {}).await.unwrap().cards.remove(0);
    let send = |id: CardId, version: &str| {
        let card = Card::read(&contact("Other")).unwrap();
        account.write_card(ApprovedCard::for_tests(id, version, &card))
    };
    let StoredCard { id, version, .. } = ana;
    let nobody = CardId::new(format!("{}{BOOK}nobody.vcf", server.uri()));

    assert_eq!(send(id.clone(), "\"7\"").await, Err(AccountError::Changed));
    assert_eq!(
        send(id.clone(), &format!("W/{version}")).await,
        Err(AccountError::NoVersion)
    );
    assert_eq!(
        send(nobody.clone(), &version).await,
        Err(AccountError::Changed)
    );
    assert_eq!(account.read_some(&[nobody]).await.unwrap().cards, []);
    assert_eq!(icloud.card("ana.vcf"), (1, contact("Ana")));
}

#[tokio::test]
async fn a_card_of_another_place_is_not_sent() {
    let (_, server) = ICloud::start(&[("ana.vcf", contact("Ana"))]).await;
    let account = enter(&server).await;
    let before = server.received_requests().await.unwrap().len();
    let card = Card::read(&contact("Ana")).unwrap();

    for place in [
        "https://example.com/1234/carddavhome/card/ana.vcf".to_owned(),
        format!("{}/9999/carddavhome/card/ana.vcf", server.uri()),
        format!("{}{BOOK}../../principal/", server.uri()),
        format!("{}{BOOK}", server.uri()),
    ] {
        let sent = ApprovedCard::for_tests(CardId::new(place.clone()), "\"1\"", &card);
        assert_eq!(
            account.write_card(sent).await,
            Err(AccountError::StrangeAddress),
            "{place}"
        );
    }
    assert_eq!(server.received_requests().await.unwrap().len(), before);
}

#[tokio::test]
async fn each_answer_to_a_card_has_its_name() {
    for (status, expected) in [
        (200, Ok(())),
        (400, Err(AccountError::Refused(400))),
        (401, Err(AccountError::WrongPassword)),
        (403, Err(AccountError::NotAllowed)),
        (404, Err(AccountError::Changed)),
        (413, Err(AccountError::Refused(413))),
        (429, Err(AccountError::Busy(None))),
        (500, Err(AccountError::Failed(500))),
        (507, Err(AccountError::Full)),
    ] {
        let (icloud, server) = ICloud::start(&[("ana.vcf", contact("Ana"))]).await;
        let account = enter(&server).await;
        server.reset().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(status))
            .mount(&server)
            .await;
        let card = Card::read(&icloud.card("ana.vcf").1).unwrap();
        let id = CardId::new(format!("{}{BOOK}ana.vcf", server.uri()));

        let sent = account
            .write_card(ApprovedCard::for_tests(id, "\"1\"", &card))
            .await;

        assert_eq!(sent, expected);
        assert_eq!(
            server.received_requests().await.unwrap().len(),
            1,
            "it goes only once"
        );
    }
}

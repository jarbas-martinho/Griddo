//! An account from entering to reading, with a pretend server that answers in the way of iCloud.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use griddo_contacts::{AccountError, ContactAccount, Contents};
use griddo_contacts_icloud::{AddressBook, AppPassword, Login, Options, Server};
use pretty_assertions::assert_eq;
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{method, path},
};

const PASSWORD: &str = "abcd-efgh-ijkl-mnop";
const BOOK: &str = "/1234/carddavhome/card/";

/// Made-up cards. The last one is a list, and the third one is not a card at all.
const CARDS: [(&str, &str); 4] = [
    (
        "ana.vcf",
        "BEGIN:VCARD\nVERSION:3.0\nFN:Ana &amp; Lia\nEND:VCARD\n",
    ),
    (
        "b%20c.vcf",
        "BEGIN:VCARD&#13;\nVERSION:3.0&#13;\nFN:Célia&#13;\nEND:VCARD&#13;\n",
    ),
    ("broken.vcf", "not a card"),
    (
        "list.vcf",
        "BEGIN:VCARD\nVERSION:3.0\nN:Family\nX-ADDRESSBOOKSERVER-KIND:group\nEND:VCARD\n",
    ),
];

fn login(password: &str) -> Login {
    Login {
        email: "lia@example.com".to_owned(),
        password: AppPassword::new(password).unwrap(),
    }
}

async fn enter(server: &MockServer, options: Options) -> Result<AddressBook, AccountError> {
    AddressBook::open(Server::at(&server.uri()).unwrap(), login(PASSWORD), options).await
}

fn answer(responses: &str) -> ResponseTemplate {
    ResponseTemplate::new(207).set_body_string(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><multistatus xmlns="DAV:">{responses}</multistatus>"#
    ))
}

fn response(link: &str, properties: &str) -> String {
    format!(
        r#"<response><href>{link}</href><propstat><prop>{properties}</prop><status>HTTP/1.1 200 OK</status></propstat><propstat><prop><displayname/></prop><status>HTTP/1.1 404 Not Found</status></propstat></response>"#
    )
}

/// Everything until the address book, which each test completes.
async fn server(home: Option<&str>) -> MockServer {
    let server = MockServer::start().await;
    let principal =
        "<current-user-principal><href>/1234/principal/</href></current-user-principal>";
    // iCloud answers with a whole address, because each account lives in a server of its own.
    let home = home.map_or(format!("{}/1234/carddavhome/", server.uri()), str::to_owned);
    let home = format!(
        r#"<addressbook-home-set xmlns="urn:ietf:params:xml:ns:carddav"><href xmlns="DAV:">{home}</href></addressbook-home-set>"#
    );
    let shelf = response(
        "/1234/carddavhome/",
        "<resourcetype><collection/></resourcetype>",
    ) + &response(
        BOOK,
        r#"<resourcetype><collection/><addressbook xmlns="urn:ietf:params:xml:ns:carddav"/></resourcetype><getetag>"b"</getetag>"#,
    );
    for (place, reply) in [
        ("/", response("/", principal)),
        ("/1234/principal/", response("/1234/principal/", &home)),
        ("/1234/carddavhome/", shelf),
    ] {
        Mock::given(method("PROPFIND"))
            .and(path(place))
            .respond_with(answer(&reply))
            .mount(&server)
            .await;
    }
    server
}

fn listed() -> String {
    let book = response(BOOK, "<resourcetype><collection/></resourcetype>");
    let cards = CARDS.iter().map(|(name, _)| {
        response(
            &format!("{BOOK}{name}"),
            "<resourcetype/><getetag>\"1\"</getetag>",
        )
    });
    book + &cards.collect::<String>()
}

async fn listing(server: &MockServer, reply: ResponseTemplate) {
    Mock::given(method("PROPFIND"))
        .and(path(BOOK))
        .respond_with(reply)
        .mount(server)
        .await;
}

/// Gives the cards that the request names, and says that the ones in `gone` do not exist.
async fn reading(server: &MockServer, gone: &'static [&'static str]) {
    Mock::given(method("REPORT"))
        .and(path(BOOK))
        .respond_with(move |request: &Request| {
            let asked = String::from_utf8(request.body.clone()).unwrap();
            let cards = CARDS.iter().filter(|(name, _)| asked.contains(name));
            let cards = cards.map(|(name, card)| {
                if gone.contains(name) {
                    return format!("<response><href>{BOOK}{name}</href><status>HTTP/1.1 404 Not Found</status></response>");
                }
                response(
                    &format!("{BOOK}{name}"),
                    &format!(r#"<getetag>"1"</getetag><address-data xmlns="urn:ietf:params:xml:ns:carddav">{card}</address-data>"#),
                )
            });
            answer(&cards.collect::<String>())
        })
        .mount(server)
        .await;
}

fn names(contents: &Contents) -> Vec<String> {
    let cards = contents.cards.iter();
    cards.map(|stored| stored.card.full_name()).collect()
}

#[tokio::test]
async fn counts_without_reading_anybody() {
    let server = server(None).await;
    listing(&server, answer(&listed())).await;

    let book = enter(&server, Options::default()).await.unwrap();

    assert_eq!(book.count().await, Ok(4));
    for request in server.received_requests().await.unwrap() {
        assert_eq!(request.method.as_str(), "PROPFIND");
        let body = String::from_utf8(request.body).unwrap();
        assert!(!body.contains("address-data") && !body.contains("displayname"));
        let key = request.headers.get("authorization").unwrap();
        // lia@example.com:abcd-efgh-ijkl-mnop
        assert_eq!(
            key,
            "Basic bGlhQGV4YW1wbGUuY29tOmFiY2QtZWZnaC1pamtsLW1ub3A="
        );
    }
}

#[tokio::test]
async fn reads_every_card_a_few_at_a_time() {
    let server = server(None).await;
    listing(&server, answer(&listed())).await;
    reading(&server, &[]).await;
    let options = Options {
        batch: 3,
        ..Options::default()
    };

    let contents = enter(&server, options)
        .await
        .unwrap()
        .read(&|_, _| {})
        .await
        .unwrap();

    assert_eq!(names(&contents), ["Ana & Lia", "Célia", "Family"]);
    assert_eq!(contents.unreadable, 1);
    assert!(contents.cards[2].card.is_list());
    assert_eq!(contents.cards[0].version, "\"1\"");
    assert!(
        contents.cards[1]
            .card
            .to_string()
            .ends_with("FN:Célia\r\nEND:VCARD\r\n")
    );
    let requests = server.received_requests().await.unwrap();
    let reads = requests
        .iter()
        .filter(|request| request.method.as_str() == "REPORT");
    assert_eq!(reads.count(), 2);
}

#[tokio::test]
async fn a_card_deleted_in_the_meantime_is_not_missed() {
    let server = server(None).await;
    listing(&server, answer(&listed())).await;
    reading(&server, &["ana.vcf"]).await;

    let contents = enter(&server, Options::default())
        .await
        .unwrap()
        .read(&|_, _| {})
        .await
        .unwrap();

    assert_eq!(names(&contents), ["Célia", "Family"]);
}

#[tokio::test]
async fn a_part_of_the_contacts_is_never_taken_for_all() {
    let cut = format!(
        "{}<response><href>{BOOK}</href><status>HTTP/1.1 507 Insufficient Storage</status></response>",
        listed()
    );
    let first = server(None).await;
    listing(&first, answer(&cut)).await;
    let book = enter(&first, Options::default()).await.unwrap();
    assert_eq!(book.count().await, Err(AccountError::Incomplete));

    let second = server(None).await;
    listing(&second, answer(&listed())).await;
    Mock::given(method("REPORT"))
        .respond_with(answer(""))
        .mount(&second)
        .await;
    let book = enter(&second, Options::default()).await.unwrap();
    assert_eq!(book.read(&|_, _| {}).await, Err(AccountError::Incomplete));
}

#[tokio::test]
async fn an_empty_address_book_is_fine() {
    let server = server(None).await;
    listing(
        &server,
        answer(&response(
            BOOK,
            "<resourcetype><collection/></resourcetype>",
        )),
    )
    .await;

    let book = enter(&server, Options::default()).await.unwrap();

    assert_eq!(book.count().await, Ok(0));
    assert_eq!(book.read(&|_, _| {}).await, Ok(Contents::default()));
}

#[tokio::test]
async fn the_password_does_not_go_to_a_strange_address() {
    let other = MockServer::start().await;
    let home = format!("{}/1234/carddavhome/", other.uri());
    let server = server(Some(&home)).await;

    let book = enter(&server, Options::default()).await;

    assert_eq!(book.unwrap_err(), AccountError::StrangeAddress);
    assert_eq!(other.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn each_refusal_has_its_name() {
    let moved = ResponseTemplate::new(301).insert_header("location", "https://example.com/");
    let wait = ResponseTemplate::new(503).insert_header("retry-after", "120");
    let bomb = r#"<!DOCTYPE a [<!ENTITY a "b">]><multistatus xmlns="DAV:">&a;</multistatus>"#;
    for (reply, expected) in [
        (ResponseTemplate::new(401), AccountError::WrongPassword),
        (ResponseTemplate::new(403), AccountError::NotAllowed),
        (ResponseTemplate::new(429), AccountError::Busy(None)),
        (wait, AccountError::Busy(Some(Duration::from_secs(120)))),
        (ResponseTemplate::new(400), AccountError::Failed(400)),
        (moved, AccountError::Failed(301)),
        (answer(""), AccountError::NoAddressBook),
        (
            ResponseTemplate::new(207).set_body_string("<html/>"),
            AccountError::BadAnswer,
        ),
        (
            ResponseTemplate::new(207).set_body_string(bomb),
            AccountError::BadAnswer,
        ),
        (
            answer("").set_delay(Duration::from_secs(5)),
            AccountError::TimedOut,
        ),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("PROPFIND"))
            .respond_with(reply)
            .mount(&server)
            .await;
        let options = Options {
            timeout: Duration::from_millis(500),
            ..Options::default()
        };

        let error = enter(&server, options).await.unwrap_err();

        assert_eq!(error, expected);
        assert!(error.code().starts_with("account."));
    }
    let nobody = Server::at("http://127.0.0.1:9/").unwrap();
    let book = AddressBook::open(nobody, login(PASSWORD), Options::default()).await;
    assert_eq!(book.unwrap_err(), AccountError::Unreachable);
}

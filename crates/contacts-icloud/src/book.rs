//! Finds the address books of an account, counts the cards and reads them.

use std::{collections::HashMap, fmt, time::Duration};

use griddo_contacts::Card;
use reqwest::{
    Client, Method, StatusCode,
    header::{CONTENT_TYPE, RETRY_AFTER},
    redirect::Policy,
};
use url::Url;

use crate::{
    ICloudError, Login, Server,
    answer::{Entry, escaped, read},
};

const PRINCIPAL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<propfind xmlns="DAV:"><prop><current-user-principal/></prop></propfind>"#;

const HOME: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<propfind xmlns="DAV:"><prop><C:addressbook-home-set xmlns:C="urn:ietf:params:xml:ns:carddav"/></prop></propfind>"#;

/// Only what each thing is and its version. The name of nobody comes in the answer.
const LIST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<propfind xmlns="DAV:"><prop><resourcetype/><getetag/></prop></propfind>"#;

/// How patient to be with the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// For each request.
    pub timeout: Duration,
    /// Cards read at a time. They bring their photos along.
    pub batch: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            batch: 50,
        }
    }
}

/// A card as the account keeps it.
#[derive(Clone, PartialEq, Eq)]
pub struct StoredCard {
    /// Where it is in the account.
    pub link: Url,
    /// Changes with the card. It is how to know later that nobody changed it in the meantime.
    pub version: String,
    pub card: Card,
}

impl fmt::Debug for StoredCard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "StoredCard({:?})", self.card)
    }
}

/// What came out of an account.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    pub cards: Vec<StoredCard>,
    /// Cards that Griddo does not understand. They are only counted.
    pub unreadable: usize,
}

/// The contacts of an account that let us in.
pub struct AddressBook {
    client: Client,
    server: Server,
    login: Login,
    batch: usize,
    books: Vec<Url>,
}

/// The addresses have the number of the account.
impl fmt::Debug for AddressBook {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "AddressBook({} books)", self.books.len())
    }
}

impl AddressBook {
    /// Enters the account and finds where the contacts are.
    pub async fn open(server: Server, login: Login, options: Options) -> Result<Self, ICloudError> {
        // A redirect could take the password to a place that nobody chose.
        let mut client = Client::builder()
            .connect_timeout(options.timeout)
            .timeout(options.timeout)
            .redirect(Policy::none());
        if server.address().scheme() == "http" {
            client = client.no_proxy();
        }
        let mut book = Self {
            client: client.build().map_err(|_| ICloudError::Unreachable)?,
            server,
            login,
            batch: options.batch.max(1),
            books: Vec::new(),
        };
        let start = book.server.address().clone();
        let principal = book.ask_link(&start, PRINCIPAL, |entry| entry.principal);
        let principal = principal.await?;
        let home = book.ask_link(&principal, HOME, |entry| entry.home).await?;
        let shelf = book.list(&home).await?;
        let books = shelf.into_iter().filter(|entry| entry.is_address_book);
        let books = books.map(|entry| book.server.follow(&home, &entry.link));
        book.books = books.collect::<Result<_, _>>()?;
        if book.books.is_empty() {
            return Err(ICloudError::NoAddressBook);
        }
        Ok(book)
    }

    /// How many cards there are, with the lists, without reading any of them.
    pub async fn count(&self) -> Result<usize, ICloudError> {
        let mut count = 0;
        for book in &self.books {
            count += self.cards_in(book).await?.len();
        }
        Ok(count)
    }

    /// Reads every card. A card that is deleted in the meantime is not in the answer.
    pub async fn read(&self) -> Result<Contents, ICloudError> {
        let mut contents = Contents::default();
        for book in &self.books {
            let links = self.cards_in(book).await?;
            for links in links.chunks(self.batch) {
                self.read_batch(book, links, &mut contents).await?;
            }
        }
        Ok(contents)
    }

    async fn read_batch(
        &self,
        book: &Url,
        links: &[Url],
        contents: &mut Contents,
    ) -> Result<(), ICloudError> {
        let list: String = links
            .iter()
            .map(|link| format!("<D:href>{}</D:href>", escaped(link.path())))
            .collect();
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<C:addressbook-multiget xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><D:prop><D:getetag/><C:address-data/></D:prop>{list}</C:addressbook-multiget>"#
        );
        let mut answers = HashMap::new();
        for entry in self.ask("REPORT", book, "1", body).await? {
            answers.insert(self.server.follow(book, &entry.link)?, entry);
        }
        for link in links {
            // Silence is not the same as saying that the card is gone.
            let entry = answers.remove(link).ok_or(ICloudError::Incomplete)?;
            if entry.status == Some(404) {
                continue;
            }
            let (Some(version), Some(text)) = (entry.version, entry.card) else {
                return Err(ICloudError::Incomplete);
            };
            match Card::read(&text) {
                Ok(card) => contents.cards.push(StoredCard {
                    link: link.clone(),
                    version,
                    card,
                }),
                Err(_) => contents.unreadable += 1,
            }
        }
        Ok(())
    }

    async fn cards_in(&self, book: &Url) -> Result<Vec<Url>, ICloudError> {
        let entries = self.list(book).await?;
        let cards = entries.into_iter().filter(|entry| !entry.is_collection);
        let mut links: Vec<Url> = cards
            .map(|entry| self.server.follow(book, &entry.link))
            .collect::<Result<_, _>>()?;
        links.sort();
        links.dedup();
        // The book itself is a collection, even if the server forgets to say so.
        links.retain(|link| link != book);
        Ok(links)
    }

    async fn list(&self, place: &Url) -> Result<Vec<Entry>, ICloudError> {
        let entries = self.ask("PROPFIND", place, "1", LIST.to_owned()).await?;
        // RFC 6352 and RFC 5323: this is how a server says that there was more.
        if entries.iter().any(|entry| entry.status == Some(507)) {
            return Err(ICloudError::Incomplete);
        }
        Ok(entries)
    }

    async fn ask_link(
        &self,
        place: &Url,
        body: &str,
        link: impl Fn(Entry) -> Option<String>,
    ) -> Result<Url, ICloudError> {
        let entries = self.ask("PROPFIND", place, "0", body.to_owned()).await?;
        let link = entries.into_iter().find_map(link);
        self.server
            .follow(place, &link.ok_or(ICloudError::NoAddressBook)?)
    }

    async fn ask(
        &self,
        method: &'static str,
        place: &Url,
        depth: &str,
        body: String,
    ) -> Result<Vec<Entry>, ICloudError> {
        let method = Method::from_bytes(method.as_bytes()).map_err(|_| ICloudError::BadAnswer)?;
        let request = self
            .client
            .request(method, place.clone())
            .basic_auth(&self.login.email, Some(self.login.password.reveal()))
            .header("Depth", depth)
            .header(CONTENT_TYPE, "application/xml; charset=utf-8")
            .body(body);
        let answer = request.send().await.map_err(|error| error_of(&error))?;
        match answer.status() {
            StatusCode::MULTI_STATUS => {}
            StatusCode::UNAUTHORIZED => return Err(ICloudError::WrongPassword),
            StatusCode::FORBIDDEN => return Err(ICloudError::NotAllowed),
            StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => {
                let wait = answer.headers().get(RETRY_AFTER);
                let seconds = wait.and_then(|wait| wait.to_str().ok()?.trim().parse().ok());
                return Err(ICloudError::Busy(seconds.map(Duration::from_secs)));
            }
            StatusCode::INSUFFICIENT_STORAGE => return Err(ICloudError::Incomplete),
            status => return Err(ICloudError::Failed(status.as_u16())),
        }
        read(&answer.text().await.map_err(|error| error_of(&error))?)
    }
}

fn error_of(error: &reqwest::Error) -> ICloudError {
    if error.is_timeout() {
        ICloudError::TimedOut
    } else {
        ICloudError::Unreachable
    }
}

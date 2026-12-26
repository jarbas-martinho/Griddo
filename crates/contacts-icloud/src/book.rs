//! Finds the address books of an account, counts the cards, reads them and writes the approved
//! ones.

use std::{collections::HashMap, fmt, time::Duration};

use async_trait::async_trait;
use griddo_contacts::{
    AccountError, ApprovedCard, Card, CardId, ContactAccount, Contents, StoredCard,
};
use reqwest::{
    Client, Method, RequestBuilder, Response, StatusCode,
    header::{CONTENT_TYPE, IF_MATCH, RETRY_AFTER},
    redirect::Policy,
};
use url::Url;

use crate::{
    Login, Server,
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
    pub async fn open(
        server: Server,
        login: Login,
        options: Options,
    ) -> Result<Self, AccountError> {
        // A redirect could take the password to a place that nobody chose.
        let mut client = Client::builder()
            .connect_timeout(options.timeout)
            .timeout(options.timeout)
            .redirect(Policy::none());
        if server.address().scheme() == "http" {
            client = client.no_proxy();
        }
        let mut book = Self {
            client: client.build().map_err(|_| AccountError::Unreachable)?,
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
            return Err(AccountError::NoAddressBook);
        }
        Ok(book)
    }

    /// How many cards there are, with the lists, without reading any of them.
    pub async fn count(&self) -> Result<usize, AccountError> {
        let mut count = 0;
        for book in &self.books {
            count += self.cards_in(book).await?.len();
        }
        Ok(count)
    }

    async fn read_cards(
        &self,
        book: &Url,
        links: &[Url],
        contents: &mut Contents,
    ) -> Result<(), AccountError> {
        for links in links.chunks(self.batch) {
            self.read_batch(book, links, contents).await?;
        }
        Ok(())
    }

    /// The address of a card, if it is one of this account.
    fn link_of(&self, id: &CardId) -> Result<(usize, Url), AccountError> {
        let link = self.server.follow(self.server.address(), id.as_str())?;
        let is_in = |book: &Url| {
            link.origin() == book.origin() && link.path().starts_with(book.path()) && link != *book
        };
        let book = self.books.iter().position(is_in);
        Ok((book.ok_or(AccountError::StrangeAddress)?, link))
    }

    async fn read_batch(
        &self,
        book: &Url,
        links: &[Url],
        contents: &mut Contents,
    ) -> Result<(), AccountError> {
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
            let entry = answers.remove(link).ok_or(AccountError::Incomplete)?;
            if entry.status == Some(404) {
                continue;
            }
            let (Some(version), Some(text)) = (entry.version, entry.card) else {
                return Err(AccountError::Incomplete);
            };
            match Card::read(&text) {
                Ok(card) => contents.cards.push(StoredCard {
                    id: CardId::new(link.as_str()),
                    version,
                    card,
                }),
                Err(_) => contents.unreadable += 1,
            }
        }
        Ok(())
    }

    async fn cards_in(&self, book: &Url) -> Result<Vec<Url>, AccountError> {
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

    async fn list(&self, place: &Url) -> Result<Vec<Entry>, AccountError> {
        let entries = self.ask("PROPFIND", place, "1", LIST.to_owned()).await?;
        // RFC 6352 and RFC 5323: this is how a server says that there was more.
        if entries.iter().any(|entry| entry.status == Some(507)) {
            return Err(AccountError::Incomplete);
        }
        Ok(entries)
    }

    async fn ask_link(
        &self,
        place: &Url,
        body: &str,
        link: impl Fn(Entry) -> Option<String>,
    ) -> Result<Url, AccountError> {
        let entries = self.ask("PROPFIND", place, "0", body.to_owned()).await?;
        let link = entries.into_iter().find_map(link);
        self.server
            .follow(place, &link.ok_or(AccountError::NoAddressBook)?)
    }

    async fn ask(
        &self,
        method: &'static str,
        place: &Url,
        depth: &str,
        body: String,
    ) -> Result<Vec<Entry>, AccountError> {
        let method = Method::from_bytes(method.as_bytes()).map_err(|_| AccountError::BadAnswer)?;
        let request = self
            .request(method, place)
            .header("Depth", depth)
            .header(CONTENT_TYPE, "application/xml; charset=utf-8")
            .body(body);
        let answer = request.send().await.map_err(|error| error_of(&error))?;
        match answer.status() {
            StatusCode::MULTI_STATUS => {}
            StatusCode::INSUFFICIENT_STORAGE => return Err(AccountError::Incomplete),
            _ => return Err(refusal(&answer)),
        }
        read(&answer.text().await.map_err(|error| error_of(&error))?)
    }

    fn request(&self, method: Method, place: &Url) -> RequestBuilder {
        let password = Some(self.login.password.reveal());
        let request = self.client.request(method, place.clone());
        request.basic_auth(&self.login.email, password)
    }
}

#[async_trait]
impl ContactAccount for AddressBook {
    fn owner(&self) -> &str {
        &self.login.email
    }

    /// A card that is deleted in the meantime is not in the answer.
    async fn read(
        &self,
        progress: &(dyn Fn(usize, usize) + Send + Sync),
    ) -> Result<Contents, AccountError> {
        let mut shelf = Vec::with_capacity(self.books.len());
        for book in &self.books {
            shelf.push((book, self.cards_in(book).await?));
        }
        let total = shelf.iter().map(|(_, links)| links.len()).sum();
        let mut contents = Contents::default();
        let mut read = 0;
        progress(read, total);
        for (book, links) in shelf {
            for links in links.chunks(self.batch) {
                self.read_batch(book, links, &mut contents).await?;
                read += links.len();
                progress(read, total);
            }
        }
        Ok(contents)
    }

    async fn read_some(&self, ids: &[CardId]) -> Result<Contents, AccountError> {
        let mut links = vec![Vec::new(); self.books.len()];
        for id in ids {
            let (book, link) = self.link_of(id)?;
            links[book].push(link);
        }
        let mut contents = Contents::default();
        for (book, links) in self.books.iter().zip(links) {
            self.read_cards(book, &links, &mut contents).await?;
        }
        Ok(contents)
    }

    async fn write_card(&self, card: ApprovedCard) -> Result<(), AccountError> {
        let (_, link) = self.link_of(card.id())?;
        // A weak version, or none, would let the card go over what changed in the meantime.
        if !card.version().starts_with('"') {
            return Err(AccountError::NoVersion);
        }
        let request = self
            .request(Method::PUT, &link)
            // Only over the version that the person saw, and never as a new card.
            .header(IF_MATCH, card.version())
            .header(CONTENT_TYPE, "text/vcard; charset=utf-8")
            .body(card.text().to_owned());
        let answer = request.send().await.map_err(|error| error_of(&error))?;
        match answer.status() {
            StatusCode::OK | StatusCode::CREATED | StatusCode::NO_CONTENT => Ok(()),
            StatusCode::PRECONDITION_FAILED | StatusCode::NOT_FOUND | StatusCode::GONE => {
                Err(AccountError::Changed)
            }
            StatusCode::INSUFFICIENT_STORAGE => Err(AccountError::Full),
            StatusCode::BAD_REQUEST
            | StatusCode::CONFLICT
            | StatusCode::PAYLOAD_TOO_LARGE
            | StatusCode::UNSUPPORTED_MEDIA_TYPE
            | StatusCode::UNPROCESSABLE_ENTITY => {
                Err(AccountError::Refused(answer.status().as_u16()))
            }
            _ => Err(refusal(&answer)),
        }
    }
}

/// What the answers that are the same for every request mean.
fn refusal(answer: &Response) -> AccountError {
    match answer.status() {
        StatusCode::UNAUTHORIZED => AccountError::WrongPassword,
        StatusCode::FORBIDDEN => AccountError::NotAllowed,
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => {
            let wait = answer.headers().get(RETRY_AFTER);
            let seconds = wait.and_then(|wait| wait.to_str().ok()?.trim().parse().ok());
            AccountError::Busy(seconds.map(Duration::from_secs))
        }
        status => AccountError::Failed(status.as_u16()),
    }
}

fn error_of(error: &reqwest::Error) -> AccountError {
    if error.is_timeout() {
        AccountError::TimedOut
    } else {
        AccountError::Unreachable
    }
}

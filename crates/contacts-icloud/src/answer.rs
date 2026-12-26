//! The answers of the server, in the XML of WebDAV.

use griddo_contacts::AccountError;
use roxmltree::{Document, Node};

const DAV: &str = "DAV:";
const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";

/// What the server says about one thing: an account, an address book or a card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    pub link: String,
    /// For the whole entry. The one of a card that is gone is 404.
    pub status: Option<u16>,
    pub principal: Option<String>,
    pub home: Option<String>,
    pub is_collection: bool,
    pub is_address_book: bool,
    pub version: Option<String>,
    pub card: Option<String>,
}

pub(crate) fn read(body: &str) -> Result<Vec<Entry>, AccountError> {
    // It refuses a document type, so an answer cannot grow by itself.
    let document = Document::parse(body).map_err(|_| AccountError::BadAnswer)?;
    let root = document.root_element();
    if !root.has_tag_name((DAV, "multistatus")) {
        return Err(AccountError::BadAnswer);
    }
    let entries = root.children().filter(|node| is(node, "response"));
    entries.map(entry).collect()
}

fn entry(response: Node<'_, '_>) -> Result<Entry, AccountError> {
    let mut entry = Entry {
        link: text(child(response, "href")).ok_or(AccountError::BadAnswer)?,
        status: child(response, "status").and_then(status),
        ..Entry::default()
    };
    let found = response.children().filter(|node| is(node, "propstat"));
    // What the server does not have, or does not show, comes apart with its own status.
    let found = found.filter(|node| child(*node, "status").and_then(status) == Some(200));
    for property in found
        .filter_map(|node| child(node, "prop"))
        .flat_map(|node| node.children())
    {
        let name = property.tag_name();
        match (name.namespace(), name.name()) {
            (Some(DAV), "current-user-principal") => {
                entry.principal = text(child(property, "href"));
            }
            (Some(CARDDAV), "addressbook-home-set") => entry.home = text(child(property, "href")),
            (Some(DAV), "resourcetype") => {
                let is_type = |kind| property.children().any(|node| node.has_tag_name(kind));
                entry.is_collection = is_type((DAV, "collection"));
                entry.is_address_book = is_type((CARDDAV, "addressbook"));
            }
            (Some(DAV), "getetag") => entry.version = text(Some(property)),
            // The spaces belong to the card.
            (Some(CARDDAV), "address-data") => entry.card = Some(whole(property)),
            _ => {}
        }
    }
    Ok(entry)
}

fn is(node: &Node<'_, '_>, name: &str) -> bool {
    node.has_tag_name((DAV, name))
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|node| is(node, name))
}

fn whole(node: Node<'_, '_>) -> String {
    node.descendants()
        .filter(|node| node.is_text())
        .filter_map(|node| node.text())
        .collect()
}

fn text(node: Option<Node<'_, '_>>) -> Option<String> {
    let text = whole(node?).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// `HTTP/1.1 200 OK`
fn status(node: Node<'_, '_>) -> Option<u16> {
    whole(node).split_whitespace().nth(1)?.parse().ok()
}

/// The text inside a request, without the letters that mean something in XML.
pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

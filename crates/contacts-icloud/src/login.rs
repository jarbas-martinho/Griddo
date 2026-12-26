//! Who enters, and where the password may go.

use std::fmt;

use griddo_contacts::AccountError;
use url::{Host, Url};

/// Letters in a password for apps, which Apple shows in groups of four.
const LETTERS: usize = 16;

/// Where iCloud keeps the contacts. Each account lives in a server of its own under the same name.
const ADDRESS: &str = "https://contacts.icloud.com/";
const FAMILY: &str = "icloud.com";

/// A password that Apple made for one app. The person can cancel it without changing their own.
#[derive(Clone, PartialEq, Eq)]
pub struct AppPassword(String);

impl AppPassword {
    /// `None` for what cannot be one. It may be the password of the whole account, which Apple
    /// does not take here, so it should not even leave the computer.
    pub fn new(text: &str) -> Option<Self> {
        let is_filler = |letter: char| letter == '-' || letter.is_whitespace();
        let letters: String = text.chars().filter(|letter| !is_filler(*letter)).collect();
        let is_right =
            letters.len() == LETTERS && letters.bytes().all(|byte| byte.is_ascii_lowercase());
        let groups = letters.as_bytes().chunks(4).map(String::from_utf8_lossy);
        is_right.then(|| Self(groups.collect::<Vec<_>>().join("-")))
    }

    /// The password itself, to be sent to Apple or saved in the vault of the system.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AppPassword {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AppPassword(…)")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Login {
    /// The e-mail of the Apple account.
    pub email: String,
    pub password: AppPassword,
}

/// The e-mail is of a person too.
impl fmt::Debug for Login {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Login(…)")
    }
}

/// Where the conversation starts and how far it may go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    address: Url,
    /// Name whose servers may all have the password. Without one, only the first address may.
    family: Option<&'static str>,
}

impl Server {
    pub fn icloud() -> Result<Self, AccountError> {
        let mut server = Self::at(ADDRESS)?;
        server.family = Some(FAMILY);
        Ok(server)
    }

    /// Another server. Without encryption, only in this computer.
    pub fn at(address: &str) -> Result<Self, AccountError> {
        let address = Url::parse(address).map_err(|_| AccountError::BadAddress)?;
        let is_here = match address.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            None => false,
        };
        match address.scheme() {
            "https" => {}
            "http" if is_here => {}
            _ => return Err(AccountError::BadAddress),
        }
        let family = None;
        Ok(Self { address, family })
    }

    pub(crate) fn address(&self) -> &Url {
        &self.address
    }

    /// Follows a link of an answer, if it stays where the password may go.
    pub(crate) fn follow(&self, from: &Url, link: &str) -> Result<Url, AccountError> {
        let to = from.join(link).map_err(|_| AccountError::BadAnswer)?;
        let is_family = self.family.is_some_and(|family| {
            let host = to.host_str().unwrap_or_default();
            let is_in = host == family
                || host
                    .strip_suffix(family)
                    .is_some_and(|start| start.ends_with('.'));
            is_in && to.scheme() == "https" && to.port_or_known_default() == Some(443)
        });
        if is_family || to.origin() == self.address.origin() {
            Ok(to)
        } else {
            Err(AccountError::StrangeAddress)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_password_for_apps_is_taken() {
        let password = AppPassword::new(" abcd-efgh-ijkl-mnop ").unwrap();
        assert_eq!(password.reveal(), "abcd-efgh-ijkl-mnop");
        assert_eq!(AppPassword::new("abcdefghijklmnop"), Some(password));
        for text in [
            "",
            "abcd-efgh-ijkl",
            "MyDog2019!",
            "Abcd-efgh-ijkl-mnop",
            "abcd-efgh-ijkl-mno1",
        ] {
            assert_eq!(AppPassword::new(text), None, "{text}");
        }
    }

    #[test]
    fn nothing_secret_shows_up_in_a_log() {
        let login = Login {
            email: "lia@example.com".to_owned(),
            password: AppPassword::new("abcdefghijklmnop").unwrap(),
        };
        assert_eq!(
            format!("{login:?} {:?}", login.password),
            "Login(…) AppPassword(…)"
        );
    }

    #[test]
    fn the_password_only_follows_the_servers_of_apple() {
        let server = Server::icloud().unwrap();
        let follow = |link| server.follow(server.address(), link);

        let home = follow("https://p42-contacts.icloud.com:443/1/carddavhome/").unwrap();
        assert_eq!(
            home.as_str(),
            "https://p42-contacts.icloud.com/1/carddavhome/"
        );
        assert!(follow("/1/principal/").is_ok());
        for link in [
            "http://p42-contacts.icloud.com/1/",
            "https://p42-contacts.icloud.com:8443/1/",
            "https://icloud.com.example.com/",
            "https://evilicloud.com/",
            "//example.com/",
            "https://icloud.com@example.com/",
        ] {
            assert_eq!(follow(link), Err(AccountError::StrangeAddress), "{link}");
        }
    }

    #[test]
    fn another_server_needs_encryption_and_keeps_the_password() {
        for address in [
            "http://example.com/",
            "ftp://localhost/",
            "nothing",
            "http://192.168.0.2/",
        ] {
            assert_eq!(
                Server::at(address),
                Err(AccountError::BadAddress),
                "{address}"
            );
        }
        let server = Server::at("http://127.0.0.1:8080/dav/").unwrap();
        assert!(server.follow(server.address(), "/card/").is_ok());
        let other = server.follow(server.address(), "http://127.0.0.1:8081/");
        assert_eq!(other, Err(AccountError::StrangeAddress));
    }
}

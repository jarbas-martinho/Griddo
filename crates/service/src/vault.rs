//! Where the keys of the AI companies and the password of the contacts are kept.

use std::{
    collections::BTreeMap,
    fmt,
    sync::{Mutex, MutexGuard, PoisonError},
};

use griddo_ai::ApiKey;
use thiserror::Error;

/// Name of the program in the password manager of the system.
const PROGRAM: &str = "Griddo";

/// How the names of the passwords of the contacts begin. No AI company is called this.
const CONTACTS: &str = "contacts:";

/// A place for keys, by the names that [`griddo_ai::AiSettings::key_name`] gives them, and for the
/// password of the contacts.
pub trait Vault: fmt::Debug + Send + Sync {
    fn get(&self, name: &str) -> Result<Option<ApiKey>, VaultError>;
    fn set(&self, name: &str, key: &ApiKey) -> Result<(), VaultError>;
    fn forget(&self, name: &str) -> Result<(), VaultError>;
}

/// The password manager of the system did not answer. On Linux it may not even exist.
#[derive(Debug, Error)]
#[error("the password manager of the system is not available: {0}")]
pub struct VaultError(String);

impl VaultError {
    pub fn new(reason: impl fmt::Display) -> Self {
        Self(reason.to_string())
    }

    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        "vault.unavailable"
    }
}

impl From<keyring::Error> for VaultError {
    fn from(error: keyring::Error) -> Self {
        // One of the errors carries the secret itself, so only its kind is told.
        match error {
            keyring::Error::BadEncoding(_) => Self::new("the key is not text"),
            error => Self::new(error),
        }
    }
}

/// The password manager of the system: Credential Manager on Windows, Keychain on macOS and
/// Secret Service (GNOME Keyring, KWallet and others) on Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemVault;

impl SystemVault {
    fn entry(name: &str) -> Result<keyring::Entry, VaultError> {
        // The keys of the AI companies came first, and are where they always were.
        let name = match name.starts_with(CONTACTS) {
            true => name.to_owned(),
            false => format!("ai:{name}"),
        };
        let entry = keyring::Entry::new(PROGRAM, &name)?;
        #[cfg(windows)]
        let entry = on_this_computer(entry, &name)?;
        Ok(entry)
    }
}

/// Windows would take the key along to every computer of a company where the person signs in.
#[cfg(windows)]
fn on_this_computer(mut entry: keyring::Entry, name: &str) -> Result<keyring::Entry, VaultError> {
    let modifiers = [("persistence", "local")].into();
    entry.inner = keyring_core::Entry::new_with_modifiers(PROGRAM, name, &modifiers)?;
    Ok(entry)
}

impl Vault for SystemVault {
    fn get(&self, name: &str) -> Result<Option<ApiKey>, VaultError> {
        match Self::entry(name)?.get_password() {
            Ok(key) => Ok(ApiKey::new(&key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn set(&self, name: &str, key: &ApiKey) -> Result<(), VaultError> {
        Ok(Self::entry(name)?.set_password(key.reveal())?)
    }

    fn forget(&self, name: &str) -> Result<(), VaultError> {
        match Self::entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

/// Keeps the keys only while the program runs.
#[derive(Debug, Default)]
pub struct MemoryVault(Mutex<BTreeMap<String, ApiKey>>);

impl MemoryVault {
    fn keys(&self) -> MutexGuard<'_, BTreeMap<String, ApiKey>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Vault for MemoryVault {
    fn get(&self, name: &str) -> Result<Option<ApiKey>, VaultError> {
        Ok(self.keys().get(name).cloned())
    }

    fn set(&self, name: &str, key: &ApiKey) -> Result<(), VaultError> {
        self.keys().insert(name.to_owned(), key.clone());
        Ok(())
    }

    fn forget(&self, name: &str) -> Result<(), VaultError> {
        self.keys().remove(name);
        Ok(())
    }
}

//! Where the keys of the AI companies are kept.

use std::{
    collections::BTreeMap,
    fmt,
    sync::{Mutex, MutexGuard, PoisonError},
};

use griddo_ai::ApiKey;
use thiserror::Error;

/// Name of the program in the password manager of the system.
const PROGRAM: &str = "Griddo";

/// A place for keys, one for each AI provider.
pub trait Vault: fmt::Debug + Send + Sync {
    fn get(&self, provider: &str) -> Result<Option<ApiKey>, VaultError>;
    fn set(&self, provider: &str, key: &ApiKey) -> Result<(), VaultError>;
    fn forget(&self, provider: &str) -> Result<(), VaultError>;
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
    fn entry(provider: &str) -> Result<keyring::Entry, VaultError> {
        Ok(keyring::Entry::new(PROGRAM, &format!("ai:{provider}"))?)
    }
}

impl Vault for SystemVault {
    fn get(&self, provider: &str) -> Result<Option<ApiKey>, VaultError> {
        match Self::entry(provider)?.get_password() {
            Ok(key) => Ok(ApiKey::new(&key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn set(&self, provider: &str, key: &ApiKey) -> Result<(), VaultError> {
        Ok(Self::entry(provider)?.set_password(key.reveal())?)
    }

    fn forget(&self, provider: &str) -> Result<(), VaultError> {
        match Self::entry(provider)?.delete_credential() {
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
    fn get(&self, provider: &str) -> Result<Option<ApiKey>, VaultError> {
        Ok(self.keys().get(provider).cloned())
    }

    fn set(&self, provider: &str, key: &ApiKey) -> Result<(), VaultError> {
        self.keys().insert(provider.to_owned(), key.clone());
        Ok(())
    }

    fn forget(&self, provider: &str) -> Result<(), VaultError> {
        self.keys().remove(provider);
        Ok(())
    }
}

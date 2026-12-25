//! The password manager of the system. Only on Windows, which says where a key may go.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use griddo_ai::ApiKey;
use griddo_service::{SystemVault, Vault};
use pretty_assertions::assert_eq;

#[test]
fn a_key_does_not_follow_the_person_to_other_computers() {
    let name = "test-of-where-a-key-may-go";
    let key = ApiKey::new("an invented key").unwrap();

    SystemVault.set(name, &key).unwrap();

    let kept = keyring_core::Entry::new("Griddo", &format!("ai:{name}")).unwrap();
    let attributes = kept.get_attributes();
    let read = SystemVault.get(name);
    SystemVault.forget(name).unwrap();
    assert_eq!(read.unwrap().unwrap().reveal(), key.reveal());
    assert_eq!(attributes.unwrap()["persistence"], "Local");
    assert!(SystemVault.get(name).unwrap().is_none());
}

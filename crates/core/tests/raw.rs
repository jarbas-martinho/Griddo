//! The home screen as it travels between the iPhone, the files and the rules.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, UNIX_EPOCH};

use common::{dict, folder, sample, text};
use griddo_core::{CoreError, raw::RawIconState};
use plist::Value;
use pretty_assertions::assert_eq;

#[test]
fn dates_lose_the_fractions_that_the_format_cannot_hold() {
    let dated = |millis| {
        let date = UNIX_EPOCH + Duration::from_millis(millis);
        Value::Array(vec![Value::Array(vec![folder(
            "Pasta",
            vec![vec![dict([
                ("displayIdentifier", text("com.example.a")),
                ("iconModDate", Value::Date(date.into())),
            ])]],
        )])])
    };

    let raw = RawIconState::from_value(dated(1_793_614_830_332)).unwrap();

    assert_eq!(raw.to_value(), dated(1_793_614_830_000));
}

#[test]
fn reads_xml_and_binary_property_lists() {
    let raw = sample();
    let mut binary = Vec::new();
    raw.to_value().to_writer_binary(&mut binary).unwrap();

    assert_eq!(RawIconState::from_plist_bytes(&binary).unwrap(), raw);
    assert_eq!(
        RawIconState::from_plist_bytes(&raw.to_plist_bytes().unwrap()).unwrap(),
        raw
    );
}

#[test]
fn refuses_files_that_are_not_a_home_screen() {
    let error = |value: Value| RawIconState::from_value(value).unwrap_err();

    assert!(matches!(
        error(text("text")),
        CoreError::UnexpectedFormat(_)
    ));
    assert!(matches!(
        error(Value::Array(vec![])),
        CoreError::UnexpectedFormat(_)
    ));
    assert!(matches!(
        error(Value::Array(vec![Value::Array(vec![]), text("page")])),
        CoreError::UnexpectedFormat(_)
    ));
    assert!(matches!(
        RawIconState::from_plist_bytes(b"not a plist"),
        Err(CoreError::InvalidPlist(_))
    ));
}

//! What the log says about the searches for iPhones, which the page makes all the time.
//!
//! There is one logger for each process, so this is a single test.

#![allow(clippy::unwrap_used)]

mod common;

use std::{fs, net::TcpListener, sync::Mutex, time::Duration};

use griddo_service::Computer;
use pretty_assertions::assert_eq;
use serde_json::json;
use tauri_plugin_log::log::{self, LevelFilter, Log, Metadata, Record};

use common::Program;

static NOTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Notes;

impl Log for Notes {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        NOTED.lock().unwrap().push(record.args().to_string());
    }

    fn flush(&self) {}
}

fn noted_searches() -> Vec<String> {
    let mut noted = std::mem::take(&mut *NOTED.lock().unwrap());
    noted.retain(|note| note.contains("Devices"));
    noted
}

#[test]
fn a_search_is_noted_only_when_it_ends_in_another_way() {
    log::set_logger(&Notes).unwrap();
    log::set_max_level(LevelFilter::Info);
    let search = json!({ "type": "devices" });

    let program = Program::new(Duration::ZERO);
    for _ in 0..3 {
        program.call(search.clone()).unwrap();
    }
    assert_eq!(noted_searches(), [r#"answered request="Devices""#]);

    // Nobody listens there any more.
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr();
    let settings = json!({ "cable": { "address": gone.unwrap() } }).to_string();
    let program = Program::on(|folder| {
        fs::write(folder.join("settings.json"), settings).unwrap();
        Computer::with_cable(folder.to_owned())
    });
    for _ in 0..3 {
        program.call(search.clone()).unwrap_err();
    }
    let expected = r#"not answered request="Devices" code="device.serviceUnavailable""#;
    assert_eq!(noted_searches(), [expected]);
}

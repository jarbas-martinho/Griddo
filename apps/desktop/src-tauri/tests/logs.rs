//! What reaches the file of the log.
//!
//! There is one logger for each process, so this is a single test.

#![allow(clippy::unwrap_used)]

use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
};

use griddo_app::logs;
use griddo_service::{CableSettings, Computer, Service, Settings};
use plist::{Dictionary, Value};
use tauri::test::{mock_builder, mock_context, noop_assets};
use tauri_plugin_log::{
    Target, TargetKind,
    log::{self, LevelFilter, Log, Metadata, Record},
};

const UDID: &str = "00008140-000A1B2C3D4E5F60";
const NAME: &str = "iPhone de Teste";
const HOST: &str = "MADE-UP-HOST-OF-THE-PAIRING";
const BANK: &str = "com.example.bancoaurora";

/// Gives each record to the logger of the program and keeps a copy of all of them.
struct Both {
    ours: Box<dyn Log>,
    all: Arc<Mutex<String>>,
}

impl Log for Both {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        let line = format!("{} {} {}\n", record.level(), record.target(), record.args());
        self.all.lock().unwrap().push_str(&line);
        self.ours.log(record);
    }

    fn flush(&self) {
        self.ours.flush();
    }
}

fn dictionary(entries: &[(&str, Value)]) -> Dictionary {
    let entries = entries.iter().cloned();
    entries
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

fn xml(message: Dictionary) -> Vec<u8> {
    let mut text = Vec::new();
    Value::Dictionary(message).to_writer_xml(&mut text).unwrap();
    text
}

/// A USB service with one iPhone, up to where it is asked for the pairing keys and shows them.
fn usb_service() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for connection in listener.incoming() {
            thread::spawn(move || answer(connection.unwrap()));
        }
    });
    address
}

/// Returns `None` when the other side is gone.
fn answer(mut usb: TcpStream) -> Option<()> {
    loop {
        let mut head = [0; 16];
        usb.read_exact(&mut head).ok()?;
        let mut body = vec![0; u32::from_le_bytes(head[..4].try_into().unwrap()) as usize - 16];
        usb.read_exact(&mut body).ok()?;
        let request: Dictionary = plist::from_bytes(&body).unwrap();
        let kind = request.get("MessageType").and_then(Value::as_string)?;
        let reply = xml(match kind {
            "ListDevices" => {
                let properties = dictionary(&[
                    ("ConnectionType", "USB".into()),
                    ("DeviceID", 1.into()),
                    ("SerialNumber", UDID.into()),
                ]);
                let device = dictionary(&[
                    ("DeviceID", 1.into()),
                    ("MessageType", "Attached".into()),
                    ("Properties", Value::Dictionary(properties)),
                ]);
                let devices = Value::Array(vec![Value::Dictionary(device)]);
                dictionary(&[("DeviceList", devices)])
            }
            "ReadPairRecord" => dictionary(&[("HostID", HOST.into())]),
            _ => dictionary(&[("Number", 0.into())]),
        });
        let size = u32::try_from(reply.len() + 16).unwrap();
        head[..4].copy_from_slice(&size.to_le_bytes());
        usb.write_all(&head).ok()?;
        usb.write_all(&reply).ok()?;
        if kind == "Connect" {
            return iphone(usb);
        }
    }
}

/// The iPhone tells its name, which is the first thing that it is asked.
fn iphone(mut usb: TcpStream) -> Option<()> {
    loop {
        let mut size = [0; 4];
        usb.read_exact(&mut size).ok()?;
        let mut body = vec![0; u32::from_be_bytes(size) as usize];
        usb.read_exact(&mut body).ok()?;
        let reply = xml(dictionary(&[
            ("Request", "GetValue".into()),
            ("Value", NAME.into()),
        ]));
        usb.write_all(&u32::try_from(reply.len()).unwrap().to_be_bytes())
            .ok()?;
        usb.write_all(&reply).ok()?;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_file_never_has_what_is_private() {
    let folder = tempfile::tempdir().unwrap();
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let target = TargetKind::Folder {
        path: folder.path().join("logs"),
        file_name: Some("griddo".into()),
    };
    // The most that anybody could choose, over the same configuration of the program.
    let builder = logs::builder(LevelFilter::Trace).target(Target::new(target));
    let (_, _, ours) = builder.split(app.handle()).unwrap();
    let all = Arc::new(Mutex::new(String::new()));
    let both = Both {
        ours,
        all: all.clone(),
    };
    log::set_boxed_logger(Box::new(both)).unwrap();
    log::set_max_level(LevelFilter::Trace);

    // A real record of our crates, about a file with the name of an app where it makes no sense.
    let damaged = format!(r#"{{ "theme": "{BANK}" }}"#);
    fs::write(folder.path().join("settings.json"), damaged).unwrap();
    let service = Service::new(Computer::with_cable(folder.path().to_owned()));
    tracing::info!(target: "griddo_app", "a record of ours");
    // Real records of idevice, which talks to the iPhone.
    let settings = Settings {
        cable: CableSettings {
            address: usb_service().to_string(),
            ..CableSettings::default()
        },
        ..Settings::default()
    };
    service.save_settings(settings).await.unwrap();
    let devices = service.devices().await.unwrap();
    tracing::warn!(target: "idevice::usbmuxd", "a warning of the library");
    tracing::info!(target: "idevice::usbmuxd", "a hint of the library");
    tracing::warn!(target: "idevice::services::installation_proxy", "a warning of every answer");
    tracing::error!(target: "idevice::services::installation_proxy", "an error about the apps");
    log::logger().flush();

    assert_eq!(devices[0].name.as_deref(), Some(NAME));
    let all = all.lock().unwrap();
    let file = fs::read_to_string(folder.path().join("logs").join("griddo.log")).unwrap();
    for private in [UDID, NAME, HOST] {
        assert!(
            all.contains(private),
            "the library stopped writing {private}: {all}"
        );
        assert!(!file.contains(private), "{file}");
    }
    assert!(!file.contains(BANK), "{file}");
    assert!(!file.contains("a hint of the library"), "{file}");
    assert!(!file.contains("a warning of every answer"), "{file}");
    for expected in [
        "[griddo_app] a record of ours",
        "the settings file is damaged",
        "[idevice::usbmuxd] a warning of the library",
        "[idevice::services::installation_proxy] an error about the apps",
    ] {
        assert!(file.contains(expected), "{expected} is not in {file}");
    }
}

//! What the page can ask for, through the same permissions of the real window.

#![allow(clippy::unwrap_used)]

use std::{
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use griddo_app::news;
use griddo_service::{Computer, MemoryVault, Service};
use griddo_simulator::{SimulatedGateway, SimulatedIphone};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use tauri::{
    App, Listener, Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};
use tempfile::TempDir;
use tokio::sync::broadcast;

const HOME: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

/// The program with a made-up iPhone on the cable, which takes this long for each answer.
struct Program {
    app: App<MockRuntime>,
    folder: TempDir,
}

impl Program {
    fn new(delay: Duration) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let app = griddo_app::builder(mock_builder());
        let app = app.build(griddo_app::context()).unwrap();
        let iphones = [SimulatedIphone::demo(delay).into_shared()];
        let gateway = Arc::new(SimulatedGateway::new(iphones));
        let computer = Computer {
            folder: folder.path().to_owned(),
            cable: Box::new(move |_| gateway.clone()),
            vault: Arc::new(MemoryVault::default()),
        };
        griddo_app::start(&app, computer).unwrap();
        Self { app, folder }
    }

    fn window(&self) -> WebviewWindow<MockRuntime> {
        self.app.get_webview_window("main").unwrap()
    }

    fn call(&self, request: Value) -> Result<Value, Value> {
        invoke(&self.window(), HOME, "call", json!({ "request": request }))
    }

    /// Opens the iPhone and changes the draft. Gives the fingerprint to write it.
    fn proposal(&self) -> Value {
        let id = "SIMULATED-DEMO";
        let home = self.call(json!({ "type": "connect", "id": id })).unwrap();
        let first = home["draft"]["layout"]["pages"][0][0].clone();
        let last = home["draft"]["layout"]["pages"].as_array().unwrap().len() - 1;
        let edit = json!({
            "type": "move",
            "picked": [{ "type": first["type"], "id": first["id"] }],
            "to": { "type": "screen", "screen": last, "index": 0 },
        });
        let edit = json!({ "type": "edit", "edit": edit, "makeRoom": true });
        self.call(edit).unwrap();
        let proposal = self.call(json!({ "type": "propose" })).unwrap();
        proposal["fingerprint"].clone()
    }
}

fn invoke(
    window: &WebviewWindow<MockRuntime>,
    from: &str,
    command: &str,
    content: Value,
) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: command.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: from.parse().unwrap(),
        body: InvokeBody::Json(content),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.into(),
    };
    get_ipc_response(window, request).map(|reply| reply.deserialize().unwrap())
}

/// Waits a little for something that happens in another thread.
fn eventually(happened: impl Fn() -> bool) {
    let start = Instant::now();
    while !happened() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "it never happened"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_request_goes_to_the_service_and_the_reply_comes_back() {
    let program = Program::new(Duration::ZERO);

    let about = program.call(json!({ "type": "about" })).unwrap();
    let devices = program.call(json!({ "type": "devices" })).unwrap();

    assert_eq!(about["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(devices.as_array().unwrap().len(), 1);
}

#[test]
fn a_failure_keeps_its_shape() {
    let program = Program::new(Duration::ZERO);

    let failure = program.call(json!({ "type": "undo" })).unwrap_err();

    let expected = json!({ "code": "service.noIphone", "detail": "no iPhone is open" });
    assert_eq!(failure, expected);
}

#[test]
fn a_request_that_does_not_exist_is_refused_by_tauri() {
    let program = Program::new(Duration::ZERO);

    let refusal = program.call(json!({ "type": "eraseEverything" }));

    assert!(refusal.unwrap_err().is_string());
}

#[test]
fn only_a_provider_that_exists_has_a_page_to_open() {
    let program = Program::new(Duration::ZERO);
    let open = |provider: &str| {
        let content = json!({ "provider": provider });
        invoke(&program.window(), HOME, "open_key_page", content).unwrap_err()
    };

    assert_eq!(open("https://example.com")["code"], "ai.unknownProvider");
    assert_eq!(open("ollama")["code"], "window.noKeyPage");
}

#[test]
fn what_is_outside_the_capability_is_refused() {
    let program = Program::new(Duration::ZERO);
    let window = program.window();
    let refused = |window: &WebviewWindow<MockRuntime>, from: &str, command: &str| {
        let content = json!({ "request": { "type": "about" } });
        let refusal = invoke(window, from, command, content).unwrap_err();
        let refusal = refusal.as_str().unwrap().to_owned();
        assert!(refusal.contains("not allowed"), "{command}: {refusal}");
    };

    for command in [
        "plugin:window|close",
        "plugin:window|set_title",
        "plugin:webview|create_webview_window",
        "plugin:event|emit",
        "plugin:path|resolve_directory",
        "plugin:app|version",
        "eraseEverything",
    ] {
        refused(&window, HOME, command);
    }
    // The permissions are of the page of the main window, and of nothing else.
    refused(&window, "https://example.com", "call");
    let other = WebviewWindowBuilder::new(&program.app, "other", Default::default());
    refused(&other.build().unwrap(), HOME, "call");
}

#[test]
fn icons_and_news_come_while_the_iphone_is_changed() {
    let program = Program::new(Duration::from_millis(20));
    let fingerprint = program.proposal();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let hearing = heard.clone();
    program.window().listen(news::EVENT, move |event| {
        let event: Value = serde_json::from_str(event.payload()).unwrap();
        hearing.lock().unwrap().push(event);
    });
    let service = program.app.state::<Arc<Service>>();
    assert!(!service.is_changing());

    let (ended, end) = mpsc::channel();
    let window = program.window();
    let writing = thread::spawn(move || {
        let request = json!({ "type": "write", "fingerprint": fingerprint });
        let written = invoke(&window, HOME, "call", json!({ "request": request }));
        ended.send(()).unwrap();
        written.unwrap()
    });
    eventually(|| service.is_changing());
    let icon = json!({ "type": "icon", "identifier": "com.waze.iphone" });
    let icon = program.call(icon).unwrap();
    let was_writing = end.try_recv().is_err();
    let written = writing.join().unwrap();

    assert!(icon.as_str().unwrap().starts_with("data:image/png;base64,"));
    assert!(was_writing);
    assert_eq!(written["outcome"], "done");
    assert!(!service.is_changing());
    let reading = json!({ "type": "write", "step": { "type": "reading" } });
    eventually(|| heard.lock().unwrap().first() == Some(&reading));
    eventually(|| heard.lock().unwrap().len() > 3);
}

#[test]
fn settings_go_to_the_folder_of_the_program() {
    let program = Program::new(Duration::ZERO);
    let mut settings = program.call(json!({ "type": "settings" })).unwrap();
    settings["theme"] = json!("dark");

    let request = json!({ "type": "saveSettings", "settings": settings });
    let saved = program.call(request).unwrap();

    assert_eq!(saved["theme"], "dark");
    assert!(program.folder.path().join("settings.json").is_file());
}

#[tokio::test]
async fn who_is_late_for_the_news_hears_the_next_ones() {
    let (teller, news) = broadcast::channel(2);
    for number in 1..=5 {
        teller.send(number).unwrap();
    }
    drop(teller);

    let heard = Mutex::new(Vec::new());
    news::forward(news, |number| heard.lock().unwrap().push(number)).await;

    assert_eq!(heard.into_inner().unwrap(), [4, 5]);
}

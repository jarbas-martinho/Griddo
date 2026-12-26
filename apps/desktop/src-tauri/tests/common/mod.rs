//! The program without a real window, reached as the page reaches it.

#![allow(dead_code, clippy::unwrap_used)]

use std::{path::Path, sync::Arc, time::Duration};

use griddo_service::{Computer, ICloud, MemoryVault};
use griddo_simulator::{SimulatedGateway, SimulatedIphone};
use serde_json::{Value, json};
use tauri::{
    App, Manager, WebviewWindow,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};
use tempfile::TempDir;

pub const HOME: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

pub struct Program {
    pub app: App<MockRuntime>,
    pub folder: TempDir,
}

impl Program {
    /// With a made-up iPhone on the cable, which takes this long for each answer.
    pub fn new(delay: Duration) -> Self {
        let iphones = [SimulatedIphone::demo(delay).into_shared()];
        let gateway = Arc::new(SimulatedGateway::new(iphones));
        Self::on(|folder| Computer {
            folder: folder.to_owned(),
            cable: Box::new(move |_| gateway.clone()),
            vault: Arc::new(MemoryVault::default()),
            address_books: Arc::new(ICloud),
        })
    }

    pub fn on(computer: impl FnOnce(&Path) -> Computer) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let app = griddo_app::builder(mock_builder());
        let app = app.build(griddo_app::context()).unwrap();
        griddo_app::start(&app, computer(folder.path())).unwrap();
        Self { app, folder }
    }

    pub fn window(&self) -> WebviewWindow<MockRuntime> {
        self.app.get_webview_window("main").unwrap()
    }

    pub fn call(&self, request: Value) -> Result<Value, Value> {
        invoke(&self.window(), HOME, "call", json!({ "request": request }))
    }
}

pub fn invoke(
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

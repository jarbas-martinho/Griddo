//! What the page can ask for. `build.rs` and the capability of the window name them too.
//!
//! Everything runs outside the main thread, which only takes care of the window.

use std::{fmt, fs, sync::Arc};

use griddo_service::{Failure, Request, Service};
use serde_json::Value;
use tauri::{AppHandle, Runtime, State};

/// Answers a request of the service.
#[tauri::command]
pub(crate) async fn call<R: Runtime>(
    app: AppHandle<R>,
    service: State<'_, Arc<Service>>,
    request: Request,
) -> Result<Value, Failure> {
    let name = format!("{request:?}");
    let changes_settings = matches!(request, Request::SaveSettings { .. });
    let answer = service.answer(request).await;
    match &answer {
        Ok(_) if changes_settings => crate::follow(&app, &service.settings().await?),
        Ok(_) => {}
        // The rest of the failure may name apps and folders.
        Err(Failure { code, .. }) => tracing::info!(request = name, code, "not answered"),
    }
    answer
}

/// Opens, in the browser of the person, the page where a provider gives keys.
#[tauri::command]
pub(crate) async fn open_key_page(provider: String) -> Result<(), Failure> {
    let provider = griddo_ai::provider(&provider)?;
    let page = provider.key_page.as_deref();
    let page = page.ok_or_else(|| failure("window.noKeyPage", "this provider gives no keys"))?;
    tauri_plugin_opener::open_url(page, None::<&str>).map_err(not_opened)
}

/// Opens the folder with the copies of the screens in the file manager.
#[tauri::command]
pub(crate) async fn open_copies_folder(service: State<'_, Arc<Service>>) -> Result<(), Failure> {
    let folder = service.copies_folder();
    fs::create_dir_all(folder).map_err(not_opened)?;
    tauri_plugin_opener::open_path(folder, None::<&str>).map_err(not_opened)
}

fn not_opened(error: impl fmt::Display) -> Failure {
    failure("window.notOpened", error)
}

fn failure(code: &str, detail: impl fmt::Display) -> Failure {
    tracing::info!(code, "not opened");
    Failure {
        code: code.to_owned(),
        detail: detail.to_string(),
    }
}

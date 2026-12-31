//! What the page can ask for. `build.rs` and the capability of the window name them too.
//!
//! Everything runs outside the main thread, which only takes care of the window.

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use griddo_service::{Failure, Request, Service};
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

use crate::window;

/// How the last search for iPhones ended: the code of the failure, or `None` when it went well. The
/// page searches all the time, so the log only gets what is different from the time before.
#[derive(Debug, Default)]
pub(crate) struct LastSearch(Mutex<Option<Option<String>>>);

impl LastSearch {
    fn is_the_same(&self, answer: &Result<Value, Failure>) -> bool {
        let code = answer.as_ref().err().map(|failure| failure.code.clone());
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        last.replace(code.clone()) == Some(code)
    }
}

/// Answers a request of the service.
#[tauri::command]
pub(crate) async fn call<R: Runtime>(
    app: AppHandle<R>,
    service: State<'_, Arc<Service>>,
    last_search: State<'_, LastSearch>,
    request: Request,
) -> Result<Value, Failure> {
    let name = format!("{request:?}");
    let searches = matches!(request, Request::Devices);
    let changes_settings = matches!(request, Request::SaveSettings { .. });
    let answer = service.answer(request).await;
    if changes_settings && answer.is_ok() {
        crate::follow(&app, &service.settings().await?);
    }
    if searches && last_search.is_the_same(&answer) {
        return answer;
    }
    match &answer {
        // The rest of the failure may name apps and folders.
        Err(Failure { code, .. }) => tracing::info!(request = name, code, "not answered"),
        Ok(_) if searches => tracing::info!(request = name, "answered"),
        Ok(_) => {}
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
    let folder = folder.map_err(|error| not_opened(error.detail))?;
    tauri_plugin_opener::open_path(folder, None::<&str>).map_err(not_opened)
}

/// Opens the folder with the copies of the contacts of the open account.
#[tauri::command]
pub(crate) async fn open_contact_copies_folder(
    service: State<'_, Arc<Service>>,
) -> Result<(), Failure> {
    let folder = service.contact_copies_folder().await;
    let folder = folder.map_err(|error| not_opened(error.detail))?;
    tauri_plugin_opener::open_path(folder, None::<&str>).map_err(not_opened)
}

/// Opens, in the browser of the person, the page where Apple gives passwords for apps.
#[tauri::command]
pub(crate) async fn open_password_page() -> Result<(), Failure> {
    let page = griddo_service::PASSWORD_PAGE;
    tauri_plugin_opener::open_url(page, None::<&str>).map_err(not_opened)
}

/// Opens, in the browser of the person, the page where a chat with Claude starts. The page never
/// says what goes along, so nothing about the iPhone can be in the address.
#[tauri::command]
pub(crate) async fn open_claude_page() -> Result<(), Failure> {
    let page = griddo_service::CLAUDE_PAGE;
    tauri_plugin_opener::open_url(page, None::<&str>).map_err(not_opened)
}

/// Asks, in a window of the system, for the folder that gets the copies of the photos. The page
/// only learns what was chosen, and has no way to choose one by itself.
#[tauri::command]
pub(crate) async fn choose_export_folder<R: Runtime>(
    app: AppHandle<R>,
    service: State<'_, Arc<Service>>,
) -> Result<Option<String>, Failure> {
    let (tell, chosen) = oneshot::channel();
    let mut question = app.dialog().file();
    if let Some(page) = app.get_webview_window(window::LABEL) {
        question = question.set_parent(&page);
    }
    question.pick_folder(move |folder| {
        // Nobody waits for it when the app is closing.
        let _ = tell.send(folder);
    });
    let Some(folder) = chosen.await.ok().flatten() else {
        return Ok(None);
    };
    let folder = folder.into_path().map_err(not_opened)?;
    let shown = folder.display().to_string();
    service.set_export_folder(folder);
    Ok(Some(shown))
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

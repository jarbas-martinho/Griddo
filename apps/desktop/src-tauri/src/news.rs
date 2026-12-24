//! What the page hears without asking.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::window;

/// Carries each event of the service.
pub const EVENT: &str = "service-event";

/// Says that the person tried to close the window and it stayed, because the iPhone is being
/// changed.
pub const CLOSE_REFUSED: &str = "close-refused";

/// Passes on all the news until there can be no more. When there were too many to keep, the oldest
/// ones are lost and the others go on.
pub async fn forward<T: Clone>(mut news: Receiver<T>, tell: impl Fn(T)) {
    loop {
        match news.recv().await {
            Ok(event) => tell(event),
            Err(RecvError::Lagged(lost)) => tracing::warn!(lost, "the page is behind the news"),
            Err(RecvError::Closed) => return,
        }
    }
}

/// Only the page of the window hears it.
pub(crate) fn tell<R: Runtime>(app: &AppHandle<R>, event: &str, content: impl Serialize + Clone) {
    if let Err(error) = app.emit_to(window::LABEL, event, content) {
        tracing::warn!(event, %error, "the page could not hear the news");
    }
}

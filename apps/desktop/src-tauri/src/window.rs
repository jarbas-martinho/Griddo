//! The window: its colors, when it appears and when it cannot close.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use griddo_service::Theme as Chosen;
use tauri::{
    AppHandle, Manager, Runtime, Theme, Url, WebviewWindow, WebviewWindowBuilder, Window,
    WindowEvent, async_runtime, webview::PageLoadEvent, window::Color,
};

use crate::{is_changing, news};

/// The only window. Its size and its page are in `tauri.conf.json`.
pub(crate) const LABEL: &str = "main";

/// The colors behind the page, `--side` in `tokens.css`.
const LIGHT: Color = Color(0xef, 0xf5, 0xf4, 0xff);
const DARK: Color = Color(0x0c, 0x1a, 0x1c, 0xff);

/// How long the page can take to be drawn. After that the window appears as it is.
const PATIENCE: Duration = Duration::from_secs(4);

/// Opens the window, which only appears when there is something to see.
pub(crate) fn open<R: Runtime>(app: &AppHandle<R>, chosen: Chosen) -> tauri::Result<()> {
    let windows = &app.config().app.windows;
    let config = windows.iter().find(|window| window.label == LABEL);
    let config = config.ok_or(tauri::Error::WindowNotFound)?;
    let theme = native(chosen);

    let seen = Arc::new(AtomicBool::new(false));
    let drawn = seen.clone();
    let pages = pages_of(app);
    let window = WebviewWindowBuilder::from_config(app, config)?
        .visible(false)
        .theme(theme)
        .background_color(background(theme.unwrap_or(Theme::Light)))
        // On Windows, F5 would start the page again and lose where the person was.
        .browser_accelerator_keys(false)
        .on_navigation(pages)
        .on_page_load(move |window, load| {
            if load.event() == PageLoadEvent::Finished {
                show(&window, &drawn);
            }
        })
        .build()?;
    paint(&window, theme);

    async_runtime::spawn(async move {
        tokio::time::sleep(PATIENCE).await;
        if show(&window, &seen) {
            tracing::warn!("the page took too long to be drawn");
        }
    });
    Ok(())
}

/// Makes the window appear, once. Tells whether it did now.
fn show<R: Runtime>(window: &WebviewWindow<R>, seen: &AtomicBool) -> bool {
    let is_first = !seen.swap(true, Ordering::SeqCst);
    if is_first && let Err(error) = window.show() {
        tracing::error!(%error, "the window could not appear");
    }
    is_first
}

/// Nothing takes the place of the page: neither a link nor a file that falls on the window.
fn pages_of<R: Runtime>(app: &AppHandle<R>) -> impl Fn(&Url) -> bool + Send + 'static {
    let dev = app.config().build.dev_url.clone();
    let dev = dev.filter(|_| tauri::is_dev()).map(|url| url.origin());
    move |url| {
        // The second one is how Windows sees the first.
        url.scheme() == "tauri"
            || url.host_str() == Some("tauri.localhost")
            || dev.as_ref() == Some(&url.origin())
    }
}

/// Another copy of the program was started, and it gives its place to this one.
pub(crate) fn bring_to_front<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let shown = window.unminimize().and_then(|()| window.show());
    if let Err(error) = shown.and_then(|()| window.set_focus()) {
        tracing::warn!(%error, "the window could not come to the front");
    }
}

/// Gives the window the theme of the settings, from the title bar to what is behind the page.
pub(crate) fn follow<R: Runtime>(app: &AppHandle<R>, chosen: Chosen) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let theme = native(chosen);
    if let Err(error) = window.set_theme(theme) {
        tracing::warn!(%error, "the title bar could not change its theme");
    }
    paint(&window, theme);
}

pub(crate) fn on_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } if refuses_to_close(window.app_handle()) => {
            api.prevent_close();
        }
        // The system changed between day and night.
        WindowEvent::ThemeChanged(theme) => {
            if let Some(window) = window.app_handle().get_webview_window(LABEL) {
                paint(&window, Some(*theme));
            }
        }
        _ => {}
    }
}

/// Whether the window has to stay, because the iPhone would be left halfway. The page then says
/// so to the person.
pub(crate) fn refuses_to_close<R: Runtime>(app: &AppHandle<R>) -> bool {
    // Without a window there is nobody to tell, and the program waits before it ends.
    let refuses = is_changing(app) && app.get_webview_window(LABEL).is_some();
    if refuses {
        tracing::info!("the window stays until the change ends");
        news::tell(app, news::CLOSE_REFUSED, ());
    }
    refuses
}

/// Without a theme, the color is the one of the system.
fn paint<R: Runtime>(window: &WebviewWindow<R>, theme: Option<Theme>) {
    let theme = theme.or_else(|| window.theme().ok());
    let color = background(theme.unwrap_or(Theme::Light));
    if let Err(error) = window.set_background_color(Some(color)) {
        tracing::warn!(%error, "the background could not change");
    }
}

fn background(theme: Theme) -> Color {
    match theme {
        Theme::Dark => DARK,
        _ => LIGHT,
    }
}

/// `None` is the theme of the system.
fn native(chosen: Chosen) -> Option<Theme> {
    match chosen {
        Chosen::System => None,
        Chosen::Light => Some(Theme::Light),
        Chosen::Dark => Some(Theme::Dark),
    }
}

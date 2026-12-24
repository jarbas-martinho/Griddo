//! The menu of macOS, which is where its shortcuts for text and windows come from.
//!
//! The usual one has a Quit that ends the program without asking, so this one has its own.

use griddo_core::topics::Language;
use griddo_service::Settings;
use tauri::{
    AppHandle, Runtime,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
};

const QUIT: &str = "quit";

struct Texts {
    about: &'static str,
    services: &'static str,
    hide: &'static str,
    hide_others: &'static str,
    show_all: &'static str,
    quit: &'static str,
    edit: &'static str,
    undo: &'static str,
    redo: &'static str,
    cut: &'static str,
    copy: &'static str,
    paste: &'static str,
    select_all: &'static str,
    window: &'static str,
    minimize: &'static str,
    zoom: &'static str,
    full_screen: &'static str,
    close: &'static str,
}

const EN_US: Texts = Texts {
    about: "About Griddo",
    services: "Services",
    hide: "Hide Griddo",
    hide_others: "Hide Others",
    show_all: "Show All",
    quit: "Quit Griddo",
    edit: "Edit",
    undo: "Undo",
    redo: "Redo",
    cut: "Cut",
    copy: "Copy",
    paste: "Paste",
    select_all: "Select All",
    window: "Window",
    minimize: "Minimize",
    zoom: "Zoom",
    full_screen: "Enter Full Screen",
    close: "Close Window",
};

const PT_BR: Texts = Texts {
    about: "Sobre o Griddo",
    services: "Serviços",
    hide: "Ocultar Griddo",
    hide_others: "Ocultar Outros",
    show_all: "Mostrar Tudo",
    quit: "Encerrar Griddo",
    edit: "Editar",
    undo: "Desfazer",
    redo: "Refazer",
    cut: "Cortar",
    copy: "Copiar",
    paste: "Colar",
    select_all: "Selecionar Tudo",
    window: "Janela",
    minimize: "Minimizar",
    zoom: "Zoom",
    full_screen: "Usar Tela Cheia",
    close: "Fechar Janela",
};

/// Makes the menu in the chosen language. The other systems have none. macOS only lets the main
/// thread do it.
pub(crate) fn open<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if cfg!(target_os = "macos") {
        write(app, settings);
    }
}

/// Writes the menu again, where there is one, in the language that was chosen now.
pub(crate) fn follow<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if app.menu().is_some() {
        write(app, settings);
    }
}

fn write<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    let texts = match settings.language.unwrap_or_default() {
        Language::EnUs => &EN_US,
        Language::PtBr => &PT_BR,
    };
    if let Err(error) = menu(app, texts).and_then(|menu| app.set_menu(menu)) {
        tracing::warn!(%error, "the menu could not be made");
    }
}

fn menu<R: Runtime>(app: &AppHandle<R>, texts: &Texts) -> tauri::Result<Menu<R>> {
    let griddo = Submenu::with_items(
        app,
        "Griddo",
        true,
        &[
            &PredefinedMenuItem::about(app, Some(texts.about), None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, Some(texts.services))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(texts.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(texts.hide_others))?,
            &PredefinedMenuItem::show_all(app, Some(texts.show_all))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT, texts.quit, true, Some("Cmd+Q"))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        texts.edit,
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(texts.undo))?,
            &PredefinedMenuItem::redo(app, Some(texts.redo))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some(texts.cut))?,
            &PredefinedMenuItem::copy(app, Some(texts.copy))?,
            &PredefinedMenuItem::paste(app, Some(texts.paste))?,
            &PredefinedMenuItem::select_all(app, Some(texts.select_all))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        texts.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(texts.minimize))?,
            &PredefinedMenuItem::maximize(app, Some(texts.zoom))?,
            &PredefinedMenuItem::fullscreen(app, Some(texts.full_screen))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, Some(texts.close))?,
        ],
    )?;
    Menu::with_items(app, &[&griddo, &edit, &window])
}

pub(crate) fn on_event<R: Runtime>(app: &AppHandle<R>, event: &MenuEvent) {
    // This way of quitting asks first, as closing the window does.
    if event.id() == QUIT {
        app.exit(0);
    }
}

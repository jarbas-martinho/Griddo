//! The window of Griddo.
//!
//! It takes the requests of the page to [`griddo_service`] and brings the replies and the news
//! back. There are no rules here: the page can only ask for what [`commands`] has, and it never
//! gives an address or a path.

pub mod commands;
pub mod logs;
mod menu;
pub mod news;
mod window;

use std::{sync::Arc, thread, time::Duration};

use griddo_core::backup::create_private_folder;
use griddo_service::{Computer, Event, Service, Settings};
use tauri::{
    App, AppHandle, Builder, Context, Manager, RunEvent, Runtime, Wry, async_runtime,
    generate_context, generate_handler,
};

/// The program, from the start to the end. Tauri ends the process by itself when all goes well.
pub fn run() -> tauri::Result<()> {
    // The other copy has to be found before this one opens any file.
    let one_copy = tauri_plugin_single_instance::init(|app, _, _| window::bring_to_front(app));
    let app = builder(Builder::<Wry>::new().plugin(one_copy))
        .setup(|app| {
            // In a company, Windows takes the other data folder from one computer to the next.
            let folder = app.path().app_local_data_dir()?;
            // On Linux the log goes inside, and would create it for everyone to open.
            let private = create_private_folder(&folder);
            if let Err(error) = logs::start(app.handle()) {
                eprintln!("the log could not be opened: {error}");
            }
            if let Err(error) = private {
                tracing::warn!(%error, "the folder of the copies could not be created");
            }
            start(app, Computer::with_cable(folder)).inspect_err(|error| {
                tracing::error!(%error, "the window could not be opened");
            })?;
            menu::open(app.handle(), &chosen(&app.state::<Arc<Service>>()));
            Ok(())
        })
        .build(context())?;
    app.run(|app, event| match event {
        RunEvent::ExitRequested { api, .. } if window::refuses_to_close(app) => api.prevent_exit(),
        RunEvent::Exit => finish_the_change(app),
        _ => {}
    });
    Ok(())
}

/// The configuration of the window, its permissions and, in a release, the page.
pub fn context<R: Runtime>() -> Context<R> {
    generate_context!()
}

/// What the program answers, on any runtime of Tauri.
pub fn builder<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        .plugin(tauri_plugin_dialog::init())
        .enable_macos_default_menu(false)
        .invoke_handler(generate_handler![
            commands::call,
            commands::choose_export_folder,
            commands::open_claude_page,
            commands::open_contact_copies_folder,
            commands::open_copies_folder,
            commands::open_key_page,
            commands::open_password_page,
        ])
        .on_menu_event(|app, event| menu::on_event(app, &event))
        .on_window_event(window::on_event)
}

/// Prepares the service and opens the window.
pub fn start<R: Runtime>(app: &App<R>, computer: Computer) -> tauri::Result<()> {
    let app = app.handle();
    let service = Arc::new(Service::new(computer));
    app.manage(service.clone());
    app.manage(commands::LastSearch::default());
    let settings = chosen(&service);

    let page = app.clone();
    async_runtime::spawn(news::forward(service.events(), move |event: Event| {
        news::tell(&page, news::EVENT, event);
    }));
    window::open(app, settings.theme)?;
    tracing::info!(version = %app.package_info().version, system = std::env::consts::OS, "started");
    Ok(())
}

/// The settings are in memory, so this does not wait.
fn chosen(service: &Service) -> Settings {
    async_runtime::block_on(service.settings()).unwrap_or_default()
}

/// Takes what the person chose to what is not the page.
pub(crate) fn follow<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    window::follow(app, settings.theme);
    menu::follow(app, settings);
}

pub(crate) fn is_changing<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<Arc<Service>>()
        .is_some_and(|service| service.is_changing())
}

/// Some ways to quit do not ask first: the Dock of macOS, or the system when it shuts down. The
/// program then goes on without the window until nothing is halfway any more.
fn finish_the_change<R: Runtime>(app: &AppHandle<R>) {
    if !is_changing(app) {
        return;
    }
    tracing::warn!("asked to quit during a change, which has to end first");
    // The app being removed goes to the end, and the next ones stay.
    let service = app.state::<Arc<Service>>();
    drop(async_runtime::block_on(service.stop_removal()));
    // The same goes for the contact being written.
    drop(async_runtime::block_on(service.stop_contacts()));
    // And for the photo being copied.
    drop(async_runtime::block_on(service.stop_photos()));
    while service.is_changing() {
        thread::sleep(Duration::from_millis(50));
    }
}

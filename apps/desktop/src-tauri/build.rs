//! Checks the configuration of the window and gives the program its icon and its permissions.

use tauri_build::{AppManifest, Attributes};

/// Everything that a page can ask for. What is not here is refused before it reaches the program.
const COMMANDS: &[&str] = &[
    "call",
    "choose_export_folder",
    "open_claude_page",
    "open_contact_copies_folder",
    "open_copies_folder",
    "open_key_page",
    "open_password_page",
];

fn main() -> tauri_build::Result<()> {
    let manifest = AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(Attributes::new().app_manifest(manifest))
}

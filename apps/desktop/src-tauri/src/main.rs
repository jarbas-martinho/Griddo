//! The Griddo program.

// Without this, Windows opens a console together with the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    match griddo_app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Griddo could not start: {error}");
            ExitCode::FAILURE
        }
    }
}

//! Yee-haw's app: a board window to switch, add, edit and remove accounts, and the same board in
//! a panel under a menu bar icon for quick switches.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod engine;
mod events;
mod main_window;
mod panel;
mod tray;
mod watch;

use std::process::ExitCode;
use tauri::RunEvent;
use tauri_plugin_autostart::MacosLauncher;

/// Passed by the login item: start quietly in the menu bar, without opening the window.
const BACKGROUND_FLAG: &str = "--background";

fn main() -> ExitCode {
    let engine = match engine::Engine::from_environment() {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("Yee-haw cannot start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let app = tauri::Builder::default()
        // Opening Yee-haw while it runs brings its window forward instead of starting a second copy.
        .plugin(tauri_plugin_single_instance::init(
            |app, _arguments, _folder| main_window::show(app),
        ))
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![BACKGROUND_FLAG]),
        ))
        .manage(engine)
        .manage(panel::PanelVisibility::default())
        .invoke_handler(tauri::generate_handler![
            commands::panel_state,
            commands::init_account,
            commands::import_setup,
            commands::switch_account,
            commands::add_account,
            commands::edit_account,
            commands::remove_account,
            commands::hide_panel,
            commands::quit,
        ])
        .setup(|app| {
            tray::create(app.handle())?;
            watch::start(app.handle())?;
            if std::env::args().any(|argument| argument == BACKGROUND_FLAG) {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            } else {
                main_window::show(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            panel::on_window_event(window, event);
            main_window::on_window_event(window, event);
        })
        .build(tauri::generate_context!());
    let app = match app {
        Ok(app) => app,
        Err(error) => {
            eprintln!("Yee-haw cannot start: {error}");
            return ExitCode::FAILURE;
        }
    };
    app.run(|app, event| {
        // Clicking Yee-haw in the Dock or Finder while its window is closed opens it again.
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            main_window::show(app);
        }
    });
    ExitCode::SUCCESS
}

/// Window operations happen in event handlers that have nobody to return an error to.
fn report(outcome: tauri::Result<()>, action: &str) {
    if let Err(error) = outcome {
        eprintln!("Yee-haw: {action} failed: {error}");
    }
}

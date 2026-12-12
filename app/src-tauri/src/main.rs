//! Yee-haw's menu bar app: a tray icon whose panel switches, adds, renames and removes accounts.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod engine;
mod panel;
mod tray;
mod watch;

use std::process::ExitCode;
use tauri_plugin_autostart::MacosLauncher;

fn main() -> ExitCode {
    let engine = match engine::Engine::from_environment() {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("Yee-haw cannot start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let outcome = tauri::Builder::default()
        // A second launch opens the running app's panel instead of adding another icon.
        .plugin(tauri_plugin_single_instance::init(
            |app, _arguments, _folder| {
                panel::show(app);
            },
        ))
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(engine)
        .manage(panel::PanelVisibility::default())
        .invoke_handler(tauri::generate_handler![
            commands::panel_state,
            commands::init_account,
            commands::import_setup,
            commands::switch_account,
            commands::add_account,
            commands::rename_account,
            commands::set_avatar,
            commands::remove_account,
            commands::hide_panel,
            commands::quit,
        ])
        .setup(|app| {
            // A menu bar app: no Dock icon and no app menu.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            tray::create(app.handle())?;
            watch::start(app.handle())?;
            Ok(())
        })
        .on_window_event(panel::on_window_event)
        .run(tauri::generate_context!());
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Yee-haw stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

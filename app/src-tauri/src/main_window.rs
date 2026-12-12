//! The app's window, with the board of accounts. Yee-haw shows a Dock icon while this window is
//! open; closing it leaves Yee-haw in the menu bar.

use crate::{
    events::{RIDE_REQUESTED, SHOWN},
    report,
};
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};

pub const MAIN: &str = "main";

pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    #[cfg(target_os = "macos")]
    report(
        app.set_activation_policy(tauri::ActivationPolicy::Regular),
        "showing the Dock icon",
    );
    report(window.unminimize(), "restoring the window");
    report(window.show(), "showing the window");
    report(window.set_focus(), "focusing the window");
    report(app.emit_to(MAIN, SHOWN, ()), "telling the window it opened");
}

/// Opens the window and asks there whether to switch to the account with this command name.
pub fn ask_to_ride(app: &AppHandle, command: &str) {
    show(app);
    report(
        app.emit_to(MAIN, RIDE_REQUESTED, command),
        "asking the window to confirm the switch",
    );
}

/// Closing the window hides it; only Quit ends Yee-haw.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    if window.label() != MAIN {
        return;
    }
    api.prevent_close();
    report(window.hide(), "hiding the window");
    #[cfg(target_os = "macos")]
    report(
        window
            .app_handle()
            .set_activation_policy(tauri::ActivationPolicy::Accessory),
        "hiding the Dock icon",
    );
}

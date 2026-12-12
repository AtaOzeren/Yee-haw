//! The panel window under the tray icon: it opens on a click and closes when it loses focus.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};
use tauri_plugin_positioner::{Position, WindowExt};

pub const PANEL: &str = "panel";
pub const PANEL_OPENED: &str = "panel-opened";

/// Clicking the tray icon while the panel is open first takes focus away from the panel, which
/// hides it; the click itself must then not open it again.
const REOPEN_GUARD: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct PanelVisibility {
    hidden_by_blur_at: Mutex<Option<Instant>>,
}

impl PanelVisibility {
    fn record_blur(&self) {
        *self.lock() = Some(Instant::now());
    }

    fn just_hidden(&self) -> bool {
        self.lock()
            .is_some_and(|hidden_at| hidden_at.elapsed() < REOPEN_GUARD)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        self.hidden_by_blur_at
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub fn toggle(app: &AppHandle) {
    let Some(window) = app.get_webview_window(PANEL) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide(app);
    } else if !app.state::<PanelVisibility>().just_hidden() {
        show(app);
    }
}

pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window(PANEL) else {
        return;
    };
    // The tray position is known only after the first click on the icon.
    if window.move_window(Position::TrayCenter).is_err() {
        report(window.move_window(Position::TopRight), "placing the panel");
    }
    report(window.show(), "showing the panel");
    report(window.set_focus(), "focusing the panel");
    report(
        app.emit_to(PANEL, PANEL_OPENED, ()),
        "telling the panel it opened",
    );
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PANEL) {
        report(window.hide(), "hiding the panel");
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == PANEL && matches!(event, WindowEvent::Focused(false)) {
        window.state::<PanelVisibility>().record_blur();
        report(window.hide(), "hiding the panel");
    }
}

/// Window operations happen in event handlers that have nobody to return an error to.
fn report(outcome: tauri::Result<()>, action: &str) {
    if let Err(error) = outcome {
        eprintln!("Yee-haw: {action} failed: {error}");
    }
}

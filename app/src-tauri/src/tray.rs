use crate::{engine::Engine, main_window, panel};
use tauri::{
    AppHandle, Manager,
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use yeehaw_core::Error;

const TRAY_ID: &str = "main";
const MENU_OPEN: &str = "open";
const MENU_QUIT: &str = "quit";

/// Left click opens the quick-switch panel; right click shows a plain menu.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, MENU_OPEN, "Open Yee-haw", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit Yee-haw", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &PredefinedMenuItem::separator(app)?, &quit])?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_OPEN => main_window::show(app),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                panel::toggle(tray.app_handle());
            }
        })
        .build(app)?;
    refresh(app);
    Ok(())
}

/// Shows the active account's name next to the icon, or a warning when accounts cannot be read.
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let active = app
        .state::<Engine>()
        .manager()
        .and_then(|manager| manager.active_account());
    let (title, tooltip) = match active {
        Ok(account) => (
            Some(account.name.to_string()),
            format!("Yee-haw: {}", account.name),
        ),
        Err(Error::NotInitialized) => (None, "Yee-haw: not set up yet".to_owned()),
        Err(error) => (Some("!".to_owned()), format!("Yee-haw: {error}")),
    };
    if let Err(error) = tray
        .set_title(title)
        .and_then(|()| tray.set_tooltip(Some(tooltip)))
    {
        eprintln!("Yee-haw: updating the menu bar failed: {error}");
    }
}

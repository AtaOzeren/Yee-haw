//! The menu bar icon: the active account's name next to a hat, and a menu (on either click)
//! that lists every account, opens the window and quits. On Windows it is in the system tray,
//! which shows no text next to icons: there the name is in the tooltip and ticked in the menu.

use crate::{commands, engine::Engine, main_window};
use tauri::{
    AppHandle, Manager, Wry,
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};
use yeehaw_core::{AccountSummary, Error};

const TRAY_ID: &str = "main";
const MENU_OPEN: &str = "open";
const MENU_QUIT: &str = "quit";
/// Account items carry the account's command name after this prefix.
const ACCOUNT_ITEM_PREFIX: &str = "account:";
/// The menu bar shows at most this many characters of the active account's name, so a long
/// name does not push other menu bar items aside. The menu and the tooltip show all of it.
const MENU_BAR_NAME_MAX_CHARS: usize = 6;
/// The hat, as a black template image. Its canvas is exactly as wide as the brim: see-through
/// columns beside the hat would widen the item and push the name away from the hat.
#[cfg(target_os = "macos")]
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");
/// The hat on its own sunset, because the taskbar can be light or dark.
#[cfg(not(target_os = "macos"))]
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray-windows.png");

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let icon = Image::from_bytes(TRAY_ICON)?;
    let builder = TrayIconBuilder::with_id(TRAY_ID);
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.icon(icon);
    builder
        .menu(&build_menu(app, &[])?)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| on_menu_item(app, event.id.as_ref()))
        .build(app)?;
    refresh(app);
    Ok(())
}

/// Picking an account switches to it straight away.
fn on_menu_item(app: &AppHandle, id: &str) {
    match id {
        MENU_OPEN => main_window::show(app),
        MENU_QUIT => app.exit(0),
        _ => {
            if let Some(command) = id.strip_prefix(ACCOUNT_ITEM_PREFIX) {
                // The menu ticks a clicked item by itself; rebuilding it shows the truth again.
                refresh(app);
                ride(app, command.to_owned());
            }
        }
    }
}

/// Switches in the background; the window opens only when the switch needs an answer or went
/// wrong.
fn ride(app: &AppHandle, command: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(trouble) = commands::switch_from_menu_bar(app.clone(), command).await {
            main_window::show_ride_trouble(&app, &trouble);
        }
    });
}

/// Puts the active account's name next to the icon and rebuilds the menu, or shows a warning
/// when accounts cannot be read.
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let summaries = app
        .state::<Engine>()
        .manager()
        .and_then(|manager| manager.summaries());
    let (title, tooltip, accounts) = match summaries {
        Ok(accounts) => {
            let active = accounts
                .iter()
                .find(|summary| summary.active)
                .map(|summary| summary.account.name.as_str());
            let tooltip = format!("Yee-haw: {}", active.unwrap_or("no account"));
            (active.map(menu_bar_title), tooltip, accounts)
        }
        Err(Error::NotInitialized) => (None, "Yee-haw: not set up yet".to_owned(), Vec::new()),
        Err(error) => (
            Some("!".to_owned()),
            format!("Yee-haw: {error}"),
            Vec::new(),
        ),
    };
    let updated = build_menu(app, &accounts).and_then(|menu| {
        tray.set_menu(Some(menu))?;
        tray.set_title(title)?;
        tray.set_tooltip(Some(tooltip))
    });
    if let Err(error) = updated {
        eprintln!("Yee-haw: updating the menu bar failed: {error}");
    }
}

/// An account name as the menu bar shows it: cut after a few characters, with "…" in place of
/// the rest.
fn menu_bar_title(name: &str) -> String {
    if name.chars().count() <= MENU_BAR_NAME_MAX_CHARS {
        return name.to_owned();
    }
    let kept: String = name.chars().take(MENU_BAR_NAME_MAX_CHARS).collect();
    format!("{}…", kept.trim_end())
}

fn build_menu(app: &AppHandle, accounts: &[AccountSummary]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for summary in accounts {
        let id = format!("{ACCOUNT_ITEM_PREFIX}{}", summary.account.command);
        let item = CheckMenuItem::with_id(
            app,
            id,
            summary.account.name.as_str(),
            true,
            summary.active,
            None::<&str>,
        )?;
        menu.append(&item)?;
    }
    if !accounts.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        MENU_OPEN,
        "Open Yee-haw",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_QUIT,
        "Quit Yee-haw",
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names_are_shown_whole() {
        assert_eq!(menu_bar_title("Ata"), "Ata");
        assert_eq!(menu_bar_title("Zeynep"), "Zeynep");
    }

    #[test]
    fn long_names_are_cut_after_six_characters() {
        assert_eq!(menu_bar_title("deputy.morgan"), "deputy…");
        assert_eq!(menu_bar_title("Zeyneps"), "Zeynep…");
    }

    #[test]
    fn cuts_count_characters_not_bytes() {
        assert_eq!(menu_bar_title("Işıkçığım"), "Işıkçı…");
    }

    #[test]
    fn a_cut_drops_the_space_before_the_ellipsis() {
        assert_eq!(menu_bar_title("Ahmet Yılmaz"), "Ahmet…");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_tray_icon_brings_its_own_background() {
        const SIZE_PX: u32 = 32;
        const OPAQUE: u8 = 255;

        let icon = Image::from_bytes(TRAY_ICON).expect("tray-windows.png is a PNG");
        assert_eq!((icon.width(), icon.height()), (SIZE_PX, SIZE_PX));
        let (pixels, _) = icon.rgba().as_chunks::<4>();
        let opaque = pixels
            .iter()
            .filter(|&&[_, _, _, alpha]| alpha == OPAQUE)
            .count();
        // All but the rounded corners.
        assert!(opaque * 10 > pixels.len() * 9, "{opaque} opaque pixels");
    }
}

/// The icon as the macOS menu bar needs it.
#[cfg(all(test, target_os = "macos"))]
mod menu_bar_icon {
    use super::*;

    /// The menu bar is 22 points high and draws a taller icon at that height, so a 44-pixel icon
    /// keeps two pixels to the point and stays sharp on Retina screens.
    const ICON_HEIGHT_PX: u32 = 44;
    /// Antialiasing may leave the brim's tips a pixel short of the canvas's sides.
    const SIDE_MARGIN_MAX_PX: usize = 1;
    /// Pixels at least this opaque count as part of the hat.
    const VISIBLE_ALPHA_MIN: u8 = 20;

    fn width_in_pixels(icon: &Image<'_>) -> usize {
        usize::try_from(icon.width()).expect("an icon's width fits in usize")
    }

    /// The first and last pixel columns in which the icon shows anything.
    fn visible_columns(icon: &Image<'_>) -> Option<(usize, usize)> {
        let width = width_in_pixels(icon);
        let (pixels, _) = icon.rgba().as_chunks::<4>();
        pixels
            .iter()
            .enumerate()
            .filter(|&(_, &[_, _, _, alpha])| alpha >= VISIBLE_ALPHA_MIN)
            .map(|(index, _)| index % width)
            .fold(None, |bounds, column| match bounds {
                None => Some((column, column)),
                Some((first, last)) => Some((first.min(column), last.max(column))),
            })
    }

    #[test]
    fn the_tray_icon_is_sharp_at_menu_bar_height() {
        let icon = Image::from_bytes(TRAY_ICON).expect("tray.png is a PNG");
        assert_eq!(icon.height(), ICON_HEIGHT_PX);
    }

    #[test]
    fn the_hat_reaches_both_sides_of_the_tray_icon() {
        let icon = Image::from_bytes(TRAY_ICON).expect("tray.png is a PNG");
        let (first, last) = visible_columns(&icon).expect("tray.png shows the hat");
        let right_margin = width_in_pixels(&icon) - 1 - last;
        assert!(
            first <= SIDE_MARGIN_MAX_PX && right_margin <= SIDE_MARGIN_MAX_PX,
            "the hat leaves {first} px on the left and {right_margin} px on the right"
        );
    }
}

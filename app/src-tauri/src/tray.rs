//! The menu bar icon: a hat, and a menu (on either click) that lists the accounts of each service
//! under a heading, opens the window and quits. On Windows and Linux it is in the system tray.

use crate::{
    commands::{self, Ride},
    engine::Engine,
    main_window,
};
use tauri::{
    AppHandle, Manager, Wry,
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};
use yeehaw_core::{AccountSummary, Service};

const TRAY_ID: &str = "main";
const MENU_OPEN: &str = "open";
const MENU_QUIT: &str = "quit";
/// Account items carry the service and the account's command name after this prefix.
const ACCOUNT_ITEM_PREFIX: &str = "account";
const ITEM_SEPARATOR: char = ':';
/// The hat, as a black template image. Its canvas is exactly as wide as the brim: see-through
/// columns beside the hat would only widen the item.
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
        .tooltip(tooltip(&[]))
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
            if let Some(picked) = account_in(id) {
                // The menu ticks a clicked item by itself; rebuilding it shows the truth again.
                refresh(app);
                ride(app, picked);
            }
        }
    }
}

fn account_item_id(service: Service, command: &str) -> String {
    [ACCOUNT_ITEM_PREFIX, service.id(), command].join(&ITEM_SEPARATOR.to_string())
}

fn account_in(item_id: &str) -> Option<Ride> {
    let mut fields = item_id.splitn(3, ITEM_SEPARATOR);
    if fields.next()? != ACCOUNT_ITEM_PREFIX {
        return None;
    }
    let id = fields.next()?;
    Some(Ride {
        service: Service::ALL
            .into_iter()
            .find(|service| service.id() == id)?,
        command: fields.next()?.to_owned(),
    })
}

/// Switches in the background; the window opens only when the switch needs an answer or went
/// wrong.
fn ride(app: &AppHandle, picked: Ride) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(trouble) = commands::switch_from_menu_bar(app.clone(), picked).await {
            main_window::show_ride_trouble(&app, &trouble);
        }
    });
}

/// The part of the menu for one service that has been set up.
struct Section {
    service: Service,
    /// `None` when the accounts cannot be read; the window says why.
    accounts: Option<Vec<Rider>>,
}

struct Rider {
    name: String,
    command: String,
    active: bool,
}

impl From<AccountSummary> for Rider {
    fn from(summary: AccountSummary) -> Self {
        Self {
            name: summary.account.name.to_string(),
            command: summary.account.command.to_string(),
            active: summary.active,
        }
    }
}

impl Section {
    /// Nothing for a service without accounts, whatever the reason.
    fn of(service: Service, engine: &Engine) -> Option<Self> {
        let summaries = engine
            .manager(service)
            .and_then(|manager| manager.summaries());
        let accounts = match summaries {
            Ok(summaries) => Some(summaries.into_iter().map(Rider::from).collect()),
            Err(_) if !engine.has_accounts(service) => return None,
            Err(error) => {
                eprintln!("Yee-haw: reading the {service} accounts failed: {error}");
                None
            }
        };
        Some(Self { service, accounts })
    }

    fn heading(&self) -> &'static str {
        match self.service {
            Service::Claude => "Claude",
            Service::ChatGpt => "ChatGPT · Codex",
        }
    }
}

/// Rebuilds the menu, with the accounts in use ticked, and the tooltip.
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let engine = app.state::<Engine>();
    let sections: Vec<Section> = Service::ALL
        .into_iter()
        .filter_map(|service| Section::of(service, &engine))
        .collect();
    let updated = build_menu(app, &sections).and_then(|menu| {
        tray.set_menu(Some(menu))?;
        tray.set_tooltip(Some(tooltip(&sections)))
    });
    if let Err(error) = updated {
        eprintln!("Yee-haw: updating the menu bar failed: {error}");
    }
}

/// Who is in use, for a glance without opening the menu.
fn tooltip(sections: &[Section]) -> String {
    if sections.is_empty() {
        return "Yee-haw: not set up yet".to_owned();
    }
    let in_use = sections.iter().map(|section| {
        let name = match &section.accounts {
            Some(accounts) => accounts
                .iter()
                .find(|account| account.active)
                .map_or("no account", |account| account.name.as_str()),
            None => "cannot be read",
        };
        format!("{}: {name}", section.service)
    });
    format!("Yee-haw\n{}", in_use.collect::<Vec<_>>().join("\n"))
}

fn build_menu(app: &AppHandle, sections: &[Section]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    let label = |text: &str| MenuItem::new(app, text, false, None::<&str>);
    let action = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    for section in sections {
        menu.append(&label(section.heading())?)?;
        match &section.accounts {
            Some(accounts) => {
                for account in accounts {
                    menu.append(&CheckMenuItem::with_id(
                        app,
                        account_item_id(section.service, &account.command),
                        &account.name,
                        true,
                        account.active,
                        None::<&str>,
                    )?)?;
                }
            }
            None => menu.append(&label("Accounts cannot be read")?)?,
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append(&action(MENU_OPEN, "Open Yee-haw")?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&action(MENU_QUIT, "Quit Yee-haw")?)?;
    Ok(menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(service: Service, names: &[&str]) -> Section {
        let rider = |(position, name): (usize, &&str)| Rider {
            name: (*name).to_owned(),
            command: name.to_lowercase(),
            active: position == 0,
        };
        Section {
            service,
            accounts: Some(names.iter().enumerate().map(rider).collect()),
        }
    }

    #[test]
    fn an_account_item_says_which_service_it_is_for() {
        for service in Service::ALL {
            let id = account_item_id(service, "side-project");
            assert_eq!(
                account_in(&id),
                Some(Ride {
                    service,
                    command: "side-project".to_owned()
                })
            );
        }
        for other in [MENU_OPEN, MENU_QUIT, "account:nobody:ata", "account:claude"] {
            assert_eq!(account_in(other), None, "{other}");
        }
    }

    #[test]
    fn the_tooltip_names_the_account_in_use_of_each_service() {
        let sections = [
            section(Service::Claude, &["Ata", "Ahmet"]),
            section(Service::ChatGpt, &["Work"]),
        ];
        assert_eq!(tooltip(&sections), "Yee-haw\nClaude: Ata\nChatGPT: Work");
        assert_eq!(tooltip(&sections[1..]), "Yee-haw\nChatGPT: Work");
        assert_eq!(tooltip(&[]), "Yee-haw: not set up yet");
    }

    #[test]
    fn the_tooltip_says_when_accounts_cannot_be_read() {
        let unreadable = Section {
            service: Service::Claude,
            accounts: None,
        };
        assert_eq!(tooltip(&[unreadable]), "Yee-haw\nClaude: cannot be read");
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

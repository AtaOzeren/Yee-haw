//! Follows the lists of accounts, so a switch made in the terminal shows up in the menu bar and the
//! open windows at once.
//! The operating system reports changes; nothing is polled.

use crate::{engine::Engine, events::ACCOUNTS_CHANGED, tray};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::{error::Error, fs::DirBuilder, path::Path, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager};
use yeehaw_core::Service;

/// Kept in the app state so watching lasts as long as the app.
struct AccountsWatcher {
    _watcher: Mutex<RecommendedWatcher>,
}

pub fn start(app: &AppHandle) -> Result<(), Box<dyn Error>> {
    let yeehaw_dir = app.state::<Engine>().yeehaw_dir();
    create_private_dir(&yeehaw_dir)?;
    let handle = app.clone();
    let mut watcher =
        notify::recommended_watcher(move |event: notify::Result<Event>| match event {
            Ok(event) if changes_accounts(&event) => {
                tray::refresh(&handle);
                if let Err(error) = handle.emit(ACCOUNTS_CHANGED, ()) {
                    eprintln!(
                        "Yee-haw: telling the windows about changed accounts failed: {error}"
                    );
                }
            }
            Ok(_) => {}
            Err(error) => eprintln!("Yee-haw: watching accounts failed: {error}"),
        })?;
    watcher.watch(&yeehaw_dir, RecursiveMode::NonRecursive)?;
    app.manage(AccountsWatcher {
        _watcher: Mutex::new(watcher),
    });
    Ok(())
}

/// Linux also reports files being read. The menu reads the accounts when they change, so taking a
/// read for a change would never end.
fn changes_accounts(event: &Event) -> bool {
    !event.kind.is_access() && event.paths.iter().any(|path| is_registry(path))
}

fn is_registry(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        Service::ALL
            .iter()
            .any(|service| name == service.registry_file())
    })
}

fn create_private_dir(path: &Path) -> std::io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::{
        EventKind,
        event::{AccessKind, AccessMode, ModifyKind, RenameMode},
    };

    #[test]
    fn reading_the_accounts_is_not_a_change() {
        let changes = |kind| {
            let event = Event::new(kind).add_path("/data/accounts.toml".into());
            changes_accounts(&event)
        };
        for kind in [
            AccessKind::Open(AccessMode::Any),
            AccessKind::Read,
            AccessKind::Close(AccessMode::Read),
        ] {
            assert!(!changes(EventKind::Access(kind)), "{kind:?}");
        }
        // How a saved list arrives: a finished file is renamed into place.
        assert!(changes(EventKind::Modify(ModifyKind::Name(RenameMode::To))));
        assert!(changes(EventKind::Any));
    }

    #[test]
    fn both_lists_of_accounts_are_followed() {
        for (name, followed) in [
            ("accounts.toml", true),
            ("chatgpt-accounts.toml", true),
            ("switch.lock", false),
            (".accounts.toml.yeehaw-1", false),
        ] {
            assert_eq!(is_registry(&Path::new("/data").join(name)), followed);
        }
    }
}

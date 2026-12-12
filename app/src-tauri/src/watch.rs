//! Follows `accounts.toml`, so a switch made in the terminal shows up in the menu bar and the
//! open windows at once.
//! The operating system reports changes; nothing is polled.

use crate::{engine::Engine, events::ACCOUNTS_CHANGED, tray};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::{error::Error, fs::DirBuilder, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager};

/// Kept in the app state so watching lasts as long as the app.
struct AccountsWatcher {
    _watcher: Mutex<RecommendedWatcher>,
}

pub fn start(app: &AppHandle) -> Result<(), Box<dyn Error>> {
    let locations = app.state::<Engine>().locations().clone();
    create_private_dir(&locations.yeehaw_dir)?;
    let registry_name = locations.registry_file().file_name().map(ToOwned::to_owned);
    let handle = app.clone();
    let mut watcher =
        notify::recommended_watcher(move |event: notify::Result<Event>| match event {
            Ok(event)
                if event
                    .paths
                    .iter()
                    .any(|path| path.file_name() == registry_name.as_deref()) =>
            {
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
    watcher.watch(&locations.yeehaw_dir, RecursiveMode::NonRecursive)?;
    app.manage(AccountsWatcher {
        _watcher: Mutex::new(watcher),
    });
    Ok(())
}

fn create_private_dir(path: &std::path::Path) -> std::io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

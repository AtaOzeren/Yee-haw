//! Follows `accounts.toml`, so a switch made in the terminal shows up in the menu bar and the
//! open windows at once.
//! The operating system reports changes; nothing is polled.

use crate::{engine::Engine, events::ACCOUNTS_CHANGED, tray};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::{error::Error, fs::DirBuilder, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager};
use yeehaw_core::REGISTRY_FILE;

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
            Ok(event)
                if event
                    .paths
                    .iter()
                    .any(|path| path.file_name().is_some_and(|name| name == REGISTRY_FILE)) =>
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
    watcher.watch(&yeehaw_dir, RecursiveMode::NonRecursive)?;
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

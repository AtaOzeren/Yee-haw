//! What Yee-haw needs from the operating system, behind small traits so the switching logic can
//! be tested without a real Keychain or a real desktop app.

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
compile_error!("Yee-haw runs on macOS, Windows and Linux");

// Where Claude Code keeps its login in a file; on macOS it is in the Keychain.
#[cfg(not(target_os = "macos"))]
mod file_login;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "macos/mod.rs"]
mod native;
#[cfg(windows)]
#[path = "windows/mod.rs"]
mod native;
// macOS has `ps`, whose answer needs no library.
#[cfg(not(target_os = "macos"))]
mod process_table;

pub use native::DesktopProgram;
pub(crate) use native::find_desktop;

use crate::{
    Error, Locations, Result,
    chats::{ChatId, Message},
};
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

/// A password item in the system's secret store: the Keychain on macOS, the Credential Manager on
/// Windows, the Secret Service (GNOME Keyring or KWallet) on Linux.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretItem {
    pub service: String,
    pub account: String,
}

pub trait SecretStore {
    fn read(&self, item: &SecretItem) -> Result<Option<String>>;
    fn write(&self, item: &SecretItem, value: &str) -> Result<()>;
    /// Deleting an item that does not exist is not an error.
    fn delete(&self, item: &SecretItem) -> Result<()>;
    /// Fails if the value is too large for the store, so that is known before anything changes.
    fn check_fits(&self, _item: &SecretItem, _value: &str) -> Result<()> {
        Ok(())
    }
}

pub trait DesktopApp {
    /// Asks the app to quit and returns once none of its processes are left.
    fn quit(&self) -> Result<()>;
    fn launch(&self) -> Result<()>;
    /// Whether [`DesktopApp::open_link`] works, so that is known before anything changes.
    fn can_open_links(&self) -> bool {
        false
    }
    /// Starts the app if needed and has it open one of its own links.
    fn open_link(&self, _link: &str) -> Result<()> {
        Err(Error::ChatLinksNotSupported)
    }
}

pub trait Processes {
    /// Sessions of the command line tool started outside the desktop app, such as `claude` or
    /// `codex` in a terminal.
    fn cli_sessions(&self) -> Result<Vec<u32>>;
    /// Whether this process descends from the desktop app, which ends it when it quits.
    fn started_by_desktop(&self) -> Result<bool>;
    /// Whether a copy of the desktop app is running that Yee-haw did not find installed. It uses
    /// the same data, and Yee-haw can neither quit nor restart it.
    fn is_unknown_copy_running(&self) -> Result<bool>;
}

/// Hands folders over to a system trash that is not a plain folder.
pub trait Recycler {
    /// On failure the folder is still where it was.
    fn recycle(&self, folder: &Path) -> Result<()>;
}

/// A Claude Code chat on its way to Codex.
#[derive(Debug, Clone, Copy)]
pub struct ChatToImport<'a> {
    pub transcript: &'a Path,
    /// The folder the chat works in.
    pub folder: &'a Path,
    pub title: &'a str,
}

/// A chat in Codex's own list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexThread {
    pub id: ChatId,
    pub title: String,
    pub folder: PathBuf,
    pub last_active: SystemTime,
}

/// The chats of Codex, as Codex itself reads and writes them.
pub trait CodexChats {
    /// Fails where there is no Codex that Yee-haw knows of.
    fn check_found(&self) -> Result<()>;
    /// The thread the chat is in Codex.
    fn import(&self, chat: &ChatToImport) -> Result<ChatId>;
    fn threads(&self) -> Result<Vec<CodexThread>>;
    fn messages(&self, thread: ChatId) -> Result<Vec<Message>>;
}

/// The operating system as one service's accounts need it.
pub struct System {
    pub secrets: Box<dyn SecretStore>,
    /// `None` where the desktop app is not installed.
    pub desktop: Option<Box<dyn DesktopApp>>,
    pub processes: Box<dyn Processes>,
    /// `None` on systems where it has not been tried.
    pub codex: Option<Box<dyn CodexChats>>,
    /// `None` where [`Locations::trash_dir`] is the system's trash itself, as on macOS.
    pub recycler: Option<Box<dyn Recycler>>,
}

impl System {
    pub fn native(locations: &Locations) -> Self {
        native::system(locations)
    }
}

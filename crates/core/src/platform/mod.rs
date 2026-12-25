//! What Yee-haw needs from the operating system, behind small traits so the switching logic can
//! be tested without a real Keychain or a real Claude.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use windows::Desktop;
#[cfg(windows)]
pub use windows::{DesktopProgram, Package};

use crate::{Locations, Result};
use std::path::Path;

/// A password item in the system's secret store: the Keychain on macOS, the Credential Manager on
/// Windows.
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
    /// Asks Claude Desktop to quit and returns once none of its processes are left.
    fn quit(&self) -> Result<()>;
    fn launch(&self) -> Result<()>;
}

pub trait Processes {
    /// Claude Code sessions started outside Claude Desktop, such as `claude` in a terminal.
    fn claude_code_sessions(&self) -> Result<Vec<u32>>;
    /// Whether this process descends from Claude Desktop, which ends it when Claude quits.
    fn started_by_desktop(&self) -> Result<bool>;
}

/// Hands folders over to a system trash that is not a plain folder.
pub trait Recycler {
    /// On failure the folder is still where it was.
    fn recycle(&self, folder: &Path) -> Result<()>;
}

pub struct System {
    pub secrets: Box<dyn SecretStore>,
    pub desktop: Box<dyn DesktopApp>,
    pub processes: Box<dyn Processes>,
    /// `None` where [`Locations::trash_dir`] is the system's trash itself, as on macOS.
    pub recycler: Option<Box<dyn Recycler>>,
}

impl System {
    #[cfg(target_os = "macos")]
    pub fn native(locations: &Locations) -> Result<Self> {
        Ok(macos::system(locations))
    }

    #[cfg(windows)]
    pub fn native(locations: &Locations) -> Result<Self> {
        Ok(windows::system(locations))
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    pub fn native(_locations: &Locations) -> Result<Self> {
        Err(crate::Error::UnsupportedPlatform)
    }
}

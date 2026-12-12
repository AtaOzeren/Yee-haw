use std::path::{Path, PathBuf};
use yeehaw_core::{AccountManager, Environment, Locations, Result, platform::System};

/// Where everything lives, worked out once at startup. Each request gets a fresh
/// `AccountManager`: building one is cheap, and sharing one across threads is not needed.
pub struct Engine {
    locations: Locations,
}

impl Engine {
    pub fn from_environment() -> Result<Self> {
        let environment = Environment::from_process()?;
        let executable = cli_executable(&environment.home);
        Ok(Self {
            locations: Locations::macos(&environment, executable),
        })
    }

    pub fn locations(&self) -> &Locations {
        &self.locations
    }

    pub fn manager(&self) -> Result<AccountManager> {
        let system = System::native(&self.locations)?;
        Ok(AccountManager::new(self.locations.clone(), system))
    }
}

/// `yeehaw-claude-<account>` commands link to the `yeehaw` CLI: the copy bundled next to this
/// app, or else the one installed with `make install`.
fn cli_executable(home: &Path) -> PathBuf {
    let bundled = std::env::current_exe()
        .and_then(|executable| executable.canonicalize())
        .ok()
        .and_then(|executable| Some(executable.parent()?.join("yeehaw")));
    match bundled {
        Some(path) if path.is_file() => path,
        _ => home.join(".local/bin/yeehaw"),
    }
}

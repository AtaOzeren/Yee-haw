use std::{
    env::consts::EXE_SUFFIX,
    path::{Path, PathBuf},
};
use yeehaw_core::{AccountManager, Environment, Locations, Result, platform::System};

/// The environment Yee-haw was started in. Each request gets a fresh `AccountManager` that looks
/// for Claude anew: that is cheap, and Claude may be installed or updated while Yee-haw runs.
pub struct Engine {
    environment: Environment,
    executable: PathBuf,
}

impl Engine {
    pub fn from_environment() -> Result<Self> {
        let environment = Environment::from_process()?;
        let executable = cli_executable(&environment.home);
        Ok(Self {
            environment,
            executable,
        })
    }

    pub fn yeehaw_dir(&self) -> PathBuf {
        self.environment.yeehaw_dir()
    }

    pub fn manager(&self) -> Result<AccountManager> {
        let locations = Locations::native(&self.environment, self.executable.clone())?;
        let system = System::native(&locations)?;
        Ok(AccountManager::new(locations, system))
    }
}

/// `yeehaw-claude-<account>` commands link to the `yeehaw` CLI: the copy bundled next to this
/// app, or else the one in the folder `make install` uses.
fn cli_executable(home: &Path) -> PathBuf {
    let name = format!("yeehaw{EXE_SUFFIX}");
    let bundled = std::env::current_exe()
        .and_then(|executable| executable.canonicalize())
        .ok()
        .and_then(|executable| Some(executable.parent()?.join(&name)));
    match bundled {
        Some(path) if path.is_file() => path,
        _ => home.join(".local/bin").join(name),
    }
}

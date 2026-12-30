use std::{
    env::consts::EXE_SUFFIX,
    path::{Path, PathBuf},
};
use yeehaw_core::{AccountManager, Environment, Locations, Result, Service, platform::System};

/// The environment Yee-haw was started in. Each request gets a fresh `AccountManager` that looks
/// for the desktop app anew: that is cheap, and the app may be installed or updated meanwhile.
pub struct Engine {
    environment: Environment,
    executable: PathBuf,
}

impl Engine {
    pub fn from_environment() -> Result<Self> {
        let environment = Environment::from_process()?;
        let executable = cli_executable(&environment);
        Ok(Self {
            environment,
            executable,
        })
    }

    pub fn yeehaw_dir(&self) -> PathBuf {
        self.environment.yeehaw_dir()
    }

    /// Whether accounts of a service were set up, also when they cannot be read.
    pub fn has_accounts(&self, service: Service) -> bool {
        self.environment.has_accounts(service)
    }

    pub fn manager(&self, service: Service) -> Result<AccountManager> {
        let locations = Locations::native(service, &self.environment, self.executable.clone())?;
        let system = System::native(&locations);
        Ok(AccountManager::new(locations, system))
    }
}

/// The account commands link to the `yeehaw` CLI: the copy bundled next to this app, or else the
/// one in the folder `make install` uses.
fn cli_executable(environment: &Environment) -> PathBuf {
    let name = format!("yeehaw{EXE_SUFFIX}");
    let bundled = std::env::current_exe()
        .and_then(|executable| executable.canonicalize())
        .ok()
        .and_then(|executable| Some(executable.parent()?.join(&name)))
        .filter(|path| path.is_file())
        .and_then(|path| lasting(&path, environment));
    bundled.unwrap_or_else(|| environment.home.join(".local/bin").join(name))
}

#[cfg(not(target_os = "linux"))]
#[allow(clippy::unnecessary_wraps)] // An AppImage can fail to give a lasting path.
fn lasting(bundled: &Path, _environment: &Environment) -> Option<PathBuf> {
    Some(bundled.to_owned())
}

/// An AppImage is a disk that is only there while the app runs, so the commands link to a copy.
#[cfg(target_os = "linux")]
fn lasting(bundled: &Path, environment: &Environment) -> Option<PathBuf> {
    if std::env::var_os("APPIMAGE").is_none() {
        return Some(bundled.to_owned());
    }
    match copy_of(bundled, &environment.yeehaw_dir().join("bin")) {
        Ok(copy) => Some(copy),
        Err(error) => {
            eprintln!("Yee-haw: the terminal commands could not be updated: {error}");
            None
        }
    }
}

/// Replaced in one step: a command that is running keeps the old file.
#[cfg(target_os = "linux")]
fn copy_of(program: &Path, folder: &Path) -> std::io::Result<PathBuf> {
    use std::fs;

    let copy = folder.join("yeehaw");
    let wanted = fs::read(program)?;
    if fs::read(&copy).is_ok_and(|existing| existing == wanted) {
        return Ok(copy);
    }
    fs::create_dir_all(folder)?;
    let unfinished = folder.join(format!(".yeehaw-{}", std::process::id()));
    fs::copy(program, &unfinished)?;
    fs::rename(&unfinished, &copy)?;
    Ok(copy)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn the_copy_follows_the_bundled_program() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("yeehaw");
        let bin = folder.path().join("data/bin");
        for version in ["one", "two", "two"] {
            fs::write(&program, version).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
            let copy = copy_of(&program, &bin).unwrap();
            assert_eq!(fs::read_to_string(&copy).unwrap(), version);
            assert_eq!(copy.metadata().unwrap().permissions().mode() & 0o777, 0o755);
            assert_eq!(fs::read_dir(&bin).unwrap().count(), 1);
        }
    }
}

//! Every place Yee-haw reads or writes: folders, files and Keychain items.

use crate::{Error, Result, accounts::AccountId, claude_code, platform::SecretItem};
use std::path::PathBuf;

#[cfg(not(windows))]
const DESKTOP_APP_BUNDLE: &str = "Claude.app";
#[cfg(not(windows))]
const DESKTOP_DATA_FOLDER: &str = "Claude";
#[cfg(not(windows))]
const YEEHAW_FOLDER: &str = "Yee-haw";
/// In the home folder, not in `AppData`: Windows quietly redirects what programs started from
/// Claude's own terminal write there, and they would see a list of accounts of their own.
#[cfg(windows)]
const YEEHAW_FOLDER: &str = ".yee-haw";

#[cfg(not(windows))]
const USER_VARIABLE: &str = "USER";
#[cfg(windows)]
const USER_VARIABLE: &str = "USERNAME";

/// The list of accounts, in [`Environment::yeehaw_dir`].
pub const REGISTRY_FILE: &str = "accounts.toml";

/// The parts of the process environment that decide where Claude keeps things.
#[derive(Debug, Clone)]
pub struct Environment {
    pub home: PathBuf,
    pub user: Option<String>,
    /// `CLAUDE_CONFIG_DIR`; an empty value counts as unset, as it does for Claude Code.
    pub claude_config_dir: Option<String>,
    /// `CLAUDE_SECURESTORAGE_CONFIG_DIR`; here an empty value is meaningful.
    pub secure_storage_config_dir: Option<String>,
}

impl Environment {
    pub fn from_process() -> Result<Self> {
        let home = std::env::home_dir().ok_or_else(|| {
            Error::Inconsistent("the home folder is unknown (HOME is not set)".to_owned())
        })?;
        Ok(Self {
            home,
            user: std::env::var(USER_VARIABLE).ok(),
            claude_config_dir: std::env::var("CLAUDE_CONFIG_DIR")
                .ok()
                .filter(|value| !value.is_empty()),
            secure_storage_config_dir: std::env::var("CLAUDE_SECURESTORAGE_CONFIG_DIR").ok(),
        })
    }

    /// Where Yee-haw keeps the accounts. Unlike the other locations, it does not depend on Claude
    /// being installed.
    pub fn yeehaw_dir(&self) -> PathBuf {
        #[cfg(windows)]
        return self.home.join(YEEHAW_FOLDER);
        #[cfg(not(windows))]
        support_dir(&self.home).join(YEEHAW_FOLDER)
    }

    /// Where the account commands are created.
    pub(crate) fn bin_dir(&self) -> PathBuf {
        self.home.join(".local").join("bin")
    }
}

#[derive(Debug, Clone)]
pub struct Locations {
    #[cfg(not(windows))]
    pub desktop_app_dir: PathBuf,
    #[cfg(windows)]
    pub desktop_program: crate::platform::DesktopProgram,
    /// Where Claude Desktop keeps the active account's data.
    pub desktop_data_dir: PathBuf,
    /// Holds Claude Desktop's data folder and the old claude-switch folders.
    pub support_dir: PathBuf,
    pub yeehaw_dir: PathBuf,
    pub claude_code_config_file: PathBuf,
    /// Claude Code's login. On Windows it is a file, and the item's service is its path.
    pub claude_code_credentials: SecretItem,
    /// Secret store account name used for Yee-haw's own items, the same one Claude Code uses.
    pub keychain_account: String,
    /// Where `yeehaw-claude-<account>` commands are created.
    pub bin_dir: PathBuf,
    /// Where the data of removed accounts goes: the Trash on macOS. On Windows a folder of
    /// Yee-haw's own, from which it moves on to the Recycle Bin.
    pub trash_dir: PathBuf,
    /// The `yeehaw` binary the account commands point to.
    pub executable: PathBuf,
}

impl Locations {
    /// Worked out anew for every operation: a Claude update can move Claude's data.
    pub fn native(environment: &Environment, executable: PathBuf) -> Result<Self> {
        #[cfg(windows)]
        return Self::windows(environment, executable);
        #[cfg(not(windows))]
        Ok(Self::macos(environment, executable))
    }

    #[cfg(windows)]
    fn windows(environment: &Environment, executable: PathBuf) -> Result<Self> {
        if environment
            .secure_storage_config_dir
            .as_ref()
            .is_some_and(|folder| !folder.is_empty())
        {
            return Err(Error::Inconsistent(
                "CLAUDE_SECURESTORAGE_CONFIG_DIR is set, and Yee-haw does not know where Claude \
                 Code keeps its login then"
                    .to_owned(),
            ));
        }
        let desktop = crate::platform::Desktop::find()?;
        let yeehaw_dir = environment.yeehaw_dir();
        let keychain_account = claude_code::keychain_account(environment);
        Ok(Self {
            desktop_program: desktop.program,
            support_dir: desktop
                .data_dir
                .parent()
                .map_or_else(|| desktop.data_dir.clone(), ToOwned::to_owned),
            desktop_data_dir: desktop.data_dir,
            trash_dir: yeehaw_dir.join("removed"),
            yeehaw_dir,
            claude_code_config_file: claude_code::config_file_path(environment),
            claude_code_credentials: SecretItem {
                service: claude_code::credentials_file(environment)
                    .display()
                    .to_string(),
                account: keychain_account.clone(),
            },
            keychain_account,
            bin_dir: environment.bin_dir(),
            executable: crate::fs_util::without_verbatim_prefix(executable),
        })
    }

    #[cfg(not(windows))]
    fn macos(environment: &Environment, executable: PathBuf) -> Self {
        let home = &environment.home;
        let support_dir = support_dir(home);
        Self {
            desktop_app_dir: locate_desktop_app(home),
            desktop_data_dir: support_dir.join(DESKTOP_DATA_FOLDER),
            yeehaw_dir: environment.yeehaw_dir(),
            support_dir,
            claude_code_config_file: claude_code::config_file_path(environment),
            claude_code_credentials: claude_code::credentials_item(environment),
            keychain_account: claude_code::keychain_account(environment),
            bin_dir: environment.bin_dir(),
            trash_dir: home.join(".Trash"),
            executable,
        }
    }

    pub fn registry_file(&self) -> PathBuf {
        self.yeehaw_dir.join(REGISTRY_FILE)
    }

    pub fn lock_file(&self) -> PathBuf {
        self.yeehaw_dir.join("switch.lock")
    }

    pub fn switch_log(&self) -> PathBuf {
        self.yeehaw_dir.join("last-switch.log")
    }

    /// Which Claude Code storage the accounts were set up with.
    pub fn storage_binding_file(&self) -> PathBuf {
        self.yeehaw_dir.join("claude-code.toml")
    }

    pub fn account_dir(&self, id: AccountId) -> PathBuf {
        self.yeehaw_dir.join("accounts").join(id.to_string())
    }

    /// Claude Desktop data of an account that is not in use.
    pub fn desktop_stash(&self, id: AccountId) -> PathBuf {
        self.account_dir(id).join("desktop")
    }

    /// Claude Code's `oauthAccount` profile of an account that is not in use.
    pub fn claude_code_profile_file(&self, id: AccountId) -> PathBuf {
        self.account_dir(id).join("claude-code-account.json")
    }

    /// Claude Code login of an account that is not in use.
    pub fn claude_code_login_item(&self, id: AccountId) -> SecretItem {
        SecretItem {
            service: format!("Yee-haw login: {id}"),
            account: self.keychain_account.clone(),
        }
    }
}

#[cfg(not(windows))]
fn support_dir(home: &std::path::Path) -> PathBuf {
    home.join("Library/Application Support")
}

#[cfg(not(windows))]
fn locate_desktop_app(home: &std::path::Path) -> PathBuf {
    let candidates = [
        std::path::Path::new("/Applications").join(DESKTOP_APP_BUNDLE),
        home.join("Applications").join(DESKTOP_APP_BUNDLE),
    ];
    candidates
        .iter()
        .find(|candidate| candidate.exists())
        .unwrap_or(&candidates[0])
        .clone()
}

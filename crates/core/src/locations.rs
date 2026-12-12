//! Every place Yee-haw reads or writes: folders, files and Keychain items.

use crate::{Error, Result, accounts::AccountId, claude_code, platform::SecretItem};
use std::path::{Path, PathBuf};

const DESKTOP_APP_BUNDLE: &str = "Claude.app";
const DESKTOP_DATA_FOLDER: &str = "Claude";
const YEEHAW_FOLDER: &str = "Yee-haw";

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
            user: std::env::var("USER").ok(),
            claude_config_dir: std::env::var("CLAUDE_CONFIG_DIR")
                .ok()
                .filter(|value| !value.is_empty()),
            secure_storage_config_dir: std::env::var("CLAUDE_SECURESTORAGE_CONFIG_DIR").ok(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Locations {
    pub desktop_app_dir: PathBuf,
    /// Where Claude Desktop keeps the active account's data.
    pub desktop_data_dir: PathBuf,
    /// Holds Claude Desktop's data folder and the old claude-switch folders.
    pub support_dir: PathBuf,
    pub yeehaw_dir: PathBuf,
    pub claude_code_config_file: PathBuf,
    pub claude_code_credentials: SecretItem,
    /// Keychain account name used for Yee-haw's own items, the same one Claude Code uses.
    pub keychain_account: String,
    /// Where `yeehaw-claude-<account>` commands are created.
    pub bin_dir: PathBuf,
    pub trash_dir: PathBuf,
    /// The `yeehaw` binary the account commands point to.
    pub executable: PathBuf,
}

impl Locations {
    pub fn macos(environment: &Environment, executable: PathBuf) -> Self {
        let home = &environment.home;
        let support_dir = home.join("Library/Application Support");
        Self {
            desktop_app_dir: locate_desktop_app(home),
            desktop_data_dir: support_dir.join(DESKTOP_DATA_FOLDER),
            yeehaw_dir: support_dir.join(YEEHAW_FOLDER),
            support_dir,
            claude_code_config_file: claude_code::config_file_path(environment),
            claude_code_credentials: claude_code::credentials_item(environment),
            keychain_account: claude_code::keychain_account(environment),
            bin_dir: home.join(".local/bin"),
            trash_dir: home.join(".Trash"),
            executable,
        }
    }

    pub fn registry_file(&self) -> PathBuf {
        self.yeehaw_dir.join("accounts.toml")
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

fn locate_desktop_app(home: &Path) -> PathBuf {
    let candidates = [
        Path::new("/Applications").join(DESKTOP_APP_BUNDLE),
        home.join("Applications").join(DESKTOP_APP_BUNDLE),
    ];
    candidates
        .iter()
        .find(|candidate| candidate.exists())
        .unwrap_or(&candidates[0])
        .clone()
}

//! Every place Yee-haw reads or writes for one service: folders, files and Keychain items.

use crate::{
    Error, Result, Service,
    accounts::AccountId,
    claude_code, codex,
    platform::{self, DesktopProgram, SecretItem},
};
use std::path::PathBuf;

#[cfg(target_os = "macos")]
const YEEHAW_FOLDER: &str = "Library/Application Support/Yee-haw";
/// In the home folder, not in `AppData`: Windows quietly redirects what programs started from
/// Claude's own terminal write there, and they would see a list of accounts of their own.
#[cfg(windows)]
const YEEHAW_FOLDER: &str = ".yee-haw";
/// Not where `XDG_DATA_HOME` points: it can differ between a terminal and the app, and each would
/// see a list of accounts of its own.
#[cfg(target_os = "linux")]
const YEEHAW_FOLDER: &str = ".local/share/yee-haw";

#[cfg(not(windows))]
const USER_VARIABLE: &str = "USER";
#[cfg(windows)]
const USER_VARIABLE: &str = "USERNAME";

/// The parts of the process environment that decide where the services keep things.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    pub home: PathBuf,
    pub user: Option<String>,
    /// `CLAUDE_CONFIG_DIR`; an empty value counts as unset, as it does for Claude Code.
    pub claude_config_dir: Option<String>,
    /// `CLAUDE_SECURESTORAGE_CONFIG_DIR`; here an empty value is meaningful.
    pub secure_storage_config_dir: Option<String>,
    /// `CODEX_HOME`; an empty value counts as unset, as it does for Codex.
    pub codex_home: Option<PathBuf>,
    /// `XDG_CONFIG_HOME`, where the desktop apps keep their data on Linux; only a full path counts.
    #[cfg(target_os = "linux")]
    pub xdg_config_home: Option<PathBuf>,
}

impl Environment {
    pub fn from_process() -> Result<Self> {
        let home = std::env::home_dir().ok_or_else(|| {
            Error::Inconsistent("the home folder is unknown (HOME is not set)".to_owned())
        })?;
        let folder = |variable: &str| {
            std::env::var_os(variable)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Ok(Self {
            home,
            user: std::env::var(USER_VARIABLE).ok(),
            claude_config_dir: std::env::var("CLAUDE_CONFIG_DIR")
                .ok()
                .filter(|value| !value.is_empty()),
            secure_storage_config_dir: std::env::var("CLAUDE_SECURESTORAGE_CONFIG_DIR").ok(),
            codex_home: folder("CODEX_HOME"),
            #[cfg(target_os = "linux")]
            xdg_config_home: folder("XDG_CONFIG_HOME").filter(|path| path.is_absolute()),
        })
    }

    /// Where Yee-haw keeps the accounts. Unlike the other locations, it does not depend on a
    /// service being installed.
    pub fn yeehaw_dir(&self) -> PathBuf {
        self.home.join(YEEHAW_FOLDER)
    }

    /// Whether accounts of a service were set up, also when its desktop app is gone.
    pub fn has_accounts(&self, service: Service) -> bool {
        self.yeehaw_dir().join(service.registry_file()).exists()
    }

    /// Where the account commands are created.
    pub(crate) fn bin_dir(&self) -> PathBuf {
        self.home.join(".local").join("bin")
    }
}

#[derive(Debug, Clone)]
pub struct Locations {
    pub service: Service,
    /// The installed desktop app; `None` for someone who only uses the command line tool.
    pub desktop_program: Option<DesktopProgram>,
    /// Where the desktop app keeps the active account's data.
    pub desktop_data_dir: PathBuf,
    /// Holds the desktop app's data folder and the old claude-switch folders.
    pub support_dir: PathBuf,
    pub yeehaw_dir: PathBuf,
    pub claude_code_config_file: PathBuf,
    /// Claude Code's login. Where it is a file, as on Windows and Linux, the item's service is
    /// its path.
    pub claude_code_credentials: SecretItem,
    /// The transcripts of Claude Code's chats, whatever account they were written with.
    pub claude_code_projects_dir: PathBuf,
    /// Codex's folder, with its login, settings and threads.
    pub codex_home: PathBuf,
    /// Secret store account name used for Yee-haw's own items, the same one Claude Code uses.
    pub keychain_account: String,
    /// Where the `yeehaw-<service>-<account>` commands are created.
    pub bin_dir: PathBuf,
    /// Where the data of removed accounts goes: the Trash on macOS. Elsewhere a folder of
    /// Yee-haw's own, from which it moves on to the system's trash.
    pub trash_dir: PathBuf,
    /// The `yeehaw` binary the account commands point to.
    pub executable: PathBuf,
}

/// The desktop app of a service, as found on this computer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Desktop {
    pub program: Option<DesktopProgram>,
    pub data_dir: PathBuf,
}

impl Locations {
    /// Worked out anew for every operation: an update of the desktop app can move its data.
    pub fn native(
        service: Service,
        environment: &Environment,
        executable: PathBuf,
    ) -> Result<Self> {
        #[cfg(not(target_os = "macos"))]
        if service == Service::Claude {
            claude_code::check_environment(environment)?;
        }
        let desktop = platform::find_desktop(service, environment)?;
        let yeehaw_dir = environment.yeehaw_dir();
        Ok(Self {
            service,
            support_dir: desktop
                .data_dir
                .parent()
                .map_or_else(|| desktop.data_dir.clone(), ToOwned::to_owned),
            desktop_program: desktop.program,
            desktop_data_dir: desktop.data_dir,
            claude_code_config_file: claude_code::config_file_path(environment),
            claude_code_credentials: claude_code::credentials_item(environment),
            claude_code_projects_dir: claude_code::projects_dir(environment),
            codex_home: codex::home(environment),
            keychain_account: claude_code::keychain_account(environment),
            bin_dir: environment.bin_dir(),
            #[cfg(target_os = "macos")]
            trash_dir: environment.home.join(".Trash"),
            #[cfg(not(target_os = "macos"))]
            trash_dir: yeehaw_dir.join("removed"),
            yeehaw_dir,
            #[cfg(windows)]
            executable: crate::fs_util::without_verbatim_prefix(executable),
            #[cfg(not(windows))]
            executable,
        })
    }

    pub fn registry_file(&self) -> PathBuf {
        self.yeehaw_dir.join(self.service.registry_file())
    }

    pub fn lock_file(&self) -> PathBuf {
        self.yeehaw_dir.join("switch.lock")
    }

    pub fn switch_log(&self) -> PathBuf {
        self.yeehaw_dir.join("last-switch.log")
    }

    /// Which login storage the accounts were set up with.
    pub fn storage_binding_file(&self) -> PathBuf {
        self.yeehaw_dir.join(match self.service {
            Service::Claude => "claude-code.toml",
            Service::ChatGpt => "codex.toml",
        })
    }

    /// Named after the account's id, which no two accounts share, whatever their service.
    pub fn account_dir(&self, id: AccountId) -> PathBuf {
        self.yeehaw_dir.join("accounts").join(id.to_string())
    }

    /// Desktop app data of an account that is not in use.
    pub fn desktop_stash(&self, id: AccountId) -> PathBuf {
        self.account_dir(id).join("desktop")
    }

    /// Claude Code's `oauthAccount` profile of an account that is not in use.
    pub fn claude_code_profile_file(&self, id: AccountId) -> PathBuf {
        self.account_dir(id).join("claude-code-account.json")
    }

    /// Who an account that is not in use is signed in to Codex as.
    pub fn codex_profile_file(&self, id: AccountId) -> PathBuf {
        self.account_dir(id).join("codex-account.json")
    }

    /// Login of an account that is not in use.
    pub fn stored_login_item(&self, id: AccountId) -> SecretItem {
        SecretItem {
            service: match self.service {
                Service::Claude => format!("Yee-haw login: {id}"),
                Service::ChatGpt => format!("Yee-haw ChatGPT login: {id}"),
            },
            account: self.keychain_account.clone(),
        }
    }
}

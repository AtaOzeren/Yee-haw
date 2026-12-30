//! The command line tools pick where they save their login and settings from environment
//! variables, which can differ between shells and the menu bar app. Switching a different login
//! than the one the accounts were set up with would file logins under the wrong accounts, so
//! Yee-haw remembers the storage it was set up with and refuses to work with another.

use crate::{Error, Locations, Result, Service, fs_util};
use serde::{Deserialize, Serialize};
use std::{fmt, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StorageBinding {
    #[serde(flatten)]
    login: LoginStorage,
    /// Recorded on Linux, where `XDG_CONFIG_HOME` moves the desktop app's data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    desktop_data_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum LoginStorage {
    ClaudeCode {
        credentials_service: String,
        credentials_account: String,
        config_file: PathBuf,
    },
    Codex {
        codex_home: PathBuf,
        /// The stored logins are filed under this name.
        stored_logins_account: String,
    },
}

impl StorageBinding {
    fn of(locations: &Locations) -> Self {
        Self {
            login: match locations.service {
                Service::Claude => LoginStorage::ClaudeCode {
                    credentials_service: locations.claude_code_credentials.service.clone(),
                    credentials_account: locations.claude_code_credentials.account.clone(),
                    config_file: locations.claude_code_config_file.clone(),
                },
                Service::ChatGpt => LoginStorage::Codex {
                    codex_home: locations.codex_home.clone(),
                    stored_logins_account: locations.keychain_account.clone(),
                },
            },
            desktop_data_dir: cfg!(target_os = "linux").then(|| locations.desktop_data_dir.clone()),
        }
    }

    /// The Codex folder may have been moved since and a link left in its place.
    fn resolved(mut self) -> Self {
        if let LoginStorage::Codex { codex_home, .. } = &mut self.login {
            *codex_home = fs_util::resolved(codex_home);
        }
        self
    }

    pub fn record(locations: &Locations) -> Result<()> {
        let path = locations.storage_binding_file();
        let text = toml::to_string(&Self::of(locations))
            .map_err(|error| Error::format(path.display().to_string(), &error))?;
        fs_util::create_private_dir(&locations.yeehaw_dir)?;
        fs_util::write_atomically(&path, text.as_bytes())
    }

    /// Records the current storage if nothing was recorded yet.
    pub fn verify(locations: &Locations) -> Result<()> {
        let path = locations.storage_binding_file();
        let Some(text) = fs_util::read_optional(&path)? else {
            return Self::record(locations);
        };
        let recorded: Self = toml::from_str(&text)
            .map_err(|error| Error::format(path.display().to_string(), &error))?;
        let recorded = recorded.resolved();
        let current = Self::of(locations);
        if recorded == current {
            return Ok(());
        }
        let cli = locations.service.cli();
        let variable = match locations.service {
            Service::Claude => "CLAUDE_CONFIG_DIR",
            Service::ChatGpt => "USER and CODEX_HOME",
        };
        let variables = if cfg!(target_os = "linux") {
            format!("XDG_CONFIG_HOME, {variable}")
        } else {
            variable.to_owned()
        };
        Err(Error::Inconsistent(format!(
            "Yee-haw was set up with {cli}'s {recorded}, but this environment points at {current}; \
             run Yee-haw with the same {variables} as when it was set up"
        )))
    }
}

impl fmt::Display for StorageBinding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.login {
            LoginStorage::ClaudeCode {
                credentials_service,
                config_file,
                ..
            } => write!(
                formatter,
                "login '{credentials_service}' and settings file {}",
                config_file.display()
            ),
            LoginStorage::Codex {
                codex_home,
                stored_logins_account,
            } => write!(
                formatter,
                "folder {} and logins stored for '{stored_logins_account}'",
                codex_home.display()
            ),
        }?;
        match &self.desktop_data_dir {
            Some(folder) => write!(formatter, " and the app's data in {}", folder.display()),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestLocations;

    #[test]
    fn first_verification_records_the_storage() {
        for service in Service::ALL {
            let test = TestLocations::of(service);
            StorageBinding::verify(&test.locations).unwrap();
            assert!(test.locations.storage_binding_file().exists());
            StorageBinding::verify(&test.locations).unwrap();
        }
    }

    #[test]
    fn different_storage_is_refused() {
        let test = TestLocations::new();
        StorageBinding::record(&test.locations).unwrap();
        let mut elsewhere = test.locations.clone();
        elsewhere.claude_code_credentials.service = "Claude Code-credentials-03abf0ee".to_owned();

        let outcome = StorageBinding::verify(&elsewhere);

        assert!(
            matches!(&outcome, Err(Error::Inconsistent(message)) if message.contains("03abf0ee")),
            "{outcome:?}"
        );
    }

    #[test]
    fn a_different_codex_folder_is_refused() {
        let test = TestLocations::of(Service::ChatGpt);
        StorageBinding::record(&test.locations).unwrap();
        let mut elsewhere = test.locations.clone();
        elsewhere.codex_home = PathBuf::from("/somewhere/else");

        let outcome = StorageBinding::verify(&elsewhere);

        assert!(
            matches!(&outcome, Err(Error::Inconsistent(message)) if message.contains("CODEX_HOME")),
            "{outcome:?}"
        );
    }

    /// Without `USER`, as in a container or a service, the stored logins would not be found.
    #[test]
    fn a_different_user_name_is_refused_for_codex() {
        let test = TestLocations::of(Service::ChatGpt);
        StorageBinding::record(&test.locations).unwrap();
        let mut elsewhere = test.locations.clone();
        elsewhere.keychain_account = "claude-code-user".to_owned();
        assert!(matches!(
            StorageBinding::verify(&elsewhere),
            Err(Error::Inconsistent(message)) if message.contains("USER")
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_codex_folder_that_moved_behind_a_link_is_the_same() {
        let mut test = TestLocations::of(Service::ChatGpt);
        let old = fs_util::resolved(&test.locations.codex_home);
        std::fs::create_dir_all(&old).unwrap();
        test.locations.codex_home.clone_from(&old);
        StorageBinding::record(&test.locations).unwrap();

        let new = old.with_file_name("moved-codex");
        std::fs::rename(&old, &new).unwrap();
        std::os::unix::fs::symlink(&new, &old).unwrap();
        test.locations.codex_home = fs_util::resolved(&old);

        assert_eq!(test.locations.codex_home, new);
        StorageBinding::verify(&test.locations).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_different_data_folder_of_the_app_is_refused() {
        let test = TestLocations::new();
        StorageBinding::record(&test.locations).unwrap();
        let mut elsewhere = test.locations.clone();
        elsewhere.desktop_data_dir = PathBuf::from("/somewhere/else");
        assert!(StorageBinding::verify(&elsewhere).is_err());
    }

    /// Written by Yee-haw 0.2, which knew only Claude.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn a_binding_of_an_older_yeehaw_still_counts() {
        let test = TestLocations::new();
        let locations = &test.locations;
        fs_util::create_private_dir(&locations.yeehaw_dir).unwrap();
        let quoted_path = toml::Value::try_from(&locations.claude_code_config_file).unwrap();
        let older_file = format!(
            "credentials_service = \"Claude Code-credentials\"\n\
             credentials_account = \"tester\"\n\
             config_file = {quoted_path}\n"
        );
        std::fs::write(locations.storage_binding_file(), &older_file).unwrap();

        StorageBinding::verify(locations).unwrap();
        StorageBinding::record(locations).unwrap();

        let rewritten = std::fs::read_to_string(locations.storage_binding_file()).unwrap();
        assert_eq!(
            rewritten.parse::<toml::Table>().unwrap(),
            older_file.parse::<toml::Table>().unwrap()
        );
    }
}

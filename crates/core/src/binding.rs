//! Claude Code picks its Keychain item and settings file from environment variables, which can
//! differ between shells and the menu bar app. Switching a different item than the one the
//! accounts were set up with would file logins under the wrong accounts, so Yee-haw remembers
//! the storage it was set up with and refuses to work with another.

use crate::{Error, Locations, Result, fs_util};
use serde::{Deserialize, Serialize};
use std::{fmt, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StorageBinding {
    credentials_service: String,
    credentials_account: String,
    config_file: PathBuf,
}

impl StorageBinding {
    fn of(locations: &Locations) -> Self {
        Self {
            credentials_service: locations.claude_code_credentials.service.clone(),
            credentials_account: locations.claude_code_credentials.account.clone(),
            config_file: locations.claude_code_config_file.clone(),
        }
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
        let current = Self::of(locations);
        if recorded == current {
            Ok(())
        } else {
            Err(Error::Inconsistent(format!(
                "Yee-haw was set up with Claude Code's {recorded}, but this environment points at {current}; \
                 run Yee-haw with the same CLAUDE_CONFIG_DIR as when it was set up"
            )))
        }
    }
}

impl fmt::Display for StorageBinding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Keychain item '{}' and settings file {}",
            self.credentials_service,
            self.config_file.display()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestLocations;

    #[test]
    fn first_verification_records_the_storage() {
        let test = TestLocations::new();
        StorageBinding::verify(&test.locations).unwrap();
        assert!(test.locations.storage_binding_file().exists());
        StorageBinding::verify(&test.locations).unwrap();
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
}

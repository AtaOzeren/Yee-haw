//! The folder layout of the `claude-switch` script that Yee-haw replaces. Names are read from
//! the folders; none are assumed.

use crate::{Error, Locations, Result, Service, fs_util};
use std::{fs, path::PathBuf};

const STORED_FOLDER_PREFIX: &str = "Claude.account-";
const ACTIVE_MARKER: &str = ".claude-switch-account";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyAccount {
    pub name: String,
    pub folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacySetup {
    /// Name of the account in use, from claude-switch's marker file.
    pub active: Option<String>,
    /// Accounts not in use, each in a `Claude.account-<name>` folder.
    pub stored: Vec<LegacyAccount>,
}

impl LegacySetup {
    /// The script only knew Claude, so other services never have such a setup.
    pub fn detect(locations: &Locations) -> Result<Option<Self>> {
        if locations.service != Service::Claude {
            return Ok(None);
        }
        let active = fs_util::read_optional(&locations.desktop_data_dir.join(ACTIVE_MARKER))?
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        let stored = stored_accounts(locations)?;
        if active.is_none() && stored.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self { active, stored }))
    }

    pub fn stored_names(&self) -> Vec<String> {
        self.stored
            .iter()
            .map(|account| account.name.clone())
            .collect()
    }
}

fn stored_accounts(locations: &Locations) -> Result<Vec<LegacyAccount>> {
    let folder = &locations.support_dir;
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(Error::io_at("reading folder", folder)(error)),
    };
    let mut accounts = Vec::new();
    for entry in entries {
        let entry = entry.map_err(Error::io_at("reading folder", folder))?;
        let file_name = entry.file_name();
        let Some(name) = file_name
            .to_str()
            .and_then(|file_name| file_name.strip_prefix(STORED_FOLDER_PREFIX))
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        if entry.path().is_dir() {
            accounts.push(LegacyAccount {
                name: name.to_owned(),
                folder: entry.path(),
            });
        }
    }
    accounts.sort_by(|first, second| first.name.cmp(&second.name));
    Ok(accounts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestLocations;

    #[test]
    fn nothing_found_on_a_clean_machine() {
        let test = TestLocations::new();
        assert!(LegacySetup::detect(&test.locations).unwrap().is_none());
    }

    #[test]
    fn reads_active_name_and_stored_accounts_of_any_name() {
        let test = TestLocations::new();
        let locations = &test.locations;
        fs::create_dir_all(&locations.desktop_data_dir).unwrap();
        fs::write(locations.desktop_data_dir.join(ACTIVE_MARKER), "a\n").unwrap();
        for name in ["b", "Side Project"] {
            fs::create_dir(locations.support_dir.join(format!("Claude.account-{name}"))).unwrap();
        }
        fs::write(locations.support_dir.join("Claude.account-file"), "").unwrap();

        let setup = LegacySetup::detect(locations).unwrap().unwrap();

        assert_eq!(setup.active.as_deref(), Some("a"));
        assert_eq!(setup.stored_names(), ["Side Project", "b"]);
    }

    #[test]
    fn stored_folders_without_marker_leave_active_unknown() {
        let test = TestLocations::new();
        fs::create_dir(test.locations.support_dir.join("Claude.account-ahmet")).unwrap();
        let setup = LegacySetup::detect(&test.locations).unwrap().unwrap();
        assert!(setup.active.is_none());
    }
}

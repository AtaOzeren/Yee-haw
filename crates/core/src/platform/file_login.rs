//! Claude Code keeps its login in a file on Windows and Linux. Logins of accounts that are not in
//! use go to the system's secret store, so Yee-haw never writes those to disk as plain text.

use super::{SecretItem, SecretStore};
use crate::{Locations, Result, fs_util};
use std::path::PathBuf;

/// A secret store in which one item, Claude Code's own login, is really a file.
pub(super) struct WithFileLogin<S> {
    login: SecretItem,
    store: S,
}

impl<S> WithFileLogin<S> {
    pub fn new(store: S, locations: &Locations) -> Self {
        Self {
            login: locations.claude_code_credentials.clone(),
            store,
        }
    }

    /// Claude Code's own login is named after the file it is in.
    fn file_of(&self, item: &SecretItem) -> Option<PathBuf> {
        (*item == self.login).then(|| PathBuf::from(&item.service))
    }
}

impl<S: SecretStore> SecretStore for WithFileLogin<S> {
    fn read(&self, item: &SecretItem) -> Result<Option<String>> {
        match self.file_of(item) {
            Some(file) => fs_util::read_optional(&file),
            None => self.store.read(item),
        }
    }

    fn write(&self, item: &SecretItem, value: &str) -> Result<()> {
        let Some(file) = self.file_of(item) else {
            return self.store.write(item, value);
        };
        if let Some(folder) = file.parent() {
            fs_util::create_private_dir(folder)?;
        }
        fs_util::write_atomically(&fs_util::follow_link(&file)?, value.as_bytes())
    }

    fn delete(&self, item: &SecretItem) -> Result<()> {
        match self.file_of(item) {
            Some(file) => fs_util::remove_file_if_present(&file),
            None => self.store.delete(item),
        }
    }

    fn check_fits(&self, item: &SecretItem, value: &str) -> Result<()> {
        match self.file_of(item) {
            Some(_) => Ok(()),
            None => self.store.check_fits(item, value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{FakeSecrets, TestLocations};
    use std::fs;

    fn locations_with_login_file() -> (TestLocations, PathBuf) {
        let mut test = TestLocations::new();
        let file = test
            .locations
            .claude_code_config_file
            .with_file_name("claude")
            .join(".credentials.json");
        test.locations.claude_code_credentials.service = file.display().to_string();
        (test, file)
    }

    #[test]
    fn claude_codes_own_login_is_its_file_whatever_its_size() {
        let (test, file) = locations_with_login_file();
        let store = FakeSecrets::default();
        store.limit_size(10);
        let secrets = WithFileLogin::new(store.clone(), &test.locations);
        let item = test.locations.claude_code_credentials.clone();
        assert_eq!(secrets.read(&item).unwrap(), None);

        let login = "x".repeat(5000);
        secrets.check_fits(&item, &login).unwrap();
        secrets.write(&item, &login).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), login);
        assert_eq!(secrets.read(&item).unwrap(), Some(login));
        assert_eq!(store.values(), Vec::<String>::new());

        secrets.delete(&item).unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn every_other_item_goes_to_the_store() {
        let (test, file) = locations_with_login_file();
        let store = FakeSecrets::default();
        store.limit_size(10);
        let secrets = WithFileLogin::new(store.clone(), &test.locations);
        let item = SecretItem {
            service: "Yee-haw login: 1".to_owned(),
            account: "tester".to_owned(),
        };

        secrets.write(&item, "{}").unwrap();

        assert_eq!(store.get(&item).as_deref(), Some("{}"));
        assert_eq!(secrets.read(&item).unwrap().as_deref(), Some("{}"));
        assert!(secrets.check_fits(&item, "more than fits").is_err());
        assert!(!file.exists());
        secrets.delete(&item).unwrap();
        assert_eq!(store.get(&item), None);
    }
}

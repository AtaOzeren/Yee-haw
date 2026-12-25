//! Claude Code keeps its login in a file on Windows. Logins of accounts that are not in use go
//! to the Windows Credential Manager, so Yee-haw never writes them to disk as plain text.

use crate::{
    Error, Locations, Result, fs_util,
    platform::{SecretItem, SecretStore},
};
use keyring_core::{Entry, api::CredentialStoreApi};
use std::{collections::HashMap, path::PathBuf};
use windows_native_keyring_store::Store;

/// The Credential Manager takes at most this many bytes per item.
const MAX_SECRET_BYTES: usize = 2560;
/// Kept on this computer: never copied to others the user signs in to.
const PERSISTENCE: &str = "Local";

pub(super) struct WindowsSecrets {
    claude_code_login: SecretItem,
}

impl WindowsSecrets {
    pub fn new(locations: &Locations) -> Self {
        Self {
            claude_code_login: locations.claude_code_credentials.clone(),
        }
    }

    /// Claude Code's own login is named after the file it is in.
    fn file_of(&self, item: &SecretItem) -> Option<PathBuf> {
        (*item == self.claude_code_login).then(|| PathBuf::from(&item.service))
    }
}

impl SecretStore for WindowsSecrets {
    fn read(&self, item: &SecretItem) -> Result<Option<String>> {
        if let Some(file) = self.file_of(item) {
            return fs_util::read_optional(&file);
        }
        match entry(item)?.get_secret() {
            Ok(secret) => String::from_utf8(secret).map(Some).map_err(|_| {
                Error::format(
                    format!("the saved item '{}'", item.service),
                    &"its value is not valid UTF-8",
                )
            }),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(error) => Err(failure(&error)),
        }
    }

    fn write(&self, item: &SecretItem, value: &str) -> Result<()> {
        if let Some(file) = self.file_of(item) {
            if let Some(folder) = file.parent() {
                fs_util::create_private_dir(folder)?;
            }
            return fs_util::write_atomically(&fs_util::follow_link(&file)?, value.as_bytes());
        }
        self.check_fits(item, value)?;
        entry(item)?
            .set_secret(value.as_bytes())
            .map_err(|error| failure(&error))
    }

    fn delete(&self, item: &SecretItem) -> Result<()> {
        if let Some(file) = self.file_of(item) {
            return fs_util::remove_file_if_present(&file);
        }
        match entry(item)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(error) => Err(failure(&error)),
        }
    }

    fn check_fits(&self, item: &SecretItem, value: &str) -> Result<()> {
        if self.file_of(item).is_some() || value.len() <= MAX_SECRET_BYTES {
            return Ok(());
        }
        Err(Error::Inconsistent(format!(
            "the Claude Code login is {} bytes long, and the Windows Credential Manager takes at \
             most {MAX_SECRET_BYTES}",
            value.len()
        )))
    }
}

fn entry(item: &SecretItem) -> Result<Entry> {
    let options = HashMap::from([
        ("target", item.service.as_str()),
        ("persistence", PERSISTENCE),
    ]);
    Store::new()
        .and_then(|store| store.build(&item.service, &item.account, Some(&options)))
        .map_err(|error| failure(&error))
}

/// None of these errors carries a secret: only passwords are decoded, and Yee-haw stores bytes.
fn failure(error: &keyring_core::Error) -> Error {
    Error::Tool {
        tool: "the Windows Credential Manager".to_owned(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// An item of its own in the real Credential Manager, removed again even if a test fails.
    struct TestItem {
        secrets: WindowsSecrets,
        item: SecretItem,
        folder: tempfile::TempDir,
    }

    impl TestItem {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let file = folder.path().join(r"claude\.credentials.json");
            let named = |service: String| SecretItem {
                service,
                account: "tester".to_owned(),
            };
            Self {
                secrets: WindowsSecrets {
                    claude_code_login: named(file.display().to_string()),
                },
                item: named(format!("Yee-haw test: {}", uuid::Uuid::new_v4())),
                folder,
            }
        }
    }

    impl Drop for TestItem {
        fn drop(&mut self) {
            let _ = self.secrets.delete(&self.item);
        }
    }

    #[test]
    fn stored_logins_are_kept_replaced_and_deleted() {
        let test = TestItem::new();
        let (secrets, item) = (&test.secrets, &test.item);
        assert_eq!(secrets.read(item).unwrap(), None);
        for login in [r#"{"accessToken":"a"}"#, r#"{"accessToken":"ğüş"}"#] {
            secrets.write(item, login).unwrap();
            assert_eq!(secrets.read(item).unwrap().as_deref(), Some(login));
        }
        secrets.delete(item).unwrap();
        assert_eq!(secrets.read(item).unwrap(), None);
        secrets.delete(item).unwrap();
    }

    #[test]
    fn the_largest_login_fits_and_a_larger_one_is_refused() {
        let test = TestItem::new();
        let largest = "x".repeat(MAX_SECRET_BYTES);
        test.secrets.write(&test.item, &largest).unwrap();
        assert_eq!(
            test.secrets.read(&test.item).unwrap(),
            Some(largest.clone())
        );

        assert!(
            test.secrets
                .write(&test.item, &format!("{largest}x"))
                .is_err()
        );
        assert_eq!(test.secrets.read(&test.item).unwrap(), Some(largest));
    }

    #[test]
    fn claude_codes_own_login_is_its_file_whatever_its_size() {
        let test = TestItem::new();
        let secrets = &test.secrets;
        let item = secrets.claude_code_login.clone();
        let file = test.folder.path().join(r"claude\.credentials.json");
        assert_eq!(secrets.read(&item).unwrap(), None);

        let login = "x".repeat(2 * MAX_SECRET_BYTES);
        secrets.write(&item, &login).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), login);
        assert_eq!(secrets.read(&item).unwrap(), Some(login));

        secrets.delete(&item).unwrap();
        assert!(!file.exists());
    }
}

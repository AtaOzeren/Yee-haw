use crate::{
    Error, Result,
    platform::{SecretItem, SecretStore},
};
use keyring_core::{Entry, api::CredentialStoreApi};
use std::collections::HashMap;
use windows_native_keyring_store::Store;

/// The Credential Manager takes at most this many bytes per item.
const MAX_SECRET_BYTES: usize = 2560;
/// Kept on this computer: never copied to others the user signs in to.
const PERSISTENCE: &str = "Local";

pub(super) struct CredentialManager;

impl SecretStore for CredentialManager {
    fn read(&self, item: &SecretItem) -> Result<Option<String>> {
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
        self.check_fits(item, value)?;
        entry(item)?
            .set_secret(value.as_bytes())
            .map_err(|error| failure(&error))
    }

    fn delete(&self, item: &SecretItem) -> Result<()> {
        match entry(item)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(error) => Err(failure(&error)),
        }
    }

    fn check_fits(&self, _item: &SecretItem, value: &str) -> Result<()> {
        if value.len() <= MAX_SECRET_BYTES {
            return Ok(());
        }
        Err(Error::Inconsistent(format!(
            "the login is {} bytes long, and the Windows Credential Manager takes at most \
             {MAX_SECRET_BYTES}",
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
    use crate::long_secret::LongSecret;

    /// An item of its own in the real Credential Manager, removed again even if a test fails.
    struct TestItem(SecretItem);

    impl TestItem {
        fn new() -> Self {
            Self(SecretItem {
                service: format!("Yee-haw test: {}", uuid::Uuid::new_v4()),
                account: "tester".to_owned(),
            })
        }
    }

    impl Drop for TestItem {
        fn drop(&mut self) {
            let _ = LongSecret::new(&CredentialManager, self.0.clone()).delete();
            let _ = CredentialManager.delete(&self.0);
        }
    }

    #[test]
    fn stored_logins_are_kept_replaced_and_deleted() {
        let test = TestItem::new();
        let (secrets, item) = (CredentialManager, &test.0);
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
        let (secrets, item) = (CredentialManager, &test.0);
        let largest = "x".repeat(MAX_SECRET_BYTES);
        secrets.write(item, &largest).unwrap();
        assert_eq!(secrets.read(item).unwrap(), Some(largest.clone()));

        assert!(secrets.write(item, &format!("{largest}x")).is_err());
        assert_eq!(secrets.read(item).unwrap(), Some(largest));
    }

    #[test]
    fn a_chatgpt_login_fits_in_parts() {
        let test = TestItem::new();
        let secret = LongSecret::new(&CredentialManager, test.0.clone());
        let login = "ğ".repeat(2 * MAX_SECRET_BYTES);
        secret.write(&login).unwrap();
        assert_eq!(secret.read().unwrap(), Some(login));
        secret.delete().unwrap();
        assert_eq!(secret.read().unwrap(), None);
    }
}

//! The Secret Service, which GNOME Keyring and KWallet both offer.

use crate::{
    Error, Result,
    platform::{SecretItem, SecretStore},
};
use keyring_core::{Entry, api::CredentialStoreApi};
use zbus_secret_service_keyring_store::Store;

pub(super) struct SecretService;

impl SecretStore for SecretService {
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
}

fn entry(item: &SecretItem) -> Result<Entry> {
    Store::new()
        .and_then(|store| store.build(&item.service, &item.account, None))
        .map_err(|error| failure(&error))
}

/// None of these errors carries a secret: only passwords are decoded, and Yee-haw stores bytes.
fn failure(error: &keyring_core::Error) -> Error {
    Error::Tool {
        tool: "the system's keyring (GNOME Keyring or KWallet must be installed and unlocked)"
            .to_owned(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::long_secret::LongSecret;

    struct TestItem(SecretItem);

    impl Drop for TestItem {
        fn drop(&mut self) {
            let _ = LongSecret::new(&SecretService, self.0.clone()).delete();
            let _ = SecretService.delete(&self.0);
        }
    }

    /// Run it with `cargo test -p yeehaw-core -- --ignored` on a desktop.
    #[test]
    #[ignore = "needs an unlocked keyring"]
    fn stored_logins_are_kept_replaced_and_deleted() {
        let test = TestItem(SecretItem {
            service: format!("Yee-haw test: {}", uuid::Uuid::new_v4()),
            account: "tester".to_owned(),
        });
        assert_eq!(SecretService.read(&test.0).unwrap(), None);
        for login in [r#"{"accessToken":"a"}"#, r#"{"accessToken":"ğüş"}"#] {
            SecretService.write(&test.0, login).unwrap();
            assert_eq!(SecretService.read(&test.0).unwrap().as_deref(), Some(login));
        }
        SecretService.delete(&test.0).unwrap();
        assert_eq!(SecretService.read(&test.0).unwrap(), None);
        SecretService.delete(&test.0).unwrap();

        let long = LongSecret::new(&SecretService, test.0.clone());
        let login = "ğ".repeat(4000);
        long.write(&login).unwrap();
        assert_eq!(long.read().unwrap(), Some(login));
        long.delete().unwrap();
        assert_eq!(long.read().unwrap(), None);
    }
}

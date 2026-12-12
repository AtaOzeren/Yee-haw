//! How Claude Code names its Keychain item. Must match Claude Code exactly, or Yee-haw would
//! switch an item Claude Code never reads.

use crate::{Environment, hex, platform::SecretItem};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

const SERVICE: &str = "Claude Code-credentials";
const FALLBACK_ACCOUNT: &str = "claude-code-user";
const CONFIG_DIR_HASH_LENGTH: usize = 8;

pub fn credentials_item(environment: &Environment) -> SecretItem {
    SecretItem {
        service: format!("{SERVICE}{}", config_dir_suffix(environment)),
        account: keychain_account(environment),
    }
}

/// `$USER`, or a fixed name when `$USER` has characters Claude Code does not accept.
pub fn keychain_account(environment: &Environment) -> String {
    let accepted = |user: &&String| {
        !user.is_empty()
            && user
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
    };
    environment
        .user
        .as_ref()
        .filter(accepted)
        .map_or_else(|| FALLBACK_ACCOUNT.to_owned(), Clone::clone)
}

/// A custom config folder gets its own item: `-` and the first 8 hex digits of the SHA-256 of
/// the folder path in NFC form.
fn config_dir_suffix(environment: &Environment) -> String {
    let folder = match (
        &environment.secure_storage_config_dir,
        &environment.claude_config_dir,
    ) {
        (Some(folder), _) if folder.is_empty() => return String::new(),
        (Some(folder), _) | (None, Some(folder)) => folder,
        (None, None) => return String::new(),
    };
    let normalized: String = folder.nfc().collect();
    let digest = hex::encode(&Sha256::digest(normalized.as_bytes()));
    format!("-{}", &digest[..CONFIG_DIR_HASH_LENGTH])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn environment() -> Environment {
        Environment {
            home: PathBuf::from("/Users/test"),
            user: Some("ataozeren".to_owned()),
            claude_config_dir: None,
            secure_storage_config_dir: None,
        }
    }

    #[test]
    fn default_item_matches_claude_code() {
        let item = credentials_item(&environment());
        assert_eq!(item.service, "Claude Code-credentials");
        assert_eq!(item.account, "ataozeren");
    }

    #[test]
    fn custom_config_dir_adds_hash_suffix() {
        let environment = Environment {
            claude_config_dir: Some("/Users/test/.claude-work".to_owned()),
            ..environment()
        };
        // Reference value computed with Node's crypto, as Claude Code does.
        assert_eq!(
            credentials_item(&environment).service,
            "Claude Code-credentials-03abf0ee"
        );
    }

    #[test]
    fn config_dir_is_hashed_in_nfc_form() {
        let decomposed = Environment {
            claude_config_dir: Some("/Users/test/o\u{308}zel".to_owned()),
            ..environment()
        };
        assert_eq!(
            credentials_item(&decomposed).service,
            "Claude Code-credentials-fdd2b346"
        );
    }

    #[test]
    fn empty_secure_storage_dir_forces_default_item() {
        let environment = Environment {
            claude_config_dir: Some("/Users/test/.claude-work".to_owned()),
            secure_storage_config_dir: Some(String::new()),
            ..environment()
        };
        assert_eq!(
            credentials_item(&environment).service,
            "Claude Code-credentials"
        );
    }

    #[test]
    fn secure_storage_dir_takes_precedence() {
        let environment = Environment {
            claude_config_dir: Some("/somewhere/else".to_owned()),
            secure_storage_config_dir: Some("/Users/test/.claude-work".to_owned()),
            ..environment()
        };
        assert_eq!(
            credentials_item(&environment).service,
            "Claude Code-credentials-03abf0ee"
        );
    }

    #[test]
    fn unusual_user_names_fall_back() {
        for user in [None, Some(String::new()), Some("ata özeren".to_owned())] {
            let environment = Environment {
                user,
                ..environment()
            };
            assert_eq!(keychain_account(&environment), FALLBACK_ACCOUNT);
        }
    }
}

//! Claude Code's own login storage, as Claude Code itself reads and writes it.

mod config_file;
mod credential;
// Only macOS has a Keychain; other systems build this for the tests alone.
#[cfg(any(target_os = "macos", test))]
mod keychain;
mod target;

pub(crate) use config_file::{ConfigFile, email};
pub(crate) use target::ClaudeCodeTarget;

use crate::{Environment, platform::SecretItem};
use std::path::PathBuf;

const LEGACY_CONFIG_FILE: &str = ".config.json";
const CONFIG_FILE: &str = ".claude.json";
const FALLBACK_ACCOUNT: &str = "claude-code-user";

/// `~/.claude.json`, or the file Claude Code picks when `CLAUDE_CONFIG_DIR` is set or an old
/// `.config.json` is still around.
pub(crate) fn config_file_path(environment: &Environment) -> PathBuf {
    let legacy = config_dir(environment).join(LEGACY_CONFIG_FILE);
    if legacy.exists() {
        return legacy;
    }
    environment
        .claude_config_dir
        .as_ref()
        .map_or_else(|| environment.home.clone(), PathBuf::from)
        .join(CONFIG_FILE)
}

/// One folder of transcripts per folder Claude Code has worked in.
pub(crate) fn projects_dir(environment: &Environment) -> PathBuf {
    config_dir(environment).join("projects")
}

/// Claude Code's login: an item in the Keychain on macOS.
#[cfg(target_os = "macos")]
pub(crate) fn credentials_item(environment: &Environment) -> SecretItem {
    keychain::credentials_item(environment)
}

/// Claude Code's login: on Windows and Linux a file, whose path is the item's service.
#[cfg(not(target_os = "macos"))]
pub(crate) fn credentials_item(environment: &Environment) -> SecretItem {
    SecretItem {
        service: config_dir(environment)
            .join(".credentials.json")
            .display()
            .to_string(),
        account: keychain_account(environment),
    }
}

/// Fails where Claude Code would keep its login in a file Yee-haw does not know.
#[cfg(not(target_os = "macos"))]
pub(crate) fn check_environment(environment: &Environment) -> crate::Result<()> {
    if environment
        .secure_storage_config_dir
        .as_ref()
        .is_some_and(|folder| !folder.is_empty())
    {
        return Err(crate::Error::Inconsistent(
            "CLAUDE_SECURESTORAGE_CONFIG_DIR is set, and Yee-haw does not know where Claude Code \
             keeps its login then"
                .to_owned(),
        ));
    }
    Ok(())
}

/// `$USER`, or a fixed name when `$USER` has characters Claude Code does not accept.
pub(crate) fn keychain_account(environment: &Environment) -> String {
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

fn config_dir(environment: &Environment) -> PathBuf {
    environment
        .claude_config_dir
        .as_ref()
        .map_or_else(|| environment.home.join(".claude"), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(home: &std::path::Path, config_dir: Option<&str>) -> Environment {
        Environment {
            home: home.to_path_buf(),
            user: Some("ata".to_owned()),
            claude_config_dir: config_dir.map(str::to_owned),
            ..Environment::default()
        }
    }

    #[test]
    fn config_file_defaults_to_home() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(
            config_file_path(&environment(home.path(), None)),
            home.path().join(".claude.json")
        );
    }

    #[test]
    fn config_file_follows_claude_config_dir() {
        let home = tempfile::tempdir().unwrap();
        let custom = home.path().join("work");
        assert_eq!(
            config_file_path(&environment(home.path(), custom.to_str())),
            custom.join(".claude.json")
        );
    }

    #[test]
    fn transcripts_follow_claude_config_dir() {
        let home = std::path::Path::new("/home/rider");
        assert_eq!(
            projects_dir(&environment(home, None)),
            home.join(".claude/projects")
        );
        assert_eq!(
            projects_dir(&environment(home, Some("/work"))),
            std::path::Path::new("/work/projects")
        );
    }

    #[test]
    fn legacy_config_file_wins_when_present() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir(home.path().join(".claude")).unwrap();
        std::fs::write(home.path().join(".claude/.config.json"), "{}").unwrap();
        assert_eq!(
            config_file_path(&environment(home.path(), None)),
            home.path().join(".claude/.config.json")
        );
    }

    #[test]
    fn unusual_user_names_fall_back() {
        for user in [None, Some(String::new()), Some("rider çöl".to_owned())] {
            let environment = Environment {
                user,
                ..Environment::default()
            };
            assert_eq!(keychain_account(&environment), FALLBACK_ACCOUNT);
        }
    }
}

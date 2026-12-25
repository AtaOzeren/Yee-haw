//! Claude Code's own login storage, as Claude Code itself reads and writes it.

mod config_file;
mod credential;
mod keychain;
mod target;

pub(crate) use config_file::{ConfigFile, email};
pub use keychain::{credentials_item, keychain_account};
pub(crate) use target::ClaudeCodeTarget;

use crate::Environment;
use std::path::PathBuf;

const LEGACY_CONFIG_FILE: &str = ".config.json";
const CONFIG_FILE: &str = ".claude.json";

/// `~/.claude.json`, or the file Claude Code picks when `CLAUDE_CONFIG_DIR` is set or an old
/// `.config.json` is still around.
pub fn config_file_path(environment: &Environment) -> PathBuf {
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

/// Where Claude Code keeps its login on Windows.
#[cfg(windows)]
pub(crate) fn credentials_file(environment: &Environment) -> PathBuf {
    config_dir(environment).join(".credentials.json")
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
            secure_storage_config_dir: None,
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
    fn legacy_config_file_wins_when_present() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir(home.path().join(".claude")).unwrap();
        std::fs::write(home.path().join(".claude/.config.json"), "{}").unwrap();
        assert_eq!(
            config_file_path(&environment(home.path(), None)),
            home.path().join(".claude/.config.json")
        );
    }
}

use crate::{Error, Result, fs_util};
use std::path::Path;

const CONFIG_FILE: &str = "config.toml";
const STORE_KEY: &str = "cli_auth_credentials_store";
/// What Codex does when the setting is missing.
const FILE_STORE: &str = "file";

/// Fails unless Codex keeps its login in `auth.json`. An entry in the system's password store
/// belongs to the program that made it: the system would ask for permission on every switch, and
/// then again when Codex reads what Yee-haw wrote.
pub(super) fn check_login_is_a_file(codex_home: &Path) -> Result<()> {
    let path = codex_home.join(CONFIG_FILE);
    let Some(text) = fs_util::read_optional(&path)? else {
        return Ok(());
    };
    let settings: toml::Table = text
        .parse()
        .map_err(|error| Error::format(path.display().to_string(), &error))?;
    match settings.get(STORE_KEY).map(toml::Value::as_str) {
        None | Some(Some(FILE_STORE)) => Ok(()),
        Some(store) => Err(Error::Inconsistent(format!(
            "{STORE_KEY} is \"{}\" in {}, and Yee-haw can only switch a Codex login that is kept \
             in a file; set it to \"{FILE_STORE}\" and log in again",
            store.unwrap_or("not a text"),
            path.display()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(config: &str) -> Result<()> {
        let home = tempfile::tempdir().unwrap();
        std::fs::write(home.path().join(CONFIG_FILE), config).unwrap();
        check_login_is_a_file(home.path())
    }

    #[test]
    fn the_file_is_what_codex_uses_by_default() {
        let empty = tempfile::tempdir().unwrap();
        check_login_is_a_file(empty.path()).unwrap();
        check("model = \"gpt-6\"\n").unwrap();
        check("cli_auth_credentials_store = \"file\"\n").unwrap();
    }

    #[test]
    fn other_stores_are_refused_by_name() {
        for store in ["keyring", "auto", "ephemeral"] {
            let outcome = check(&format!("cli_auth_credentials_store = \"{store}\"\n"));
            assert!(
                matches!(&outcome, Err(Error::Inconsistent(message)) if message.contains(store)),
                "{outcome:?}"
            );
        }
    }

    #[test]
    fn a_table_with_the_same_key_is_not_the_setting() {
        check("[profiles.work]\ncli_auth_credentials_store = \"keyring\"\n").unwrap();
    }

    #[test]
    fn unreadable_settings_are_an_error() {
        assert!(matches!(check("model = "), Err(Error::Format { .. })));
    }
}

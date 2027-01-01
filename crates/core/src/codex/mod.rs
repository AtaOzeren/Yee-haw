//! Codex's own login storage, as Codex itself reads and writes it, and its import of chats. The
//! ChatGPT desktop app, the `codex` command and the editor extensions share both.

// Where the Codex program is on Windows and Linux is not known yet.
#[cfg(target_os = "macos")]
mod app;
#[cfg(target_os = "macos")]
mod import;
mod lock;
mod login;
#[cfg(target_os = "macos")]
mod server;
mod settings;
mod target;
#[cfg(target_os = "macos")]
mod threads;

#[cfg(target_os = "macos")]
pub(crate) use app::CodexApp;
#[cfg(test)]
pub(crate) use login::login_of;
pub(crate) use target::CodexTarget;

use crate::{Environment, fs_util};
use std::path::PathBuf;

/// `CODEX_HOME`, or `~/.codex`. Codex follows links in it, so every spelling is the same folder.
pub(crate) fn home(environment: &Environment) -> PathBuf {
    let folder = environment
        .codex_home
        .clone()
        .unwrap_or_else(|| environment.home.join(".codex"));
    fs_util::resolved(&folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(home: &std::path::Path) -> Environment {
        Environment {
            home: fs_util::resolved(home),
            ..Environment::default()
        }
    }

    #[test]
    fn the_folder_is_in_the_home_folder() {
        let folder = tempfile::tempdir().unwrap();
        let environment = environment(folder.path());
        assert_eq!(home(&environment), environment.home.join(".codex"));
    }

    #[test]
    fn codex_home_wins() {
        let folder = tempfile::tempdir().unwrap();
        let mut environment = environment(folder.path());
        let elsewhere = environment.home.join("somewhere/else");
        environment.codex_home = Some(elsewhere.clone());
        assert_eq!(home(&environment), elsewhere);
    }

    #[test]
    fn every_spelling_is_the_same_folder() {
        let folder = tempfile::tempdir().unwrap();
        let mut environment = environment(folder.path());
        let codex = environment.home.join(".codex");
        std::fs::create_dir_all(codex.join("skills")).unwrap();
        environment.codex_home = Some(codex.join("skills").join(".."));
        assert_eq!(home(&environment), codex);
    }
}

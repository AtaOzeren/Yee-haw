//! `yeehaw-claude-<account>` terminal commands: links to the `yeehaw` binary, which reads the
//! name it was started under.

use crate::{Error, Result, accounts::Account, fs_util};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub const COMMAND_PREFIX: &str = "yeehaw-claude-";
const EXECUTABLE_NAME: &str = "yeehaw";

/// The account command name in a program name such as `yeehaw-claude-ata`.
pub fn account_command(program_name: &str) -> Option<&str> {
    program_name
        .strip_prefix(COMMAND_PREFIX)
        .filter(|command| !command.is_empty())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LinkReport {
    pub created: Vec<String>,
    pub removed: Vec<String>,
    /// Names taken by a file Yee-haw did not create; such files are never touched.
    pub blocked: Vec<String>,
}

pub(crate) struct CommandLinks<'a> {
    bin_dir: &'a Path,
    executable: &'a Path,
}

enum LinkState {
    Missing,
    Ours { target: PathBuf },
    Foreign,
}

impl<'a> CommandLinks<'a> {
    pub fn new(bin_dir: &'a Path, executable: &'a Path) -> Self {
        Self {
            bin_dir,
            executable,
        }
    }

    /// Makes the commands match the accounts: creates missing ones, repairs ones pointing to an
    /// old binary, and removes Yee-haw's own links whose account is gone.
    pub fn sync(&self, accounts: &[Account]) -> Result<LinkReport> {
        fs::create_dir_all(self.bin_dir).map_err(Error::io_at("creating folder", self.bin_dir))?;
        let wanted: BTreeSet<String> = accounts
            .iter()
            .map(|account| format!("{COMMAND_PREFIX}{}", account.command))
            .collect();
        let mut report = LinkReport::default();
        for name in self.existing_command_names()? {
            if !wanted.contains(&name) && matches!(self.state(&name), LinkState::Ours { .. }) {
                fs_util::remove_file_if_present(&self.bin_dir.join(&name))?;
                report.removed.push(name);
            }
        }
        for name in wanted {
            match self.state(&name) {
                LinkState::Missing => {
                    self.link(&name)?;
                    report.created.push(name);
                }
                LinkState::Ours { target } if target != self.executable => {
                    fs_util::remove_file_if_present(&self.bin_dir.join(&name))?;
                    self.link(&name)?;
                    report.created.push(name);
                }
                LinkState::Ours { .. } => {}
                LinkState::Foreign => report.blocked.push(name),
            }
        }
        Ok(report)
    }

    fn existing_command_names(&self) -> Result<Vec<String>> {
        let entries =
            fs::read_dir(self.bin_dir).map_err(Error::io_at("reading folder", self.bin_dir))?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(Error::io_at("reading folder", self.bin_dir))?;
            if let Some(name) = entry.file_name().to_str()
                && name.starts_with(COMMAND_PREFIX)
            {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    fn state(&self, name: &str) -> LinkState {
        let path = self.bin_dir.join(name);
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            return LinkState::Missing;
        };
        if !metadata.is_symlink() {
            return LinkState::Foreign;
        }
        match fs::read_link(&path) {
            Ok(target)
                if target
                    .file_name()
                    .is_some_and(|file| file == EXECUTABLE_NAME) =>
            {
                LinkState::Ours { target }
            }
            _ => LinkState::Foreign,
        }
    }

    #[cfg(unix)]
    fn link(&self, name: &str) -> Result<()> {
        let path = self.bin_dir.join(name);
        std::os::unix::fs::symlink(self.executable, &path).map_err(Error::io_at("creating", &path))
    }

    #[cfg(not(unix))]
    fn link(&self, _name: &str) -> Result<()> {
        Err(Error::UnsupportedPlatform)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::accounts::{AccountRequest, DisplayName, Registry};
    use std::os::unix::fs::symlink;

    struct Fixture {
        _folder: tempfile::TempDir,
        bin_dir: PathBuf,
        executable: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let bin_dir = folder.path().join("bin");
            let executable = folder.path().join("release/yeehaw");
            Self {
                _folder: folder,
                bin_dir,
                executable,
            }
        }

        fn links(&self) -> CommandLinks<'_> {
            CommandLinks::new(&self.bin_dir, &self.executable)
        }
    }

    fn accounts(names: &[&str]) -> Vec<Account> {
        let request = |name| AccountRequest::named(DisplayName::parse(name).unwrap());
        let mut registry = Registry::new(request(names[0]));
        for name in &names[1..] {
            registry.add(request(name)).unwrap();
        }
        registry.accounts().to_vec()
    }

    #[test]
    fn program_name_selects_account_command() {
        assert_eq!(account_command("yeehaw-claude-ata"), Some("ata"));
        assert_eq!(account_command("yeehaw-claude-"), None);
        assert_eq!(account_command("yeehaw"), None);
    }

    #[test]
    fn creates_one_link_per_account() {
        let fixture = Fixture::new();
        let report = fixture
            .links()
            .sync(&accounts(&["ata", "Side Project"]))
            .unwrap();
        assert_eq!(
            report.created,
            ["yeehaw-claude-ata", "yeehaw-claude-side-project"]
        );
        assert_eq!(
            fs::read_link(fixture.bin_dir.join("yeehaw-claude-ata")).unwrap(),
            fixture.executable
        );
    }

    #[test]
    fn second_sync_changes_nothing() {
        let fixture = Fixture::new();
        let accounts = accounts(&["ata"]);
        fixture.links().sync(&accounts).unwrap();
        assert_eq!(
            fixture.links().sync(&accounts).unwrap(),
            LinkReport::default()
        );
    }

    #[test]
    fn links_of_removed_accounts_are_deleted() {
        let fixture = Fixture::new();
        fixture.links().sync(&accounts(&["ata", "ahmet"])).unwrap();
        let report = fixture.links().sync(&accounts(&["ata"])).unwrap();
        assert_eq!(report.removed, ["yeehaw-claude-ahmet"]);
        assert!(!fixture.bin_dir.join("yeehaw-claude-ahmet").exists());
    }

    #[test]
    fn links_to_an_old_binary_are_repaired() {
        let fixture = Fixture::new();
        fs::create_dir_all(&fixture.bin_dir).unwrap();
        symlink(
            "/old/place/yeehaw",
            fixture.bin_dir.join("yeehaw-claude-ata"),
        )
        .unwrap();

        let report = fixture.links().sync(&accounts(&["ata"])).unwrap();

        assert_eq!(report.created, ["yeehaw-claude-ata"]);
        assert_eq!(
            fs::read_link(fixture.bin_dir.join("yeehaw-claude-ata")).unwrap(),
            fixture.executable
        );
    }

    #[test]
    fn files_yeehaw_did_not_create_are_never_touched() {
        let fixture = Fixture::new();
        fs::create_dir_all(&fixture.bin_dir).unwrap();
        fs::write(fixture.bin_dir.join("yeehaw-claude-ata"), "#!/bin/sh\n").unwrap();
        symlink("/usr/bin/true", fixture.bin_dir.join("yeehaw-claude-old")).unwrap();

        let report = fixture.links().sync(&accounts(&["ata"])).unwrap();

        assert_eq!(report.blocked, ["yeehaw-claude-ata"]);
        assert_eq!(report.removed, Vec::<String>::new());
        assert_eq!(
            fs::read_to_string(fixture.bin_dir.join("yeehaw-claude-ata")).unwrap(),
            "#!/bin/sh\n"
        );
        assert!(fixture.bin_dir.join("yeehaw-claude-old").is_symlink());
    }
}

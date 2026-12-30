//! `yeehaw-claude-<account>` and `yeehaw-chatgpt-<account>` terminal commands, one small file per
//! account that starts the `yeehaw` binary.

#[cfg(windows)]
#[path = "commands/batch.rs"]
mod link;
#[cfg(not(windows))]
#[path = "commands/symlink.rs"]
mod link;

use crate::{Environment, Error, Result, Service, accounts::Account, fs_util};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

/// The account a terminal command such as `yeehaw-claude-ata` is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountCommand<'n> {
    pub service: Service,
    /// The account's command name, such as `ata`.
    pub account: &'n str,
}

impl<'n> AccountCommand<'n> {
    pub fn parse(program_name: &'n str) -> Option<Self> {
        Service::ALL.into_iter().find_map(|service| {
            program_name
                .strip_prefix(service.command_prefix())
                .filter(|account| !account.is_empty())
                .map(|account| Self { service, account })
        })
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LinkReport {
    pub created: Vec<String>,
    pub removed: Vec<String>,
    /// Names taken by a file Yee-haw did not create; such files are never touched.
    pub blocked: Vec<String>,
}

/// Removes every account command Yee-haw made, for when Yee-haw itself is uninstalled. The
/// accounts stay.
pub fn remove_all(environment: &Environment) -> Result<LinkReport> {
    remove_all_in(&environment.bin_dir())
}

fn remove_all_in(bin_dir: &Path) -> Result<LinkReport> {
    if !bin_dir.is_dir() {
        return Ok(LinkReport::default());
    }
    let mut report = LinkReport::default();
    for service in Service::ALL {
        let links = CommandLinks {
            service,
            bin_dir,
            // With no accounts nothing is created, so the binary to start does not matter.
            executable: Path::new(""),
        };
        report.removed.extend(links.sync(&[])?.removed);
    }
    Ok(report)
}

/// The commands of one service's accounts.
pub(crate) struct CommandLinks<'a> {
    pub service: Service,
    pub bin_dir: &'a Path,
    pub executable: &'a Path,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinkState {
    Missing,
    Current,
    /// Yee-haw's own, but it starts a binary that has moved.
    Outdated,
    Foreign,
}

impl CommandLinks<'_> {
    /// Makes the commands match the accounts: creates missing ones, repairs ones pointing to an
    /// old binary, and removes Yee-haw's own links whose account is gone.
    pub fn sync(&self, accounts: &[Account]) -> Result<LinkReport> {
        fs::create_dir_all(self.bin_dir).map_err(Error::io_at("creating folder", self.bin_dir))?;
        let wanted: BTreeSet<String> = accounts
            .iter()
            .map(|account| format!("{}{}", self.service.command_prefix(), account.command))
            .collect();
        let mut report = LinkReport::default();
        for name in self.existing_command_names()? {
            if !wanted.contains(&name)
                && matches!(self.state(&name), LinkState::Current | LinkState::Outdated)
            {
                fs_util::remove_file_if_present(&self.path(&name))?;
                report.removed.push(name);
            }
        }
        for name in wanted {
            match self.state(&name) {
                LinkState::Missing => {
                    link::create(&self.path(&name), self.executable)?;
                    report.created.push(name);
                }
                LinkState::Outdated => {
                    fs_util::remove_file_if_present(&self.path(&name))?;
                    link::create(&self.path(&name), self.executable)?;
                    report.created.push(name);
                }
                LinkState::Current => {}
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
            if let Some(name) = entry.file_name().to_str().and_then(link::command_in)
                && name.starts_with(self.service.command_prefix())
            {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.bin_dir.join(link::file_name(name))
    }

    fn state(&self, name: &str) -> LinkState {
        link::state(&self.path(name), self.executable)
    }
}

/// The file of a Claude account's command, for tests of whole operations.
#[cfg(test)]
pub(crate) fn command_file(bin_dir: &Path, command: &str) -> PathBuf {
    service_command_file(Service::Claude, bin_dir, command)
}

#[cfg(test)]
pub(crate) fn service_command_file(service: Service, bin_dir: &Path, command: &str) -> PathBuf {
    bin_dir.join(link::file_name(&format!(
        "{}{command}",
        service.command_prefix()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::{AccountRequest, DisplayName, Registry};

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
            self.links_of(Service::Claude)
        }

        fn links_of(&self, service: Service) -> CommandLinks<'_> {
            CommandLinks {
                service,
                bin_dir: &self.bin_dir,
                executable: &self.executable,
            }
        }

        fn state(&self, name: &str) -> LinkState {
            self.links().state(name)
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
        for (name, service) in [
            ("yeehaw-claude-ata", Service::Claude),
            ("yeehaw-chatgpt-ata", Service::ChatGpt),
        ] {
            let account = "ata";
            assert_eq!(
                AccountCommand::parse(name),
                Some(AccountCommand { service, account })
            );
        }
        for name in ["yeehaw-claude-", "yeehaw-chatgpt-", "yeehaw"] {
            assert_eq!(AccountCommand::parse(name), None);
        }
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
        assert_eq!(fixture.state("yeehaw-claude-ata"), LinkState::Current);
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
        assert_eq!(fixture.state("yeehaw-claude-ahmet"), LinkState::Missing);
    }

    #[test]
    fn links_to_an_old_binary_are_repaired() {
        let fixture = Fixture::new();
        let accounts = accounts(&["ata"]);
        CommandLinks {
            executable: Path::new("/old/place/yeehaw"),
            ..fixture.links()
        }
        .sync(&accounts)
        .unwrap();
        assert_eq!(fixture.state("yeehaw-claude-ata"), LinkState::Outdated);

        let report = fixture.links().sync(&accounts).unwrap();

        assert_eq!(report.created, ["yeehaw-claude-ata"]);
        assert_eq!(fixture.state("yeehaw-claude-ata"), LinkState::Current);
    }

    #[test]
    fn uninstalling_removes_only_yeehaws_own_commands() {
        let fixture = Fixture::new();
        assert_eq!(
            remove_all_in(&fixture.bin_dir).unwrap(),
            LinkReport::default()
        );
        fixture.links().sync(&accounts(&["ata", "ahmet"])).unwrap();
        fixture
            .links_of(Service::ChatGpt)
            .sync(&accounts(&["work"]))
            .unwrap();
        let foreign = command_file(&fixture.bin_dir, "old");
        fs::write(&foreign, "somebody else's\n").unwrap();

        let report = remove_all_in(&fixture.bin_dir).unwrap();

        assert_eq!(
            report.removed,
            [
                "yeehaw-claude-ahmet",
                "yeehaw-claude-ata",
                "yeehaw-chatgpt-work"
            ]
        );
        assert!(foreign.exists());
    }

    #[test]
    fn each_service_only_looks_after_its_own_commands() {
        let fixture = Fixture::new();
        fixture.links().sync(&accounts(&["ata", "ahmet"])).unwrap();
        let chatgpt = fixture.links_of(Service::ChatGpt);
        chatgpt.sync(&accounts(&["ata"])).unwrap();

        fixture.links().sync(&accounts(&["ata"])).unwrap();
        assert_eq!(fixture.state("yeehaw-claude-ahmet"), LinkState::Missing);
        assert_eq!(fixture.state("yeehaw-chatgpt-ata"), LinkState::Current);

        chatgpt.sync(&accounts(&["work"])).unwrap();
        assert_eq!(fixture.state("yeehaw-chatgpt-ata"), LinkState::Missing);
        assert_eq!(fixture.state("yeehaw-claude-ata"), LinkState::Current);
    }

    #[test]
    fn files_yeehaw_did_not_create_are_never_touched() {
        let fixture = Fixture::new();
        fs::create_dir_all(&fixture.bin_dir).unwrap();
        let taken = command_file(&fixture.bin_dir, "ata");
        let unrelated = command_file(&fixture.bin_dir, "old");
        fs::write(&taken, "somebody else's\n").unwrap();
        fs::write(&unrelated, "somebody else's\n").unwrap();

        let report = fixture.links().sync(&accounts(&["ata"])).unwrap();

        assert_eq!(report.blocked, ["yeehaw-claude-ata"]);
        assert_eq!(report.removed, Vec::<String>::new());
        for file in [taken, unrelated] {
            assert_eq!(fs::read_to_string(file).unwrap(), "somebody else's\n");
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_to_other_programs_are_never_touched() {
        let fixture = Fixture::new();
        fs::create_dir_all(&fixture.bin_dir).unwrap();
        let link = fixture.bin_dir.join("yeehaw-claude-old");
        std::os::unix::fs::symlink("/usr/bin/true", &link).unwrap();

        let report = fixture.links().sync(&accounts(&["ata"])).unwrap();

        assert_eq!(report.removed, Vec::<String>::new());
        assert!(link.is_symlink());
    }

    /// The whole chain on Windows: the command starts the binary with the account's name and
    /// passes on options and the exit code.
    #[cfg(windows)]
    #[test]
    fn a_batch_command_starts_the_binary() {
        let mut fixture = Fixture::new();
        fixture.executable = fixture.executable.with_extension("cmd");
        fs::create_dir_all(fixture.executable.parent().unwrap()).unwrap();
        fs::write(&fixture.executable, "@echo got %*\r\n@exit /b 7\r\n").unwrap();
        fixture.links().sync(&accounts(&["Side Project"])).unwrap();

        let output = std::process::Command::new(command_file(&fixture.bin_dir, "side-project"))
            .arg("--yes")
            .output()
            .unwrap();

        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            "got switch side-project --yes"
        );
        assert_eq!(output.status.code(), Some(7));
    }
}

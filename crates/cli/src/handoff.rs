//! Quitting a desktop app ends every process it started, including a `yeehaw` run from the app's
//! own terminal. Such a switch is handed to a copy of `yeehaw` that no longer belongs to the app.

#[cfg(target_os = "linux")]
#[path = "handoff/linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "handoff/macos.rs"]
mod system;
#[cfg(windows)]
#[path = "handoff/windows.rs"]
mod system;

pub use system::notify;

use anyhow::{Context, Result};
use std::{
    fs::File,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use yeehaw_core::{AccountManager, Locations, accounts::Account, chats::ChatId};

const DETACH_TIMEOUT: Duration = Duration::from_secs(5);
const DETACH_POLL: Duration = Duration::from_millis(25);

/// What is left to do outside the app.
pub struct Handover<'a> {
    pub target: &'a Account,
    /// The chat to open after the switch.
    pub chat: Option<ChatId>,
}

impl Handover<'_> {
    /// `switch <account>` or `send <chat> <account>`.
    fn arguments(&self) -> Vec<String> {
        let account = self.target.command.to_string();
        match self.chat {
            None => vec!["switch".to_owned(), account],
            Some(chat) => vec!["send".to_owned(), chat.to_string(), account],
        }
    }
}

/// Starts `yeehaw` again on its own, with `--yes --detached`, writing to the switch log.
/// Confirmation questions must be answered before this point.
pub fn spawn(locations: &Locations, handover: &Handover) -> Result<()> {
    spawn_child(locations, handover).map(drop)
}

fn spawn_child(locations: &Locations, handover: &Handover) -> Result<Child> {
    let log_path = locations.switch_log();
    let log = File::create(&log_path)
        .with_context(|| format!("could not create {}", log_path.display()))?;
    let errors = log.try_clone()?;
    detached_switch(locations, handover)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors)
        .spawn()
        .context("could not start the switch outside the app")
}

fn detached_switch(locations: &Locations, handover: &Handover) -> Command {
    let mut command = system::detached(&locations.executable);
    command
        .args(handover.arguments())
        .args(["--service", locations.service.id()])
        .args(["--yes", "--detached"]);
    command
}

/// The process that started this one exits right away; from then on nothing connects this process
/// to the desktop app.
pub fn wait_until_detached(manager: &AccountManager) {
    let deadline = Instant::now() + DETACH_TIMEOUT;
    loop {
        match manager.started_by_desktop() {
            Ok(false) => return,
            Ok(true) if Instant::now() < deadline => thread::sleep(DETACH_POLL),
            Ok(true) => {
                eprintln!("Still attached to the app after {DETACH_TIMEOUT:?}; switching anyway.");
                return;
            }
            Err(error) => {
                eprintln!("Checking what started this switch failed: {error}; switching anyway.");
                return;
            }
        }
    }
}

/// A stand-in for `yeehaw` that prints its arguments, and `trouble` as an error.
#[cfg(all(test, unix))]
pub fn unix_echoing_program(folder: &std::path::Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let program = folder.join("yeehaw");
    std::fs::write(&program, "#!/bin/sh\necho \"got $*\"\necho trouble >&2\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    program
}

#[cfg(test)]
mod tests {
    use super::*;
    use yeehaw_core::{
        Environment, Service,
        accounts::{AccountRequest, DisplayName, Registry},
    };

    fn account(name: &str) -> Account {
        let request = AccountRequest::named(DisplayName::parse(name).unwrap());
        Registry::new(request).active().clone()
    }

    fn locations_in(folder: &std::path::Path, executable: std::path::PathBuf) -> Locations {
        let environment = Environment {
            home: folder.to_owned(),
            ..Environment::default()
        };
        let locations = Locations::native(Service::ChatGpt, &environment, executable).unwrap();
        std::fs::create_dir_all(&locations.yeehaw_dir).unwrap();
        locations
    }

    #[test]
    fn the_handed_over_switch_keeps_its_service() {
        let folder = tempfile::tempdir().unwrap();
        let locations = locations_in(folder.path(), folder.path().join("yeehaw"));
        let target = account("work");
        let arguments_with = |chat| {
            let handover = Handover {
                target: &target,
                chat,
            };
            let command = detached_switch(&locations, &handover);
            let words: Vec<_> = command
                .get_args()
                .map(|word| word.to_str().unwrap())
                .collect();
            words.join(" ")
        };
        let options = "--service chatgpt --yes --detached";
        assert!(arguments_with(None).ends_with(&format!("switch work {options}")));
        let chat = "5cf255c5-b3e4-4c0f-b9e2-61464d45338c";
        assert!(
            arguments_with(Some(chat.parse().unwrap()))
                .ends_with(&format!("send {chat} work {options}"))
        );
    }

    #[test]
    fn a_handed_over_switch_writes_to_the_log() {
        const PATIENCE: Duration = Duration::from_secs(10);
        const LAST_LINE: &str = "trouble";

        let folder = tempfile::tempdir().unwrap();
        let locations = locations_in(folder.path(), system::echoing_program(folder.path()));
        std::fs::write(locations.switch_log(), "an older switch").unwrap();

        let handover = Handover {
            target: &account("ata"),
            chat: None,
        };
        let mut child = spawn_child(&locations, &handover).unwrap();
        assert!(child.wait().unwrap().success());

        // On Linux the process that was started ends before the one it leaves behind.
        let deadline = Instant::now() + PATIENCE;
        let written = loop {
            let written = std::fs::read_to_string(locations.switch_log()).unwrap();
            if written.trim_end().ends_with(LAST_LINE) || Instant::now() >= deadline {
                break written;
            }
            thread::sleep(DETACH_POLL);
        };
        let lines: Vec<&str> = written.lines().map(str::trim).collect();
        assert_eq!(
            lines,
            [
                "got switch ata --service chatgpt --yes --detached",
                LAST_LINE
            ]
        );
    }
}

//! Quitting Claude Desktop ends every process it started, including a `yeehaw` run from its
//! Code tab. Such a switch is handed to a copy of `yeehaw` that no longer belongs to Claude.

#[cfg(not(windows))]
#[path = "handoff/macos.rs"]
mod system;
#[cfg(windows)]
#[path = "handoff/windows.rs"]
mod system;

pub use system::{notify, wait_until_detached};

use anyhow::{Context, Result};
use std::{
    fs::File,
    path::Path,
    process::{Child, Command, Stdio},
};
use yeehaw_core::{Locations, accounts::Account};

/// Starts `yeehaw switch <account> --yes --detached` on its own, writing to the switch log.
/// Confirmation questions must be answered before this point.
pub fn spawn_switch(locations: &Locations, target: &Account) -> Result<()> {
    spawn(
        &locations.executable,
        target.command.as_str(),
        &locations.switch_log(),
    )
    .map(drop)
}

fn spawn(executable: &Path, account: &str, log_path: &Path) -> Result<Child> {
    let log = File::create(log_path)
        .with_context(|| format!("could not create {}", log_path.display()))?;
    let errors = log.try_clone()?;
    let mut command = Command::new(executable);
    command
        .args(["switch", account, "--yes", "--detached"])
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors);
    system::detach(&mut command);
    command
        .spawn()
        .context("could not start the switch outside Claude")
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_handed_over_switch_writes_to_the_log() {
        let folder = tempfile::tempdir().unwrap();
        let executable = folder.path().join("yeehaw.cmd");
        fs::write(&executable, "@echo got %*\r\n@echo trouble 1>&2\r\n").unwrap();
        let log = folder.path().join("last-switch.log");
        fs::write(&log, "an older switch").unwrap();

        let status = spawn(&executable, "ata", &log).unwrap().wait().unwrap();

        assert!(status.success());
        let written = fs::read_to_string(&log).unwrap();
        let lines: Vec<&str> = written.lines().map(str::trim).collect();
        assert_eq!(lines, ["got switch ata --yes --detached", "trouble"]);
    }
}

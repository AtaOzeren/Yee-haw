//! Quitting Claude Desktop ends every process it started, including a `yeehaw` run from its
//! Code tab. Such a switch is handed to a copy of `yeehaw` that no longer belongs to Claude.

use anyhow::{Context, Result};
use std::{
    fs::File,
    os::unix::process::{CommandExt, parent_id},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use yeehaw_core::{Locations, accounts::Account};

const LAUNCHD_PID: u32 = 1;
const DETACH_TIMEOUT: Duration = Duration::from_secs(5);
const DETACH_POLL: Duration = Duration::from_millis(10);

/// Starts `yeehaw switch <account> --yes --detached` in its own process group, writing to the
/// switch log. Confirmation questions must be answered before this point.
pub fn spawn_switch(locations: &Locations, target: &Account) -> Result<()> {
    let log_path = locations.switch_log();
    let log = File::create(&log_path)
        .with_context(|| format!("could not create {}", log_path.display()))?;
    let errors = log.try_clone()?;
    Command::new(&locations.executable)
        .args(["switch", target.command.as_str(), "--yes", "--detached"])
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors)
        .process_group(0)
        .spawn()
        .context("could not start the switch outside Claude")?;
    Ok(())
}

/// The process that started this one exits right away; once launchd has adopted this process,
/// Claude Desktop is no longer among its ancestors.
pub fn wait_until_detached() {
    let deadline = Instant::now() + DETACH_TIMEOUT;
    while parent_id() != LAUNCHD_PID {
        if Instant::now() >= deadline {
            eprintln!(
                "Still attached to the starting process after {DETACH_TIMEOUT:?}; switching anyway."
            );
            return;
        }
        thread::sleep(DETACH_POLL);
    }
}

/// Nobody watches a detached switch's terminal, so the result becomes a notification. A failure
/// to show it is written to the switch log.
pub fn notify(message: &str) {
    let script = format!(
        "display notification {} with title \"Yee-haw\"",
        applescript_string(message)
    );
    match Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("Showing the notification failed ({status})."),
        Err(error) => eprintln!("Showing the notification failed: {error}"),
    }
}

fn applescript_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applescript_strings_escape_quotes_and_backslashes() {
        assert_eq!(applescript_string(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    }
}

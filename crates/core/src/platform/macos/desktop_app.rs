use super::{
    processes::{ClaudeProcesses, ProcessTable},
    tool_failure,
};
use crate::{Error, Result, platform::DesktopApp};
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

const BUNDLE_ID: &str = "com.anthropic.claudefordesktop";
const QUIT_TIMEOUT: Duration = Duration::from_secs(30);
/// Claude quits in well under a second; checking often keeps the wait close to that.
const QUIT_POLL: Duration = Duration::from_millis(50);

pub(super) struct ClaudeDesktop {
    processes: ClaudeProcesses,
}

impl ClaudeDesktop {
    pub fn new(processes: ClaudeProcesses) -> Self {
        Self { processes }
    }

    fn is_running(&self) -> Result<bool> {
        Ok(!self
            .processes
            .desktop_pids(&ProcessTable::capture()?)
            .is_empty())
    }
}

impl DesktopApp for ClaudeDesktop {
    fn quit(&self) -> Result<()> {
        // Asking an app that is not running to quit would start it first.
        if !self.is_running()? {
            return Ok(());
        }
        let output = Command::new("/usr/bin/osascript")
            .args(["-e", &format!("quit app id \"{BUNDLE_ID}\"")])
            .output()
            .map_err(Error::io("asking Claude Desktop to quit"))?;
        if !output.status.success() {
            return Err(tool_failure("osascript", &output));
        }
        let deadline = Instant::now() + QUIT_TIMEOUT;
        while self.is_running()? {
            if Instant::now() >= deadline {
                return Err(Error::QuitTimeout(QUIT_TIMEOUT.as_secs()));
            }
            thread::sleep(QUIT_POLL);
        }
        Ok(())
    }

    fn launch(&self) -> Result<()> {
        let output = Command::new("/usr/bin/open")
            .args(["-b", BUNDLE_ID])
            .output()
            .map_err(Error::io("starting Claude Desktop"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(tool_failure("open", &output))
        }
    }
}

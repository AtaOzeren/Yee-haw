use super::{
    install::DesktopProgram,
    processes::{ClaudeProcesses, ProcessTable},
};
use crate::{Error, Result, platform::DesktopApp};
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

/// The app inside Claude's package.
const PACKAGE_APP: &str = "Claude";
const QUIT_TIMEOUT: Duration = Duration::from_secs(30);
const START_TIMEOUT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(50);
/// Windows' answers when an app did not follow the request to quit.
const NOT_SHUT_DOWN: [i32; 2] = [350, 351];

pub(super) struct ClaudeDesktop {
    program: DesktopProgram,
    processes: ClaudeProcesses,
}

impl ClaudeDesktop {
    pub fn new(program: DesktopProgram, processes: ClaudeProcesses) -> Self {
        Self { program, processes }
    }

    fn is_running(&self) -> Result<bool> {
        Ok(self.processes.is_desktop_running(&ProcessTable::capture()?))
    }

    fn start(&self) -> std::io::Result<()> {
        match &self.program {
            // Explorer starts packages. What it returns says nothing about the app.
            DesktopProgram::Package(package) => Command::new("explorer.exe")
                .arg(format!(
                    r"shell:AppsFolder\{}!{PACKAGE_APP}",
                    package.family()
                ))
                .spawn(),
            DesktopProgram::Folder(folder) => Command::new(folder.join("claude.exe")).spawn(),
        }
        .map(drop)
    }
}

impl DesktopApp for ClaudeDesktop {
    fn quit(&self) -> Result<()> {
        let deadline = Instant::now() + QUIT_TIMEOUT;
        let table = ProcessTable::capture()?;
        for pid in self.processes.main_pids(&table) {
            if let Err(error) = yeehaw_win32::ask_to_quit(pid)
                && self.is_running()?
            {
                return Err(match error.raw_os_error() {
                    Some(code) if NOT_SHUT_DOWN.contains(&code) => {
                        Error::QuitTimeout(QUIT_TIMEOUT.as_secs())
                    }
                    _ => Error::io("asking Claude Desktop to quit")(error),
                });
            }
        }
        while self.is_running()? {
            if Instant::now() >= deadline {
                return Err(Error::QuitTimeout(QUIT_TIMEOUT.as_secs()));
            }
            thread::sleep(POLL);
        }
        Ok(())
    }

    fn launch(&self) -> Result<()> {
        self.start().map_err(Error::io("starting Claude Desktop"))?;
        let deadline = Instant::now() + START_TIMEOUT;
        while self
            .processes
            .main_pids(&ProcessTable::capture()?)
            .is_empty()
        {
            if Instant::now() >= deadline {
                return Err(Error::Inconsistent(format!(
                    "Claude Desktop did not start within {} seconds",
                    START_TIMEOUT.as_secs()
                )));
            }
            thread::sleep(POLL);
        }
        Ok(())
    }
}

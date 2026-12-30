use super::{install::DesktopProgram, processes::ServiceProcesses};
use crate::{
    Error, Result,
    platform::{DesktopApp, process_table::ProcessTable},
};
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

const QUIT_TIMEOUT: Duration = Duration::from_secs(30);
const START_TIMEOUT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(50);
/// Windows' answers when an app did not follow the request to quit.
const NOT_SHUT_DOWN: [i32; 2] = [350, 351];

pub(super) struct WindowsApp {
    program: DesktopProgram,
    processes: ServiceProcesses,
}

impl WindowsApp {
    pub fn new(program: DesktopProgram, processes: ServiceProcesses) -> Self {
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
                    r"shell:AppsFolder\{}!{}",
                    package.family(),
                    package.app
                ))
                .spawn(),
            DesktopProgram::Folder(folder) => Command::new(folder.join("claude.exe")).spawn(),
        }
        .map(drop)
    }

    fn quit_timeout(&self) -> Error {
        Error::QuitTimeout {
            service: self.processes.service(),
            seconds: QUIT_TIMEOUT.as_secs(),
        }
    }
}

impl DesktopApp for WindowsApp {
    fn quit(&self) -> Result<()> {
        let deadline = Instant::now() + QUIT_TIMEOUT;
        let table = ProcessTable::capture()?;
        for pid in self.processes.main_pids(&table) {
            if let Err(error) = yeehaw_win32::ask_to_quit(pid)
                && self.is_running()?
            {
                return Err(match error.raw_os_error() {
                    Some(code) if NOT_SHUT_DOWN.contains(&code) => self.quit_timeout(),
                    _ => {
                        let app = self.processes.service().desktop_app();
                        Error::io(format!("asking {app} to quit"))(error)
                    }
                });
            }
        }
        while self.is_running()? {
            if Instant::now() >= deadline {
                return Err(self.quit_timeout());
            }
            thread::sleep(POLL);
        }
        Ok(())
    }

    fn launch(&self) -> Result<()> {
        let app = self.processes.service().desktop_app();
        self.start().map_err(Error::io(format!("starting {app}")))?;
        let deadline = Instant::now() + START_TIMEOUT;
        while self
            .processes
            .main_pids(&ProcessTable::capture()?)
            .is_empty()
        {
            if Instant::now() >= deadline {
                return Err(Error::Inconsistent(format!(
                    "{app} did not start within {} seconds",
                    START_TIMEOUT.as_secs()
                )));
            }
            thread::sleep(POLL);
        }
        Ok(())
    }
}

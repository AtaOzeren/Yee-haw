use super::{
    DesktopProgram,
    processes::{ProcessTable, ServiceProcesses},
    tool_failure,
};
use crate::{Error, Result, platform::DesktopApp};
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

const QUIT_TIMEOUT: Duration = Duration::from_secs(30);
/// The apps quit in well under a second; checking often keeps the wait close to that.
const QUIT_POLL: Duration = Duration::from_millis(50);
/// An update that waited for the app to quit is installed right then.
const UPDATE_PATIENCE: Duration = Duration::from_secs(60);

pub(super) struct MacApp {
    program: DesktopProgram,
    processes: ServiceProcesses,
}

impl MacApp {
    pub fn new(program: DesktopProgram, processes: ServiceProcesses) -> Self {
        Self { program, processes }
    }

    fn is_running(&self) -> Result<bool> {
        Ok(!self
            .processes
            .desktop_pids(&ProcessTable::capture()?)
            .is_empty())
    }

    /// Starting the app while its updater replaces it could start half of each version. While the
    /// app runs, the updater only waits for it to quit.
    fn wait_for_updater(&self) -> Result<()> {
        let deadline = Instant::now() + UPDATE_PATIENCE;
        loop {
            let table = ProcessTable::capture()?;
            let is_replacing_the_app = self.processes.is_updating(&table)
                && self.processes.desktop_pids(&table).is_empty();
            if !is_replacing_the_app || Instant::now() >= deadline {
                return Ok(());
            }
            thread::sleep(QUIT_POLL);
        }
    }

    /// Naming the app keeps another one that claims the same links out of it.
    fn open(&self, link: Option<&str>) -> Result<()> {
        self.wait_for_updater()?;
        let app = self.processes.service().desktop_app();
        let output = Command::new("/usr/bin/open")
            .args(["-b", self.program.bundle_id])
            .args(link)
            .output()
            .map_err(Error::io(format!("starting {app}")))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(tool_failure("open", &output))
        }
    }
}

impl DesktopApp for MacApp {
    fn quit(&self) -> Result<()> {
        // Asking an app that is not running to quit would start it first.
        if !self.is_running()? {
            return Ok(());
        }
        let app = self.processes.service().desktop_app();
        let output = Command::new("/usr/bin/osascript")
            .args(["-e", &format!("quit app id \"{}\"", self.program.bundle_id)])
            .output()
            .map_err(Error::io(format!("asking {app} to quit")))?;
        if !output.status.success() {
            return Err(tool_failure("osascript", &output));
        }
        let deadline = Instant::now() + QUIT_TIMEOUT;
        while self.is_running()? {
            if Instant::now() >= deadline {
                return Err(Error::QuitTimeout {
                    service: self.processes.service(),
                    seconds: QUIT_TIMEOUT.as_secs(),
                });
            }
            thread::sleep(QUIT_POLL);
        }
        Ok(())
    }

    fn launch(&self) -> Result<()> {
        self.open(None)
    }

    fn can_open_links(&self) -> bool {
        true
    }

    fn open_link(&self, link: &str) -> Result<()> {
        self.open(Some(link))
    }
}

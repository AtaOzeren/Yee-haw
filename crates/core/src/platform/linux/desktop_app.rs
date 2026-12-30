use super::{DesktopProgram, processes::ServiceProcesses, system_command::system_command};
use crate::{
    Error, Result,
    platform::{DesktopApp, process_table::ProcessTable},
};
use rustix::process::{Pid, Signal, kill_process};
use std::{
    path::PathBuf,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

const QUIT_TIMEOUT: Duration = Duration::from_secs(30);
const START_TIMEOUT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(50);

pub(super) struct LinuxApp {
    program: DesktopProgram,
    processes: ServiceProcesses,
}

impl LinuxApp {
    pub fn new(program: DesktopProgram, processes: ServiceProcesses) -> Self {
        Self { program, processes }
    }

    fn is_running(&self) -> Result<bool> {
        Ok(self.processes.is_desktop_running(&ProcessTable::capture()?))
    }
}

impl DesktopApp for LinuxApp {
    /// The apps take the signal as a request and save their data before they end.
    fn quit(&self) -> Result<()> {
        let service = self.processes.service();
        for pid in self.processes.main_pids(&ProcessTable::capture()?) {
            let asked = i32::try_from(pid)
                .ok()
                .and_then(Pid::from_raw)
                .map_or(Ok(()), |pid| kill_process(pid, Signal::TERM));
            match asked {
                Ok(()) | Err(rustix::io::Errno::SRCH) => {}
                Err(error) => {
                    let app = service.desktop_app();
                    return Err(Error::io(format!("asking {app} to quit"))(error.into()));
                }
            }
        }
        let deadline = Instant::now() + QUIT_TIMEOUT;
        while self.is_running()? {
            if Instant::now() >= deadline {
                return Err(Error::QuitTimeout {
                    service,
                    seconds: QUIT_TIMEOUT.as_secs(),
                });
            }
            thread::sleep(POLL);
        }
        Ok(())
    }

    /// In a session of its own, so that the app outlives the terminal or the app this runs in, and
    /// in the home folder: Yee-haw's own can be inside an AppImage, which would stay in use.
    fn launch(&self) -> Result<()> {
        let app = self.processes.service().desktop_app();
        let status = system_command("setsid")
            .arg("--fork")
            .arg(&self.program.command)
            .current_dir(std::env::home_dir().unwrap_or_else(|| PathBuf::from("/")))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(Error::io(format!("starting {app}")))?;
        if !status.success() {
            return Err(Error::Tool {
                tool: "setsid".to_owned(),
                message: format!("starting {app} ended with {status}"),
            });
        }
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

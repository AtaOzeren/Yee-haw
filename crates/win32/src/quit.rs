use std::io;
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, FILETIME, WIN32_ERROR},
        System::{
            RestartManager::{
                CCH_RM_SESSION_KEY, RM_UNIQUE_PROCESS, RmEndSession, RmRegisterResources,
                RmShutdown, RmStartSession,
            },
            Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    },
    core::PWSTR,
};

/// Asks a process to quit the way an installer does: Windows tells its windows that the app
/// should close, and the process ends by itself. Nothing is forced. Returns once the process has
/// ended or Windows has given up waiting for it.
///
/// Name an app's main process only. Windows turns the whole request down if it also covers a
/// process without a window.
pub fn ask_to_quit(pid: u32) -> io::Result<()> {
    let process = RM_UNIQUE_PROCESS {
        dwProcessId: pid,
        ProcessStartTime: start_time(pid)?,
    };
    let session = Session::start()?;
    // SAFETY: the session is open, and the list outlives the call.
    check(unsafe { RmRegisterResources(session.0, None, Some(&[process]), None) })?;
    // SAFETY: the session is open; no callback is passed.
    check(unsafe { RmShutdown(session.0, 0, None) })
}

struct Session(u32);

impl Session {
    fn start() -> io::Result<Self> {
        let mut handle = 0;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        // SAFETY: `key` has room for the session key and its terminator.
        check(unsafe { RmStartSession(&raw mut handle, None, PWSTR(key.as_mut_ptr())) })?;
        Ok(Self(handle))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the session was opened by `start` and is closed only here. There is nothing to
        // do about a failure: Windows closes the session with the process.
        let _ = unsafe { RmEndSession(self.0) };
    }
}

/// Windows reuses process numbers; the start time says which process is meant.
fn start_time(pid: u32) -> io::Result<FILETIME> {
    let mut started = FILETIME::default();
    let mut unused = [FILETIME::default(); 3];
    let [exited, kernel, user] = &mut unused;
    // SAFETY: the handle is used only while it is open and closed exactly once; every time
    // points to a live FILETIME.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?;
        let times = GetProcessTimes(process, &raw mut started, exited, kernel, user);
        CloseHandle(process)?;
        times?;
    }
    Ok(started)
}

fn check(code: WIN32_ERROR) -> io::Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code.0.cast_signed()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever still holds a handle keeps the number of an ended process valid; here that is
    /// `child`, elsewhere it can be a virus scanner. There is nothing left to ask then.
    #[test]
    fn a_process_that_has_ended_needs_no_asking() {
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "exit"])
            .spawn()
            .unwrap();
        child.wait().unwrap();
        ask_to_quit(child.id()).unwrap();
    }

    #[test]
    fn a_process_that_does_not_exist_is_an_error() {
        assert!(ask_to_quit(u32::MAX).is_err());
    }
}

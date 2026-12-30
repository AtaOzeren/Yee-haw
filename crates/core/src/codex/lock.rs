use crate::{Error, Result, fs_util};
use std::{
    fs::{File, OpenOptions, TryLockError},
    path::Path,
    thread,
    time::{Duration, Instant},
};

/// Codex takes these two, in this order, around every change of its login.
const LOCK_FILES: [&str; 2] = ["auth.lock", "auth.json.lock"];
const LOCK_WAIT: Duration = Duration::from_secs(5);
const LOCK_POLL: Duration = Duration::from_millis(10);

/// Keeps every `codex` from changing the login while Yee-haw does.
pub(super) struct LoginLock {
    files: Vec<File>,
}

impl Drop for LoginLock {
    /// For the same reason as with Yee-haw's own lock, closing the files is not enough.
    fn drop(&mut self) {
        for file in self.files.iter().rev() {
            let _ = file.unlock();
        }
    }
}

impl LoginLock {
    /// `login_file` is the file itself, with links followed: the second lock is next to it.
    pub fn acquire(codex_home: &Path, login_file: &Path) -> Result<Self> {
        Self::acquire_within(LOCK_WAIT, codex_home, login_file)
    }

    fn acquire_within(patience: Duration, codex_home: &Path, login_file: &Path) -> Result<Self> {
        let deadline = Instant::now() + patience;
        let [writer, commit] = LOCK_FILES;
        let paths = [codex_home.join(writer), login_file.with_file_name(commit)];
        let files = paths
            .iter()
            .map(|path| lock(path, deadline))
            .collect::<Result<_>>()?;
        Ok(Self { files })
    }
}

fn lock(path: &Path, deadline: Instant) -> Result<File> {
    if let Some(folder) = path.parent() {
        fs_util::create_private_dir(folder)?;
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(path).map_err(Error::io_at("opening", path))?;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => thread::sleep(LOCK_POLL),
            Err(TryLockError::WouldBlock) => {
                return Err(Error::Inconsistent(
                    "Codex is busy saving its login; try again in a moment".to_owned(),
                ));
            }
            Err(TryLockError::Error(error)) => return Err(Error::io_at("locking", path)(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_PATIENCE: Duration = Duration::ZERO;

    #[test]
    fn codex_holding_either_lock_is_waited_for() {
        for name in LOCK_FILES {
            let home = tempfile::tempdir().unwrap();
            let login = home.path().join("auth.json");
            let held = File::create(home.path().join(name)).unwrap();
            held.lock().unwrap();

            let refused = LoginLock::acquire_within(NO_PATIENCE, home.path(), &login);
            assert!(matches!(refused, Err(Error::Inconsistent(_))), "{name}");

            held.unlock().unwrap();
            LoginLock::acquire_within(NO_PATIENCE, home.path(), &login).unwrap();
        }
    }

    #[test]
    fn the_locks_are_let_go_again() {
        let home = tempfile::tempdir().unwrap();
        let login = home.path().join("auth.json");
        drop(LoginLock::acquire_within(NO_PATIENCE, home.path(), &login).unwrap());
        LoginLock::acquire_within(NO_PATIENCE, home.path(), &login).unwrap();
    }
}

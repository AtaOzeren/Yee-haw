use crate::{Error, Result, fs_util};
use std::{
    fs::{File, OpenOptions, TryLockError},
    path::Path,
};

/// Held while accounts change, so the menu bar app and the CLI never switch at the same time.
/// The operating system releases it when the process ends, even after a crash.
pub(crate) struct SwitchLock {
    file: File,
}

impl Drop for SwitchLock {
    /// Closing the file is not enough: a program that another thread starts at this moment holds a
    /// copy of it for an instant, and with it the lock. After a failure closing still does it.
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

impl SwitchLock {
    pub fn acquire(path: &Path) -> Result<Self> {
        if let Some(folder) = path.parent() {
            fs_util::create_private_dir(folder)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(path)
            .map_err(Error::io_at("opening", path))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { file }),
            Err(TryLockError::WouldBlock) => Err(Error::Busy),
            Err(TryLockError::Error(error)) => Err(Error::io_at("locking", path)(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_of_the_file_does_not_keep_the_lock() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("switch.lock");
        let lock = SwitchLock::acquire(&path).unwrap();
        let _copy = lock.file.try_clone().unwrap();
        drop(lock);
        assert!(SwitchLock::acquire(&path).is_ok());
    }

    #[test]
    fn second_holder_is_refused_until_the_first_lets_go() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Yee-haw/switch.lock");

        let first = SwitchLock::acquire(&path).unwrap();
        assert!(matches!(SwitchLock::acquire(&path), Err(Error::Busy)));
        drop(first);
        assert!(SwitchLock::acquire(&path).is_ok());
    }
}

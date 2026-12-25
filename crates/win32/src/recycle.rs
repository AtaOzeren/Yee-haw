mod sink;

use sink::OnlyRecycle;
use std::{io, path::Path, thread};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        },
        UI::Shell::{
            FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation,
            IFileOperationProgressSink, IShellItem, SHCreateItemFromParsingName,
        },
    },
    core::{HSTRING, Result},
};

/// Moves a file or folder to the Recycle Bin without showing anything. Where Windows would
/// delete it for good instead, for example on a disk without a Recycle Bin, this fails and
/// leaves it in place.
pub fn move_to_recycle_bin(path: &Path) -> io::Result<()> {
    // The shell needs a thread set up its way; the caller's may be set up differently already.
    thread::scope(|scope| scope.spawn(|| recycle(path)).join()).unwrap_or_else(|_| {
        Err(io::Error::other(
            "the Recycle Bin request stopped unexpectedly",
        ))
    })
}

fn recycle(path: &Path) -> io::Result<()> {
    let _apartment = Apartment::enter()?;
    // SAFETY: COM is ready on this thread until `_apartment` is dropped, after every object here.
    let aborted = unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        operation.SetOperationFlags(FOF_NO_UI | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let only_recycle: IFileOperationProgressSink = OnlyRecycle.into();
        operation.DeleteItem(&item, &only_recycle)?;
        operation.PerformOperations()?;
        operation.GetAnyOperationsAborted()?.as_bool()
    };
    if aborted || path.symlink_metadata().is_ok() {
        return Err(io::Error::other("the Recycle Bin did not take it"));
    }
    Ok(())
}

struct Apartment;

impl Apartment {
    fn enter() -> Result<Self> {
        // SAFETY: called on a thread of our own; undone once, on the same thread, by `drop`.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: matches the successful CoInitializeEx in `enter`.
        unsafe { CoUninitialize() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_missing_folder_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        assert!(move_to_recycle_bin(&folder.path().join("missing")).is_err());
    }

    /// Leaves a folder in the user's Recycle Bin, so it only runs when asked for:
    /// `cargo test -p yeehaw-win32 -- --ignored`.
    #[test]
    #[ignore = "puts a folder in the real Recycle Bin"]
    fn a_folder_with_very_long_paths_leaves_its_place() {
        let root = tempfile::tempdir().unwrap();
        let account = root.path().join("yeehaw-recycle-test");
        let deep = (0..5).fold(account.clone(), |path, _| path.join("d".repeat(60)));
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("file.txt"), "deep").unwrap();
        fs::write(account.join("file.txt"), "shallow").unwrap();

        move_to_recycle_bin(&account).unwrap();

        assert!(!account.exists());
    }
}

use std::{io, path::Path};
use windows::{
    Win32::Security::{
        DACL_SECURITY_INFORMATION, GetFileSecurityW, PSECURITY_DESCRIPTOR, SetFileSecurityW,
    },
    core::HSTRING,
};

/// Gives `to` exactly the access list of `from`, inherited entries included. What is created in
/// `to` afterwards inherits from it.
pub fn copy_permissions(from: &Path, to: &Path) -> io::Result<()> {
    let from = HSTRING::from(from);
    let mut size = 0;
    // SAFETY: without a buffer the call only reports the size it needs.
    let _ = unsafe { GetFileSecurityW(&from, DACL_SECURITY_INFORMATION.0, None, 0, &raw mut size) };
    if size == 0 {
        return Err(io::Error::last_os_error());
    }
    // Counted in u64 so the descriptor is aligned.
    let mut buffer = vec![0u64; (size as usize).div_ceil(size_of::<u64>())];
    let descriptor = PSECURITY_DESCRIPTOR(buffer.as_mut_ptr().cast());
    // SAFETY: `descriptor` points to `size` writable bytes, which outlive both calls.
    unsafe {
        GetFileSecurityW(
            &from,
            DACL_SECURITY_INFORMATION.0,
            Some(descriptor),
            size,
            &raw mut size,
        )
        .ok()?;
        SetFileSecurityW(&HSTRING::from(to), DACL_SECURITY_INFORMATION, descriptor).ok()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    /// "Internet client", one of the package permissions of the kind Claude's folder carries.
    const CAPABILITY: &str = "S-1-15-3-1";

    fn access_list(path: &Path) -> String {
        let output = Command::new("icacls").arg(path).output().unwrap();
        // The first line starts with the path, which differs between folders.
        String::from_utf8_lossy(&output.stdout).replace(&path.display().to_string(), "")
    }

    #[test]
    fn a_folder_gets_the_same_access_list() {
        let folder = tempfile::tempdir().unwrap();
        let (from, to) = (folder.path().join("from"), folder.path().join("to"));
        fs::create_dir(&from).unwrap();
        fs::create_dir(&to).unwrap();
        let granted = Command::new("icacls")
            .arg(&from)
            .args(["/grant", &format!("*{CAPABILITY}:(OI)(CI)F")])
            .output()
            .unwrap();
        assert!(granted.status.success());
        let words = |path: &Path| -> Vec<String> {
            access_list(path)
                .split_whitespace()
                .map(str::to_owned)
                .collect()
        };
        assert_ne!(words(&from), words(&to));

        copy_permissions(&from, &to).unwrap();

        assert_eq!(words(&from), words(&to));
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        assert!(copy_permissions(&folder.path().join("missing"), folder.path()).is_err());
    }
}

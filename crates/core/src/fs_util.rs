//! File operations that never leave a half-written file or a world-readable secret.

use crate::{Error, Result};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};

const PRIVATE_FILE_MODE: u32 = 0o600;
const PRIVATE_DIR_MODE: u32 = 0o700;

/// Writes through a temporary sibling and a rename, so readers see the old file or the new one.
pub(crate) fn write_atomically(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or(Path::new("."));
    let file_name = path.file_name().map_or_else(
        || "file".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let temporary = parent.join(format!(".{file_name}.yeehaw-{}", std::process::id()));

    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(PRIVATE_FILE_MODE);

    let written = options
        .open(&temporary)
        .and_then(|mut file| {
            file.write_all(contents)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path));
    if let Err(error) = written {
        // The temporary file is ours and incomplete; the real file was never touched.
        let _ = fs::remove_file(&temporary);
        return Err(Error::io_at("writing", path)(error));
    }
    Ok(())
}

pub(crate) fn create_private_dir(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(PRIVATE_DIR_MODE);
    builder
        .create(path)
        .map_err(Error::io_at("creating folder", path))
}

pub(crate) fn rename(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to).map_err(Error::io(format!(
        "moving {} to {}",
        from.display(),
        to.display()
    )))
}

/// Missing files read as `None`; every other failure is an error.
pub(crate) fn read_optional(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io_at("reading", path)(error)),
    }
}

pub(crate) fn remove_file_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(Error::io_at("removing", path)(error))
        }
        _ => Ok(()),
    }
}

pub(crate) fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Renames are only atomic and instant inside one volume.
#[cfg(unix)]
pub(crate) fn same_volume(first: &Path, second: &Path) -> Result<bool> {
    let device = |path: &Path| {
        fs::metadata(path)
            .map(|metadata| metadata.dev())
            .map_err(Error::io_at("reading", path))
    };
    Ok(device(first)? == device(second)?)
}

/// Moves `path` to `preferred`, or to `preferred 2`, `preferred 3`, … if that name is taken, the
/// way Finder names items in the Trash.
pub(crate) fn move_to_free_name(path: &Path, preferred: &Path) -> Result<PathBuf> {
    let mut destination = preferred.to_path_buf();
    let mut attempt = 2;
    while exists(&destination) {
        let mut name = preferred.as_os_str().to_owned();
        name.push(format!(" {attempt}"));
        destination = PathBuf::from(name);
        attempt += 1;
    }
    if let Some(folder) = destination.parent() {
        fs::create_dir_all(folder).map_err(Error::io_at("creating folder", folder))?;
    }
    rename(path, &destination)?;
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_content_and_leaves_no_temporary_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        fs::write(&path, "old").unwrap();

        write_atomically(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_creates_private_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("secret.json");

        write_atomically(&path, b"{}").unwrap();

        let mode = fs::metadata(&path).unwrap().mode() & 0o777;
        assert_eq!(mode, PRIVATE_FILE_MODE);
    }

    #[test]
    fn read_optional_returns_none_for_missing_file() {
        let folder = tempfile::tempdir().unwrap();
        assert!(
            read_optional(&folder.path().join("missing"))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn move_to_free_name_avoids_clashes() {
        let folder = tempfile::tempdir().unwrap();
        let trash = folder.path().join("Trash");
        fs::create_dir_all(trash.join("Yee-haw ata")).unwrap();
        let item = folder.path().join("account");
        fs::create_dir(&item).unwrap();

        let destination = move_to_free_name(&item, &trash.join("Yee-haw ata")).unwrap();

        assert_eq!(destination, trash.join("Yee-haw ata 2"));
        assert!(!item.exists());
    }
}

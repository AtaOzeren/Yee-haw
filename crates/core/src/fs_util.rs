//! File operations that never leave a half-written file or a world-readable secret.

use crate::{Error, Result};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};

#[cfg(unix)]
const PRIVATE_FILE_MODE: u32 = 0o600;
#[cfg(unix)]
const PRIVATE_DIR_MODE: u32 = 0o700;

/// How long another program may keep a file open before a rename gives up.
#[cfg(windows)]
const RENAME_PATIENCE: std::time::Duration = std::time::Duration::from_secs(3);
#[cfg(windows)]
const RENAME_POLL: std::time::Duration = std::time::Duration::from_millis(25);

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
        .and_then(|()| rename_patiently(&temporary, path));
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
    rename_patiently(from, to).map_err(Error::io(format!(
        "moving {} to {}",
        from.display(),
        to.display()
    )))
}

#[cfg(not(windows))]
fn rename_patiently(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::rename(from, to)
}

/// Windows refuses to rename what another program has open, or a folder with such a file in it.
/// Virus scanners and the search index do that for a moment at a time.
#[cfg(windows)]
fn rename_patiently(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::io::ErrorKind::{PermissionDenied, ResourceBusy};
    const SHARING_VIOLATION: i32 = 32;

    let deadline = std::time::Instant::now() + RENAME_PATIENCE;
    loop {
        match fs::rename(from, to) {
            Err(error)
                if (matches!(error.kind(), PermissionDenied | ResourceBusy)
                    || error.raw_os_error() == Some(SHARING_VIOLATION))
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(RENAME_POLL);
            }
            outcome => return outcome,
        }
    }
}

/// The path without links, as far as it exists yet: the same folder in every spelling, before and
/// after it is created.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    let existing = path
        .ancestors()
        .find_map(|ancestor| Some((ancestor, ancestor.canonicalize().ok()?)));
    let Some((ancestor, real)) = existing else {
        return path.to_path_buf();
    };
    #[cfg(windows)]
    let real = without_verbatim_prefix(real);
    match path.strip_prefix(ancestor) {
        Ok(rest) if !rest.as_os_str().is_empty() => real.join(rest),
        _ => real,
    }
}

/// Where a file really is when it can be a link, also one whose file does not exist (yet).
pub(crate) fn link_target(path: &Path) -> Result<PathBuf> {
    /// As many as Codex follows; more are a circle.
    const MAX_LINKS: usize = 40;

    let mut target = path.to_path_buf();
    for _ in 0..MAX_LINKS {
        if !fs::symlink_metadata(&target).is_ok_and(|metadata| metadata.is_symlink()) {
            return Ok(target);
        }
        let next = fs::read_link(&target).map_err(Error::io_at("following the link", &target))?;
        // An absolute path replaces the folder it is joined to.
        target = target.parent().unwrap_or(Path::new(".")).join(next);
    }
    Err(Error::Inconsistent(format!(
        "{} is a link that leads back to itself",
        path.display()
    )))
}

/// The file a link points to, or the path itself: replacing a link would cut it off its file. A
/// link whose file is gone is an error rather than something to overwrite.
pub(crate) fn follow_link(path: &Path) -> Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_symlink() => {
            fs::canonicalize(path).map_err(Error::io_at("following the link", path))
        }
        _ => Ok(path.to_path_buf()),
    }
}

/// `\\?\C:\folder`, as Rust spells resolved paths, as `C:\folder`, which every program accepts.
#[cfg(windows)]
pub(crate) fn without_verbatim_prefix(path: PathBuf) -> PathBuf {
    use std::path::{Component, Prefix};

    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return path;
    };
    let Prefix::VerbatimDisk(disk) = prefix.kind() else {
        return path;
    };
    let mut plain = PathBuf::from(format!(r"{}:\", char::from(disk)));
    plain.extend(path.components().skip(2));
    plain
}

/// Missing files read as `None`; every other failure is an error.
pub(crate) fn read_optional(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io_at("reading", path)(error)),
    }
}

/// What is in a folder; a missing folder is an empty one.
pub(crate) fn folder_entries(folder: &Path) -> Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(Error::io_at("reading folder", folder))?,
    };
    entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<_>>()
        .map_err(Error::io_at("reading folder", folder))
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

#[cfg(windows)]
pub(crate) fn same_volume(first: &Path, second: &Path) -> Result<bool> {
    let volume = |path: &Path| {
        winapi_util::Handle::from_path_any(path)
            .and_then(winapi_util::file::information)
            .map(|information| information.volume_serial_number())
            .map_err(Error::io_at("reading", path))
    };
    Ok(volume(first)? == volume(second)?)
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
    fn a_folder_resolves_the_same_before_and_after_it_is_made() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("not/there/yet");
        let before = resolved(&folder);
        fs::create_dir_all(&folder).unwrap();
        assert_eq!(resolved(&folder), before);
        assert_eq!(resolved(&folder.join("..").join("yet")), before);
    }

    #[cfg(unix)]
    #[test]
    fn links_are_followed_whether_their_file_exists_or_not() {
        use std::os::unix::fs::symlink;

        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| root.path().join(name);
        fs::create_dir(path("dotfiles")).unwrap();
        symlink("second", path("first")).unwrap();
        symlink("dotfiles/auth.json", path("second")).unwrap();
        assert_eq!(
            link_target(&path("first")).unwrap(),
            path("dotfiles/auth.json")
        );
        fs::write(path("dotfiles/auth.json"), "{}").unwrap();
        assert_eq!(
            link_target(&path("first")).unwrap(),
            path("dotfiles/auth.json")
        );
        assert_eq!(link_target(&path("plain")).unwrap(), path("plain"));

        symlink("circle", path("circle")).unwrap();
        assert!(link_target(&path("circle")).is_err());
    }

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
    fn folders_side_by_side_are_on_the_same_volume() {
        let folder = tempfile::tempdir().unwrap();
        let (first, second) = (folder.path().join("a"), folder.path().join("b"));
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        assert!(same_volume(&first, &second).unwrap());
        assert!(same_volume(&first, &folder.path().join("missing")).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn a_rename_waits_for_a_file_in_use() {
        let root = tempfile::tempdir().unwrap();
        let (from, to) = (root.path().join("from"), root.path().join("to"));
        fs::create_dir(&from).unwrap();
        let in_use = fs::File::create(from.join("open.txt")).unwrap();
        assert!(fs::rename(&from, &to).is_err());
        let program = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(in_use);
        });

        rename(&from, &to).unwrap();

        program.join().unwrap();
        assert!(to.join("open.txt").is_file());
    }

    #[cfg(windows)]
    #[test]
    fn a_rename_of_a_file_kept_in_use_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let (from, to) = (root.path().join("from"), root.path().join("to"));
        fs::create_dir(&from).unwrap();
        let _in_use = fs::File::create(from.join("open.txt")).unwrap();

        assert!(rename(&from, &to).is_err());

        assert!(from.join("open.txt").is_file());
        assert!(!to.exists());
    }

    #[cfg(windows)]
    #[test]
    fn resolved_paths_lose_their_prefix() {
        for (resolved, plain) in [
            (
                r"\\?\C:\Users\rider\yeehaw.exe",
                r"C:\Users\rider\yeehaw.exe",
            ),
            (r"C:\Users\rider\yeehaw.exe", r"C:\Users\rider\yeehaw.exe"),
            (
                r"\\?\UNC\server\share\yeehaw.exe",
                r"\\?\UNC\server\share\yeehaw.exe",
            ),
        ] {
            assert_eq!(
                without_verbatim_prefix(PathBuf::from(resolved)),
                Path::new(plain)
            );
        }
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

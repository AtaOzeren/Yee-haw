//! Account commands are links to the `yeehaw` binary, which reads the name it was started under.

use super::LinkState;
use crate::{Error, Result};
use std::{fs, path::Path};

const EXECUTABLE_NAME: &str = "yeehaw";

pub fn file_name(command: &str) -> String {
    command.to_owned()
}

/// Every name can be one here; on Windows it needs the right extension.
#[allow(clippy::unnecessary_wraps)]
pub fn command_in(file_name: &str) -> Option<&str> {
    Some(file_name)
}

pub fn state(path: &Path, executable: &Path) -> LinkState {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return LinkState::Missing;
    };
    if !metadata.is_symlink() {
        return LinkState::Foreign;
    }
    match fs::read_link(path) {
        Ok(target) if target == executable => LinkState::Current,
        Ok(target)
            if target
                .file_name()
                .is_some_and(|file| file == EXECUTABLE_NAME) =>
        {
            LinkState::Outdated
        }
        _ => LinkState::Foreign,
    }
}

pub fn create(path: &Path, executable: &Path) -> Result<()> {
    std::os::unix::fs::symlink(executable, path).map_err(Error::io_at("creating", path))
}

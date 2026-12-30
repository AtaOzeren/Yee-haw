//! Account commands are small batch files: links need extra rights on Windows, and a second name
//! for the binary would keep starting the old version after an update.

use super::{AccountCommand, LinkState};
use crate::{Error, Result, fs_util};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

const EXTENSION: &str = ".cmd";
/// The first line of every file Yee-haw writes; files without it are never touched.
const MARKER: &str = "@rem Made by Yee-haw. `yeehaw doctor` writes it again.";
/// Folders with the user's name in their path, narrowest first. Batch files are read in the
/// console's old character set, where a name such as `Işık` would come out wrong.
const USER_FOLDERS: [&str; 2] = ["LOCALAPPDATA", "USERPROFILE"];

pub fn file_name(command: &str) -> String {
    format!("{command}{EXTENSION}")
}

pub fn command_in(file_name: &str) -> Option<&str> {
    file_name.strip_suffix(EXTENSION)
}

pub fn state(path: &Path, executable: &Path) -> LinkState {
    let found = match fs::read(path) {
        Ok(found) => found,
        Err(error) if error.kind() == ErrorKind::NotFound => return LinkState::Missing,
        Err(_) => return LinkState::Foreign,
    };
    if !found.starts_with(MARKER.as_bytes()) {
        return LinkState::Foreign;
    }
    match contents(path, executable) {
        Ok(wanted) if wanted.as_bytes() == found => LinkState::Current,
        _ => LinkState::Outdated,
    }
}

pub fn create(path: &Path, executable: &Path) -> Result<()> {
    fs_util::write_atomically(path, contents(path, executable)?.as_bytes())
}

fn contents(path: &Path, executable: &Path) -> Result<String> {
    let AccountCommand { service, account } = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(command_in)
        .and_then(AccountCommand::parse)
        .ok_or_else(|| {
            Error::Inconsistent(format!("{} is not an account command", path.display()))
        })?;
    let folders = USER_FOLDERS
        .into_iter()
        .filter_map(|variable| Some((variable, PathBuf::from(std::env::var_os(variable)?))));
    let program = program_text(executable, folders).ok_or_else(|| {
        Error::Inconsistent(format!(
            "terminal commands cannot start {}, because its path has letters outside the English \
             alphabet; move Yee-haw to another folder",
            executable.display()
        ))
    })?;
    Ok(format!(
        "{MARKER}\r\n@\"{program}\" switch {account}{} %*\r\n",
        service.cli_option()
    ))
}

/// The path as a batch file can hold it, or `None` if it cannot.
fn program_text(
    executable: &Path,
    folders: impl IntoIterator<Item = (&'static str, PathBuf)>,
) -> Option<String> {
    let escape = |path: &Path| {
        path.to_str()
            .filter(|text| text.is_ascii())
            .map(|text| text.replace('%', "%%"))
    };
    folders
        .into_iter()
        .filter(|(_, folder)| folder.has_root())
        .find_map(|(variable, folder)| {
            let rest = escape(executable.strip_prefix(folder).ok()?)?;
            Some(format!(r"%{variable}%\{rest}"))
        })
        .or_else(|| escape(executable))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = r"C:\Users\Işık\AppData\Local\Yee-haw\yeehaw.exe";

    fn folders() -> [(&'static str, PathBuf); 2] {
        [
            (
                "LOCALAPPDATA",
                PathBuf::from(r"C:\Users\Işık\AppData\Local"),
            ),
            ("USERPROFILE", PathBuf::from(r"C:\Users\Işık")),
        ]
    }

    #[test]
    fn the_users_name_stays_out_of_the_file() {
        assert_eq!(
            program_text(Path::new(PROGRAM), folders()).unwrap(),
            r"%LOCALAPPDATA%\Yee-haw\yeehaw.exe"
        );
        assert_eq!(
            program_text(Path::new(r"C:\Users\Işık\src\yeehaw.exe"), folders()).unwrap(),
            r"%USERPROFILE%\src\yeehaw.exe"
        );
    }

    #[test]
    fn percent_signs_are_not_variables() {
        assert_eq!(
            program_text(Path::new(r"D:\100%\yeehaw.exe"), folders()).unwrap(),
            r"D:\100%%\yeehaw.exe"
        );
    }

    #[test]
    fn a_path_the_console_would_garble_is_refused() {
        assert_eq!(
            program_text(Path::new(r"D:\Araçlar\yeehaw.exe"), folders()),
            None
        );
    }
}

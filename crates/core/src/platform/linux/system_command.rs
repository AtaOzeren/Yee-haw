//! Programs of the system, started the way a terminal would start them. An AppImage points its own
//! programs at the libraries it brings along through environment variables. Those libraries do
//! not fit other programs, and they are gone once Yee-haw quits.

use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    process::Command,
};

/// The folder an AppImage runs from.
const APP_DIR: &str = "APPDIR";
/// What an AppImage sets to something other than a path.
const APP_IMAGE_VARIABLES: [&str; 6] = [
    APP_DIR,
    "APPIMAGE",
    "ARGV0",
    "OWD",
    "GTK_THEME",
    "PYTHONDONTWRITEBYTECODE",
];

pub(super) fn system_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    if let Some(app_dir) = std::env::var_os(APP_DIR).filter(|folder| !folder.is_empty()) {
        for (name, value) in changes(std::env::vars_os(), Path::new(&app_dir)) {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
    }
    command
}

/// The variables an AppImage changed, with the value they have without it.
fn changes(
    variables: impl IntoIterator<Item = (OsString, OsString)>,
    app_dir: &Path,
) -> Vec<(OsString, Option<OsString>)> {
    variables
        .into_iter()
        .filter_map(|(name, value)| {
            if APP_IMAGE_VARIABLES.iter().any(|own| name == *own) {
                return Some((name, None));
            }
            let paths: Vec<PathBuf> = std::env::split_paths(&value).collect();
            if !paths.iter().any(|path| path.starts_with(app_dir)) {
                return None;
            }
            let kept = paths
                .into_iter()
                .filter(|path| !path.starts_with(app_dir) && !path.as_os_str().is_empty());
            let kept = std::env::join_paths(kept).ok();
            Some((name, kept.filter(|paths| !paths.is_empty())))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNT: &str = "/tmp/.mount_Yee-haw";

    /// The new value, `None` for a variable that goes away; nothing for one that stays.
    fn change_of(name: &str, value: &str) -> Vec<Option<String>> {
        let variable = (OsString::from(name), OsString::from(value));
        changes([variable], Path::new(MOUNT))
            .into_iter()
            .map(|(_, value)| value.map(|value| value.into_string().unwrap()))
            .collect()
    }

    #[test]
    fn only_the_users_own_paths_are_left() {
        let path = format!("{MOUNT}/usr/bin/:/usr/bin:{MOUNT}//usr/sbin:/home/rider/.local/bin:");
        assert_eq!(
            change_of("PATH", &path),
            [Some("/usr/bin:/home/rider/.local/bin".to_owned())]
        );
    }

    #[test]
    fn variables_that_were_not_set_before_are_removed() {
        for (name, value) in [
            ("LD_LIBRARY_PATH", format!("{MOUNT}/usr/lib/:{MOUNT}/lib/:")),
            ("GTK_PATH", format!("{MOUNT}//usr/lib/gtk-3.0")),
            ("APPIMAGE", "/home/rider/Yee-haw.AppImage".to_owned()),
            ("GTK_THEME", "Adwaita:light".to_owned()),
        ] {
            assert_eq!(change_of(name, &value), [None], "{name}");
        }
    }

    #[test]
    fn everything_else_stays_as_it_is() {
        for (name, value) in [
            ("PATH", "/usr/bin::/bin"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
            ("EMPTY", ""),
        ] {
            assert!(change_of(name, value).is_empty(), "{name}");
        }
    }
}

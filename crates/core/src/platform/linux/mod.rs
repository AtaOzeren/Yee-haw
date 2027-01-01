mod desktop_app;
mod processes;
mod secrets;
mod system_command;
mod trash;

use super::{DesktopApp, System, file_login::WithFileLogin};
use crate::{Environment, Locations, Result, Service, locations::Desktop};
use std::path::{Path, PathBuf};

const CLAUDE: AppPackage = AppPackage {
    command: "claude-desktop",
    main: "claude-desktop",
};
const CHATGPT: AppPackage = AppPackage {
    command: "chatgpt",
    main: "ChatGPT",
};
const COMMAND_FOLDERS: [&str; 2] = ["/usr/bin", "/usr/local/bin"];

/// How a distribution's package lays out an app: a link among the commands leads to the app's own
/// folder, wherever the distribution puts that.
struct AppPackage {
    command: &'static str,
    /// The program in the app's folder that owns its window.
    main: &'static str,
}

/// An installed desktop app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopProgram {
    /// Starts the app.
    command: PathBuf,
    /// Holds nothing but the app.
    folder: PathBuf,
    main: PathBuf,
}

impl DesktopProgram {
    #[cfg(test)]
    pub(crate) fn in_folder(folder: PathBuf) -> Self {
        Self {
            command: folder.join("launcher"),
            main: folder.join("main"),
            folder,
        }
    }
}

impl AppPackage {
    fn find(&self, command_folders: &[&Path]) -> Option<DesktopProgram> {
        command_folders.iter().find_map(|commands| {
            let command = commands.join(self.command);
            let folder = command.canonicalize().ok()?.parent()?.to_owned();
            let main = folder.join(self.main);
            let is_a_folder_of_its_own = commands.canonicalize().ok()? != folder;
            (is_a_folder_of_its_own && main.is_file()).then_some(DesktopProgram {
                command,
                folder,
                main,
            })
        })
    }
}

#[allow(clippy::unnecessary_wraps)] // It can fail on Windows.
pub(crate) fn find_desktop(service: Service, environment: &Environment) -> Result<Desktop> {
    let (package, data_folder) = match service {
        Service::Claude => (CLAUDE, "Claude"),
        Service::ChatGpt => (CHATGPT, "Codex"),
    };
    let config_dir = environment
        .xdg_config_home
        .clone()
        .unwrap_or_else(|| environment.home.join(".config"));
    Ok(Desktop {
        program: package.find(&COMMAND_FOLDERS.map(Path::new)),
        data_dir: config_dir.join(data_folder),
    })
}

pub(super) fn system(locations: &Locations) -> System {
    let processes = processes::ServiceProcesses::new(locations);
    System {
        secrets: Box::new(WithFileLogin::new(secrets::SecretService, locations)),
        desktop: locations.desktop_program.clone().map(|program| {
            Box::new(desktop_app::LinuxApp::new(program, processes.clone())) as Box<dyn DesktopApp>
        }),
        processes: Box::new(processes),
        importer: None,
        recycler: Some(Box::new(trash::DesktopTrash)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    /// A computer with `usr/bin` and `usr/lib`, where the package is installed as it installs
    /// itself on a real one.
    fn computer_with_chatgpt() -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().canonicalize().unwrap();
        let (bin, lib) = (base.join("bin"), base.join("lib/chatgpt"));
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&lib).unwrap();
        for file in ["ChatGPT", "codex-launcher"] {
            fs::write(lib.join(file), "").unwrap();
        }
        symlink("../lib/chatgpt/codex-launcher", bin.join("chatgpt")).unwrap();
        (root, base)
    }

    #[test]
    fn an_app_is_found_through_its_command() {
        let (_root, base) = computer_with_chatgpt();
        let found = CHATGPT.find(&[&base.join("local/bin"), &base.join("bin")]);
        assert_eq!(
            found,
            Some(DesktopProgram {
                command: base.join("bin/chatgpt"),
                folder: base.join("lib/chatgpt"),
                main: base.join("lib/chatgpt/ChatGPT"),
            })
        );
        assert_eq!(CLAUDE.find(&[&base.join("bin")]), None);
    }

    /// Taking a folder of commands for the app's would make every program there part of it.
    #[test]
    fn a_program_among_the_commands_is_not_an_app() {
        let (_root, base) = computer_with_chatgpt();
        let bin = base.join("bin");
        fs::remove_file(bin.join("chatgpt")).unwrap();
        for file in ["chatgpt", "ChatGPT"] {
            fs::write(bin.join(file), "").unwrap();
        }
        assert_eq!(CHATGPT.find(&[&bin]), None);
    }

    #[test]
    fn data_is_where_the_desktop_keeps_settings() {
        let mut environment = Environment {
            home: PathBuf::from("/home/rider"),
            ..Environment::default()
        };
        let data_dir = |environment: &Environment| {
            Service::ALL.map(|service| find_desktop(service, environment).unwrap().data_dir)
        };
        assert_eq!(
            data_dir(&environment),
            ["/home/rider/.config/Claude", "/home/rider/.config/Codex"].map(PathBuf::from)
        );
        environment.xdg_config_home = Some(PathBuf::from("/elsewhere"));
        assert_eq!(
            data_dir(&environment),
            ["/elsewhere/Claude", "/elsewhere/Codex"].map(PathBuf::from)
        );
    }
}

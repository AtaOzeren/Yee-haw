mod desktop_app;
mod keychain;
mod processes;

use super::{DesktopApp, System};
use crate::{Environment, Locations, Result, Service, codex::CodexApp, locations::Desktop};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

const CLAUDE: AppBundle = AppBundle {
    id: "com.anthropic.claudefordesktop",
    names: &["Claude.app"],
};
/// The ChatGPT app used to be called Codex. An older app that is also called ChatGPT is another
/// program, with an id of its own.
const CHATGPT: AppBundle = AppBundle {
    id: "com.openai.codex",
    names: &["ChatGPT.app", "Codex.app"],
};

/// Codex inside the ChatGPT app.
const CODEX_PROGRAM: &str = "Contents/Resources/codex-cli/bin/codex";

struct AppBundle {
    id: &'static str,
    names: &'static [&'static str],
}

/// An installed desktop app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopProgram {
    app_dir: PathBuf,
    bundle_id: &'static str,
}

impl DesktopProgram {
    #[cfg(test)]
    pub(crate) fn in_folder(app_dir: PathBuf) -> Self {
        Self {
            app_dir,
            bundle_id: CLAUDE.id,
        }
    }
}

impl AppBundle {
    fn of(service: Service) -> Self {
        match service {
            Service::Claude => CLAUDE,
            Service::ChatGpt => CHATGPT,
        }
    }

    fn is_in(&self, app_dir: &Path) -> bool {
        bundle_id(app_dir).is_some_and(|id| id == self.id)
    }

    fn find(&self, folders: &[PathBuf]) -> Option<DesktopProgram> {
        folders
            .iter()
            .flat_map(|folder| self.names.iter().map(|name| folder.join(name)))
            .find(|app_dir| self.is_in(app_dir))
            .map(|app_dir| self.program_in(app_dir))
    }

    /// Asks Spotlight, for apps in a folder of the user's own.
    fn find_anywhere(&self) -> Option<DesktopProgram> {
        let output = Command::new("/usr/bin/mdfind")
            .arg(format!("kMDItemCFBundleIdentifier == '{}'", self.id))
            .output()
            .ok()?;
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(PathBuf::from)
            .find(|app_dir| self.is_in(app_dir))
            .map(|app_dir| self.program_in(app_dir))
    }

    fn program_in(&self, app_dir: PathBuf) -> DesktopProgram {
        DesktopProgram {
            app_dir,
            bundle_id: self.id,
        }
    }
}

/// `None` for a folder that is not an app.
fn bundle_id(app_dir: &Path) -> Option<String> {
    let info = app_dir.join("Contents/Info.plist");
    if !info.is_file() {
        return None;
    }
    let output = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"])
        .arg(info)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[allow(clippy::unnecessary_wraps)] // It can fail on Windows.
pub(crate) fn find_desktop(service: Service, environment: &Environment) -> Result<Desktop> {
    let bundle = AppBundle::of(service);
    let data_folder = match service {
        Service::Claude => "Claude",
        Service::ChatGpt => "Codex",
    };
    let home = &environment.home;
    Ok(Desktop {
        program: bundle
            .find(&[PathBuf::from("/Applications"), home.join("Applications")])
            .or_else(|| bundle.find_anywhere()),
        data_dir: home.join("Library/Application Support").join(data_folder),
    })
}

pub(super) fn system(locations: &Locations) -> System {
    let processes = processes::ServiceProcesses::new(locations);
    System {
        secrets: Box::new(keychain::SecurityCli),
        desktop: locations.desktop_program.clone().map(|program| {
            Box::new(desktop_app::MacApp::new(program, processes.clone())) as Box<dyn DesktopApp>
        }),
        processes: Box::new(processes),
        codex: Some(Box::new(CodexApp {
            find_program: find_codex,
            codex_home: locations.codex_home.clone(),
        })),
        recycler: None,
    }
}

/// The app is looked for only when it is needed: most of what is done to Claude accounts has
/// nothing to do with it.
fn find_codex() -> Option<PathBuf> {
    let mut folders = vec![PathBuf::from("/Applications")];
    folders.extend(std::env::home_dir().map(|home| home.join("Applications")));
    let app = CHATGPT.find(&folders).or_else(|| CHATGPT.find_anywhere())?;
    Some(app.app_dir.join(CODEX_PROGRAM)).filter(|program| program.is_file())
}

fn tool_failure(tool: &str, output: &std::process::Output) -> crate::Error {
    let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    crate::Error::Tool {
        tool: tool.to_owned(),
        message: if message.is_empty() {
            format!("exit status {}", output.status)
        } else {
            message
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn install(folder: &Path, name: &str, bundle_id: &str) -> PathBuf {
        let app_dir = folder.join(name);
        fs::create_dir_all(app_dir.join("Contents")).unwrap();
        fs::write(
            app_dir.join("Contents/Info.plist"),
            format!(
                "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
                 <key>CFBundleIdentifier</key><string>{bundle_id}</string>\
                 <key>Successor</key><string>com.openai.codex</string>\
                 </dict></plist>"
            ),
        )
        .unwrap();
        app_dir
    }

    #[test]
    fn chatgpt_is_found_under_its_old_name_too() {
        for name in ["ChatGPT.app", "Codex.app"] {
            let folder = tempfile::tempdir().unwrap();
            let app_dir = install(folder.path(), name, "com.openai.codex");
            let found = CHATGPT.find(&[folder.path().to_owned()]).unwrap();
            assert_eq!(found.app_dir, app_dir);
        }
    }

    #[test]
    fn the_older_chatgpt_app_is_not_mistaken_for_it() {
        let folder = tempfile::tempdir().unwrap();
        install(folder.path(), "ChatGPT.app", "com.openai.chat");
        assert_eq!(CHATGPT.find(&[folder.path().to_owned()]), None);
    }

    #[test]
    fn the_first_folder_wins() {
        let folders = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
        let paths = folders.each_ref().map(|folder| folder.path().to_owned());
        assert_eq!(CLAUDE.find(&paths), None);
        install(&paths[1], "Claude.app", CLAUDE.id);
        assert!(CLAUDE.find(&paths).unwrap().app_dir.starts_with(&paths[1]));
        install(&paths[0], "Claude.app", CLAUDE.id);
        assert!(CLAUDE.find(&paths).unwrap().app_dir.starts_with(&paths[0]));
    }
}

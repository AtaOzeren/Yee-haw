//! Finds the desktop apps and their data folders, in the order the apps themselves look. When more
//! than one copy could be the one in use, nothing is guessed.

use crate::{Error, Result, Service, locations::Desktop};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

/// Windows lists the app packages installed for this user here. Asking PowerShell takes a second.
const INSTALLED_PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
const PACKAGE_PROGRAMS_FOLDER: &str = "WindowsApps";
/// Claude's app package from claude.ai.
pub(super) const CLAUDE_PACKAGE: Package = Package {
    name: "Claude",
    publisher: "pzs8sxrjxfjjc",
    app: "Claude",
};
/// Claude's app package from the Microsoft Store.
const CLAUDE_STORE_PACKAGE: Package = Package {
    name: "AnthropicPBC.Claude",
    publisher: "fnn82j28hfe8t",
    app: "Claude",
};
/// The ChatGPT app used to be called Codex, and its package still is.
pub(super) const CHATGPT_PACKAGE: Package = Package {
    name: "OpenAI.Codex",
    publisher: "2p2nqsd0c76g0",
    app: "App",
};
/// Where the older `.exe` installer put Claude, inside `%LOCALAPPDATA%`.
const INSTALLER_FOLDERS: [&str; 2] = ["AnthropicClaude", "Claude"];
const PROGRAM: &str = "claude.exe";

/// How a desktop app is installed, which decides how it is started and recognized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesktopProgram {
    Package(Package),
    /// Claude, installed by its older `.exe` installer into this folder.
    Folder(PathBuf),
}

impl DesktopProgram {
    /// Whether a running program belongs to the app's own files.
    pub(super) fn contains(&self, executable: &Path) -> bool {
        match self {
            Self::Package(package) => {
                let mut folders = executable.iter().map(|part| part.to_string_lossy());
                folders.any(|folder| folder.eq_ignore_ascii_case(PACKAGE_PROGRAMS_FOLDER))
                    && folders.next().is_some_and(|folder| package.owns(&folder))
            }
            Self::Folder(folder) => is_inside(executable, folder),
        }
    }

    #[cfg(test)]
    pub(crate) fn in_folder(folder: PathBuf) -> Self {
        Self::Folder(folder)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Package {
    name: &'static str,
    publisher: &'static str,
    /// The app inside the package.
    pub(super) app: &'static str,
}

impl Package {
    /// The name that stays the same across versions, such as `Claude_pzs8sxrjxfjjc`.
    pub(super) fn family(&self) -> String {
        format!("{}_{}", self.name, self.publisher)
    }

    /// Where Windows keeps what the package writes to `AppData`.
    pub(super) fn local_cache(&self, local_app_data: &Path) -> PathBuf {
        local_app_data
            .join("Packages")
            .join(self.family())
            .join("LocalCache")
    }

    /// Full names look like `Claude_20.3155.1.0_x64__pzs8sxrjxfjjc`; the version in the middle
    /// changes with every update.
    fn owns(&self, full_name: &str) -> bool {
        let full_name = full_name.to_ascii_lowercase();
        let name = format!("{}_", self.name).to_ascii_lowercase();
        full_name.starts_with(&name) && full_name.ends_with(&format!("__{}", self.publisher))
    }
}

/// Windows ignores case in paths, and programs report them in different spellings.
pub(super) fn is_inside(path: &Path, folder: &Path) -> bool {
    let mut parts = path.iter();
    folder.iter().all(|expected| {
        parts.next().is_some_and(|part| {
            part.to_string_lossy().to_lowercase() == expected.to_string_lossy().to_lowercase()
        })
    })
}

pub(crate) fn find_desktop(service: Service) -> Result<Desktop> {
    let places = Places::of_this_user()?;
    match service {
        Service::Claude => places.find_claude(),
        Service::ChatGpt => Ok(places.find_chatgpt()),
    }
}

/// The places a desktop app can be in.
struct Places {
    local_app_data: PathBuf,
    roaming_app_data: PathBuf,
    installed_packages: Vec<String>,
}

impl Places {
    fn of_this_user() -> Result<Self> {
        let folder = |variable: &str| {
            std::env::var_os(variable)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .ok_or_else(|| Error::Inconsistent(format!("{variable} is not set")))
        };
        Ok(Self {
            local_app_data: folder("LOCALAPPDATA")?,
            roaming_app_data: folder("APPDATA")?,
            installed_packages: installed_packages()?,
        })
    }

    fn has(&self, package: Package) -> bool {
        self.installed_packages
            .iter()
            .any(|name| package.owns(name))
    }

    fn find_claude(&self) -> Result<Desktop> {
        let packages = [CLAUDE_PACKAGE, CLAUDE_STORE_PACKAGE]
            .into_iter()
            .filter(|&package| self.has(package))
            .map(DesktopProgram::Package);
        let folders = INSTALLER_FOLDERS
            .iter()
            .map(|name| self.local_app_data.join(name))
            .filter(|folder| folder.join(PROGRAM).is_file())
            .map(DesktopProgram::Folder);
        let mut programs = packages.chain(folders);
        let program = programs
            .next()
            .ok_or(Error::DesktopNotInstalled(Service::Claude))?;
        if programs.next().is_some() {
            return Err(Error::Inconsistent(
                "Claude Desktop is installed more than once, so Yee-haw cannot tell which copy you \
                 use; uninstall the one you do not need"
                    .to_owned(),
            ));
        }
        Ok(Desktop {
            data_dir: self.claude_data_dir(&program)?,
            program: Some(program),
        })
    }

    /// Unlike Claude, ChatGPT has a single place for its data, so that is known even before the
    /// app has ever run, and for someone who only uses Codex in a terminal.
    fn find_chatgpt(&self) -> Desktop {
        let in_package = CHATGPT_PACKAGE
            .local_cache(&self.local_app_data)
            .join(r"Roaming\Codex");
        let outside = self.roaming_app_data.join("Codex");
        Desktop {
            program: self
                .has(CHATGPT_PACKAGE)
                .then_some(DesktopProgram::Package(CHATGPT_PACKAGE)),
            data_dir: if !in_package.is_dir() && outside.is_dir() {
                outside
            } else {
                in_package
            },
        }
    }

    fn claude_data_dir(&self, program: &DesktopProgram) -> Result<PathBuf> {
        let DesktopProgram::Package(package) = program else {
            return Ok(self.roaming_app_data.join("Claude"));
        };
        [
            // Claude moves its data here and leaves a note in the older place.
            self.local_app_data
                .join("Claude-Data")
                .join(package.family().to_ascii_lowercase()),
            package
                .local_cache(&self.local_app_data)
                .join(r"Roaming\Claude"),
        ]
        .into_iter()
        .find(|folder| folder.is_dir())
        .ok_or(Error::DesktopNeverOpened(Service::Claude))
    }
}

fn installed_packages() -> Result<Vec<String>> {
    let failed = || Error::io("reading the installed apps");
    match RegKey::predef(HKEY_CURRENT_USER).open_subkey(INSTALLED_PACKAGES) {
        Ok(key) => key
            .enum_keys()
            .collect::<std::io::Result<_>>()
            .map_err(failed()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(failed()(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const CLAUDE_NAME: &str = "Claude_20.3155.1.0_x64__pzs8sxrjxfjjc";
    const STORE_NAME: &str = "AnthropicPBC.Claude_1.0.0.0_x64__fnn82j28hfe8t";
    const CHATGPT_NAME: &str = "OpenAI.Codex_26.1215.5372.0_x64__2p2nqsd0c76g0";
    const CHATGPT_DATA: &str =
        r"Local\Packages\OpenAI.Codex_2p2nqsd0c76g0\LocalCache\Roaming\Codex";
    const MOVED_DATA: &str = r"Local\Claude-Data\claude_pzs8sxrjxfjjc";
    const PACKAGE_DATA: &str = r"Local\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\Claude";

    struct Machine {
        root: tempfile::TempDir,
        places: Places,
    }

    impl Machine {
        fn with(packages: &[&str], folders: &[&str]) -> Self {
            let root = tempfile::tempdir().unwrap();
            for folder in folders {
                fs::create_dir_all(root.path().join(folder)).unwrap();
            }
            let places = Places {
                local_app_data: root.path().join("Local"),
                roaming_app_data: root.path().join("Roaming"),
                installed_packages: packages.iter().map(|&name| name.to_owned()).collect(),
            };
            Self { root, places }
        }

        fn install_with_installer(&self, folder: &str) {
            let folder = self.places.local_app_data.join(folder);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(PROGRAM), "").unwrap();
        }

        fn data_dir(&self) -> PathBuf {
            let found = self.places.find_claude().unwrap().data_dir;
            found.strip_prefix(self.root.path()).unwrap().to_owned()
        }
    }

    #[test]
    fn a_package_keeps_its_data_where_claude_moved_it() {
        let machine = Machine::with(
            &[
                "Clipchamp.Clipchamp_4.4_neutral__yxz26nhyzhsrt",
                CLAUDE_NAME,
            ],
            &[MOVED_DATA, PACKAGE_DATA],
        );
        assert_eq!(machine.data_dir(), Path::new(MOVED_DATA));
    }

    #[test]
    fn an_older_package_keeps_its_data_in_the_package_folder() {
        let machine = Machine::with(&[CLAUDE_NAME], &[PACKAGE_DATA]);
        assert_eq!(machine.data_dir(), Path::new(PACKAGE_DATA));
    }

    #[test]
    fn the_exe_installer_keeps_its_data_in_roaming_app_data() {
        for folder in INSTALLER_FOLDERS {
            let machine = Machine::with(&[], &[]);
            machine.install_with_installer(folder);
            assert_eq!(machine.data_dir(), Path::new(r"Roaming\Claude"), "{folder}");
        }
    }

    #[test]
    fn a_folder_with_only_logs_is_not_an_installation() {
        let machine = Machine::with(&[], &[r"Local\Claude\logs"]);
        assert!(matches!(
            machine.places.find_claude(),
            Err(Error::DesktopNotInstalled(Service::Claude))
        ));
    }

    #[test]
    fn a_package_that_never_ran_has_no_data_yet() {
        let machine = Machine::with(&[CLAUDE_NAME], &[]);
        assert!(matches!(
            machine.places.find_claude(),
            Err(Error::DesktopNeverOpened(Service::Claude))
        ));
    }

    #[test]
    fn two_installations_are_not_guessed_between() {
        let both_packages = Machine::with(&[CLAUDE_NAME, STORE_NAME], &[MOVED_DATA]);
        let package_and_installer = Machine::with(&[CLAUDE_NAME], &[MOVED_DATA]);
        package_and_installer.install_with_installer("AnthropicClaude");
        for machine in [both_packages, package_and_installer] {
            assert!(matches!(
                machine.places.find_claude(),
                Err(Error::Inconsistent(_))
            ));
        }
    }

    #[test]
    fn package_programs_are_recognized_across_versions_and_spellings() {
        let program = DesktopProgram::Package(CLAUDE_PACKAGE);
        for path in [
            r"C:\Program Files\WindowsApps\Claude_20.3155.1.0_x64__pzs8sxrjxfjjc\app\claude.exe",
            r"c:\program files\windowsapps\claude_21.0.0.0_arm64__pzs8sxrjxfjjc\app\Claude.exe",
        ] {
            assert!(program.contains(Path::new(path)), "{path}");
        }
        for path in [
            r"C:\Program Files\WindowsApps\ClaudeNestBeta_1.0_x64__pzs8sxrjxfjjc\app\claude.exe",
            r"C:\Program Files\WindowsApps\Claude_1.0_x64__somebodyelse\app\claude.exe",
            r"C:\Users\rider\.local\bin\claude.exe",
        ] {
            assert!(!program.contains(Path::new(path)), "{path}");
        }
    }

    fn chatgpt_of(machine: &Machine) -> (Option<DesktopProgram>, PathBuf) {
        let Desktop { program, data_dir } = machine.places.find_chatgpt();
        let data_dir = data_dir.strip_prefix(machine.root.path()).unwrap();
        (program, data_dir.to_owned())
    }

    #[test]
    fn chatgpt_keeps_its_data_in_its_package_even_before_it_has_any() {
        let installed = Some(DesktopProgram::Package(CHATGPT_PACKAGE));
        for folders in [&[][..], &[CHATGPT_DATA], &[CHATGPT_DATA, r"Roaming\Codex"]] {
            let machine = Machine::with(&[CLAUDE_NAME, CHATGPT_NAME], folders);
            assert_eq!(
                chatgpt_of(&machine),
                (installed.clone(), PathBuf::from(CHATGPT_DATA))
            );
        }
        let outside = Machine::with(&[CHATGPT_NAME], &[r"Roaming\Codex"]);
        assert_eq!(
            chatgpt_of(&outside),
            (installed, PathBuf::from(r"Roaming\Codex"))
        );
    }

    #[test]
    fn codex_without_the_chatgpt_app_is_fine() {
        let machine = Machine::with(&[], &[]);
        assert_eq!(chatgpt_of(&machine), (None, PathBuf::from(CHATGPT_DATA)));
    }

    #[test]
    #[ignore = "needs Claude Desktop on this computer"]
    fn finds_the_real_claude() {
        let desktop = find_desktop(Service::Claude).unwrap();
        assert!(desktop.data_dir.is_dir(), "{desktop:?}");
    }
}

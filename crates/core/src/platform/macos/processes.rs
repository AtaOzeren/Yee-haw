use super::{AppBundle, DesktopProgram, tool_failure};
use crate::{Error, Locations, Result, Service, platform::Processes};
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    process::Command,
};

/// File names of the Claude Code binary for npm, Homebrew and native installs.
const CLAUDE_CODE_BINARIES: [&str; 2] = ["claude", "claude.exe"];
/// The native installer names each binary after its version, inside this folder.
const NATIVE_INSTALL_FOLDER: [&str; 2] = ["claude", "versions"];
/// Codex is the same program everywhere, also inside npm's package and the editor extensions.
const CODEX_BINARY: &str = "codex";
/// ChatGPT's updater. It is part of the app but outlives it: it replaces the app once it has quit.
const UPDATER_FOLDER: &str = "Contents/Frameworks/Sparkle.framework";
/// The apps' crash reporters. A program the app left running, such as a download, can keep them
/// alive long after the app has quit, and they never touch the account's data.
const CRASH_REPORTERS: [&str; 2] = ["browser_crashpad_handler", "chrome_crashpad_handler"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProcessEntry {
    pub pid: u32,
    pub parent: u32,
    pub executable: PathBuf,
}

/// A snapshot of running processes.
pub(super) struct ProcessTable(HashMap<u32, ProcessEntry>);

impl ProcessTable {
    pub fn capture() -> Result<Self> {
        let output = Command::new("/bin/ps")
            .args(["-axo", "pid=,ppid=,comm="])
            .output()
            .map_err(Error::io("listing processes"))?;
        if !output.status.success() {
            return Err(tool_failure("ps", &output));
        }
        Ok(Self::parse(&String::from_utf8_lossy(&output.stdout)))
    }

    /// Lines look like `  83635     1 /Applications/Claude.app/Contents/MacOS/Claude`; the
    /// executable path may contain spaces.
    pub fn parse(text: &str) -> Self {
        let entries = text.lines().filter_map(|line| {
            let mut fields = line.trim_start().splitn(2, char::is_whitespace);
            let pid = fields.next()?.parse().ok()?;
            let rest = fields.next()?.trim_start();
            let mut fields = rest.splitn(2, char::is_whitespace);
            let parent = fields.next()?.parse().ok()?;
            let executable = PathBuf::from(fields.next()?.trim());
            Some((
                pid,
                ProcessEntry {
                    pid,
                    parent,
                    executable,
                },
            ))
        });
        Self(entries.collect())
    }

    pub fn entries(&self) -> impl Iterator<Item = &ProcessEntry> {
        self.0.values()
    }

    /// The process's parent, its parent's parent, and so on up to the first process.
    pub fn ancestors(&self, pid: u32) -> impl Iterator<Item = &ProcessEntry> {
        let mut current = self.0.get(&pid).map(|entry| entry.parent);
        std::iter::from_fn(move || {
            let entry = self.0.get(&current?)?;
            current = (entry.parent != entry.pid).then_some(entry.parent);
            Some(entry)
        })
    }
}

/// Finds the processes of a service's desktop app and the sessions of its command line tool.
#[derive(Debug, Clone)]
pub(super) struct ServiceProcesses {
    service: Service,
    program: Option<DesktopProgram>,
    /// The apps also run programs from inside their data folder, such as Claude Desktop's own
    /// copy of Claude Code.
    data_dir: PathBuf,
}

impl ServiceProcesses {
    pub fn new(locations: &Locations) -> Self {
        Self {
            service: locations.service,
            program: locations.desktop_program.clone(),
            data_dir: locations.desktop_data_dir.clone(),
        }
    }

    pub fn service(&self) -> Service {
        self.service
    }

    fn is_in_app(&self, executable: &Path) -> bool {
        self.program
            .as_ref()
            .is_some_and(|program| executable.starts_with(&program.app_dir))
    }

    fn is_updater(&self, executable: &Path) -> bool {
        self.program
            .as_ref()
            .is_some_and(|program| executable.starts_with(program.app_dir.join(UPDATER_FOLDER)))
    }

    fn belongs_to_desktop(&self, executable: &Path) -> bool {
        self.is_in_app(executable) || executable.starts_with(&self.data_dir)
    }

    pub fn desktop_pids(&self, table: &ProcessTable) -> Vec<u32> {
        table
            .entries()
            .filter(|entry| self.belongs_to_desktop(&entry.executable))
            .filter(|entry| !self.is_updater(&entry.executable))
            .filter(|entry| !is_crash_reporter(&entry.executable))
            .map(|entry| entry.pid)
            .collect()
    }

    pub fn is_updating(&self, table: &ProcessTable) -> bool {
        table
            .entries()
            .any(|entry| self.is_updater(&entry.executable))
    }

    fn sessions(&self, table: &ProcessTable, own_pid: u32) -> Vec<u32> {
        let is_cli = match self.service {
            Service::Claude => is_claude_code,
            Service::ChatGpt => is_codex,
        };
        let mut pids: Vec<u32> = table
            .entries()
            .filter(|entry| entry.pid != own_pid)
            .filter(|entry| is_cli(&entry.executable))
            .filter(|entry| !self.belongs_to_desktop(&entry.executable))
            .map(|entry| entry.pid)
            .collect();
        pids.sort_unstable();
        pids
    }

    /// Every running app but the one Yee-haw found installed, whatever it is.
    fn apps_elsewhere(&self, table: &ProcessTable) -> BTreeSet<PathBuf> {
        table
            .entries()
            .filter(|entry| !self.is_in_app(&entry.executable))
            .filter_map(|entry| app_of(&entry.executable))
            .collect()
    }

    fn descends_from_desktop(&self, table: &ProcessTable, pid: u32) -> bool {
        table
            .ancestors(pid)
            .any(|entry| self.is_in_app(&entry.executable))
    }
}

impl Processes for ServiceProcesses {
    fn cli_sessions(&self) -> Result<Vec<u32>> {
        Ok(self.sessions(&ProcessTable::capture()?, std::process::id()))
    }

    fn started_by_desktop(&self) -> Result<bool> {
        Ok(self.descends_from_desktop(&ProcessTable::capture()?, std::process::id()))
    }

    fn is_unknown_copy_running(&self) -> Result<bool> {
        let bundle = AppBundle::of(self.service);
        Ok(self
            .apps_elsewhere(&ProcessTable::capture()?)
            .iter()
            .any(|app_dir| bundle.is_in(app_dir)))
    }
}

/// `/Applications/Claude.app` for the main program of that app.
fn app_of(executable: &Path) -> Option<PathBuf> {
    let folder = executable.parent()?;
    let app_dir = folder.parent()?.parent()?;
    let is_main_program =
        folder.ends_with("Contents/MacOS") && app_dir.extension().is_some_and(|end| end == "app");
    is_main_program.then(|| app_dir.to_owned())
}

fn is_crash_reporter(executable: &Path) -> bool {
    CRASH_REPORTERS
        .iter()
        .any(|name| executable.file_name().is_some_and(|file| file == *name))
}

fn is_claude_code(executable: &Path) -> bool {
    let named_claude = executable
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| CLAUDE_CODE_BINARIES.contains(&name));
    let native_install = executable
        .parent()
        .is_some_and(|folder| folder.ends_with(NATIVE_INSTALL_FOLDER.iter().collect::<PathBuf>()));
    named_claude || native_install
}

fn is_codex(executable: &Path) -> bool {
    executable
        .file_name()
        .is_some_and(|name| name == CODEX_BINARY)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNAPSHOT: &str = "\
    1     0 /sbin/launchd
  500     1 /Applications/Claude.app/Contents/MacOS/Claude
  501   500 /Applications/Claude.app/Contents/Frameworks/Claude Helper (Renderer).app/Contents/MacOS/Claude Helper (Renderer)
  502   500 /Applications/Claude.app/Contents/Helpers/disclaimer
  503   502 /Users/rider/Library/Application Support/Claude/claude-code-fixed/a/claude.app/Contents/MacOS/claude
  504   503 /bin/zsh
  505   504 /Users/rider/.local/bin/yeehaw
  600     1 /System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal
  601   600 /bin/zsh
  602   601 /Users/rider/.nvm/versions/node/v22/lib/node_modules/@anthropic-ai/claude-code/bin/claude.exe
  603   601 /Users/rider/.local/share/claude/versions/2.1.278
  604   601 /opt/homebrew/Caskroom/claude-code/2.1.0/claude
  605   601 /Users/rider/.local/bin/yeehaw
  700     1 /Applications/ChatGPT.app/Contents/MacOS/ChatGPT
  701   700 /Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex
  702   700 /Users/rider/Library/Application Support/Codex/artifact-sessions/runtime/bin/node
  703     1 /Applications/ChatGPT.app/Contents/Frameworks/Sparkle.framework/Versions/B/Autoupdate
  706     1 /Applications/ChatGPT.app/Contents/Frameworks/Codex Framework.framework/Helpers/browser_crashpad_handler
  704   701 /bin/zsh
  705   704 /Users/rider/.local/bin/yeehaw
  800   601 /opt/homebrew/bin/codex
  801   601 /Users/rider/.npm/lib/node_modules/@openai/codex/vendor/aarch64-apple-darwin/codex/codex
  802     1 /Users/rider/.vscode/extensions/openai.chatgpt-26.12/bin/macos-aarch64/codex
";

    fn processes_of(service: Service) -> ServiceProcesses {
        ServiceProcesses {
            service,
            program: Some(DesktopProgram::in_folder(PathBuf::from(match service {
                Service::Claude => "/Applications/Claude.app",
                Service::ChatGpt => "/Applications/ChatGPT.app",
            }))),
            data_dir: PathBuf::from("/Users/rider/Library/Application Support").join(
                match service {
                    Service::Claude => "Claude",
                    Service::ChatGpt => "Codex",
                },
            ),
        }
    }

    fn processes() -> ServiceProcesses {
        processes_of(Service::Claude)
    }

    #[test]
    fn parses_paths_with_spaces() {
        let table = ProcessTable::parse(SNAPSHOT);
        let renderer = table.entries().find(|entry| entry.pid == 501).unwrap();
        assert_eq!(renderer.parent, 500);
        assert!(renderer.executable.ends_with("Claude Helper (Renderer)"));
    }

    #[test]
    fn skips_malformed_lines() {
        let table = ProcessTable::parse("garbage\n  12  1 /bin/sh\n  x  y z\n");
        assert_eq!(table.entries().count(), 1);
    }

    #[test]
    fn finds_terminal_sessions_of_every_install_kind_but_not_desktops_own() {
        let table = ProcessTable::parse(SNAPSHOT);
        assert_eq!(processes().sessions(&table, 605), [602, 603, 604]);
    }

    #[test]
    fn desktop_processes_include_its_bundled_claude_code() {
        let table = ProcessTable::parse(SNAPSHOT);
        let mut pids = processes().desktop_pids(&table);
        pids.sort_unstable();
        assert_eq!(pids, [500, 501, 502, 503]);
    }

    #[test]
    fn detects_being_started_from_desktops_terminal() {
        let table = ProcessTable::parse(SNAPSHOT);
        assert!(processes().descends_from_desktop(&table, 505));
        assert!(!processes().descends_from_desktop(&table, 605));
    }

    #[test]
    fn codex_sessions_are_found_in_terminals_and_editors_but_not_in_the_app() {
        let table = ProcessTable::parse(SNAPSHOT);
        let sessions = processes_of(Service::ChatGpt).sessions(&table, 705);
        assert_eq!(sessions, [800, 801, 802]);
    }

    #[test]
    fn chatgpts_updater_and_crash_reporter_are_not_waited_for_when_it_quits() {
        let table = ProcessTable::parse(SNAPSHOT);
        let chatgpt = processes_of(Service::ChatGpt);
        let mut pids = chatgpt.desktop_pids(&table);
        pids.sort_unstable();
        assert_eq!(pids, [700, 701, 702]);
        assert!(chatgpt.is_updating(&table));
        assert!(!processes().is_updating(&table));
    }

    #[test]
    fn a_terminal_belongs_to_the_app_it_is_in() {
        let table = ProcessTable::parse(SNAPSHOT);
        assert!(processes_of(Service::ChatGpt).descends_from_desktop(&table, 705));
        assert!(!processes_of(Service::ChatGpt).descends_from_desktop(&table, 505));
        assert!(!processes().descends_from_desktop(&table, 705));
    }

    #[test]
    fn without_the_app_there_are_only_sessions() {
        let table = ProcessTable::parse(SNAPSHOT);
        let cli_only = ServiceProcesses {
            program: None,
            ..processes_of(Service::ChatGpt)
        };
        assert_eq!(cli_only.desktop_pids(&table), [702]);
        assert!(!cli_only.descends_from_desktop(&table, 705));
    }

    #[test]
    fn copies_of_the_app_elsewhere_are_noticed() {
        let table = ProcessTable::parse(
            "  1  0 /Applications/ChatGPT.app/Contents/MacOS/ChatGPT\n  \
             2  0 /Users/rider/My Apps/ChatGPT.app/Contents/MacOS/ChatGPT\n  \
             3  2 /Users/rider/My Apps/ChatGPT.app/Contents/Resources/codex\n  \
             4  0 /usr/bin/true\n",
        );
        let elsewhere = processes_of(Service::ChatGpt).apps_elsewhere(&table);
        assert_eq!(
            elsewhere,
            BTreeSet::from([PathBuf::from("/Users/rider/My Apps/ChatGPT.app")])
        );
    }
}

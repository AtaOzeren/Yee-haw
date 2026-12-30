use super::DesktopProgram;
use crate::{
    Locations, Result, Service,
    platform::{
        Processes,
        process_table::{ProcessEntry, ProcessTable},
    },
};
use std::{
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

const CLAUDE_CODE_PROGRAM: &str = "claude";
/// Codex is the same program everywhere, also inside npm's package and the editor extensions.
const CODEX_PROGRAM: &str = "codex";
/// Older npm versions of Claude Code run as a script inside Node.js.
const NODE_PROGRAM: &str = "node";
const NPM_PACKAGE: &str = "/@anthropic-ai/claude-code/";
/// The native installer names each binary after its version, inside this folder.
const NATIVE_INSTALL_FOLDER: &str = "claude/versions";
/// Electron and Chromium mark every process but the main one with its job.
const HELPER_ARGUMENT: &str = "--type=";
/// The apps' crash reporters. A program the app left running, such as a download, can keep them
/// alive long after the app has quit, and they never touch the account's data.
const CRASH_REPORTERS: [&str; 2] = ["browser_crashpad_handler", "chrome_crashpad_handler"];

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

    fn is_in_app(&self, entry: &ProcessEntry) -> bool {
        self.program
            .as_ref()
            .is_some_and(|program| entry.executable.starts_with(&program.folder))
    }

    fn belongs_to_desktop(&self, entry: &ProcessEntry) -> bool {
        self.is_in_app(entry) || entry.executable.starts_with(&self.data_dir)
    }

    pub fn is_desktop_running(&self, table: &ProcessTable) -> bool {
        table
            .entries()
            .filter(|entry| !is_crash_reporter(entry))
            .any(|entry| self.belongs_to_desktop(entry))
    }

    /// The desktop app's main process, which ends the others when it quits.
    pub fn main_pids(&self, table: &ProcessTable) -> Vec<u32> {
        let Some(program) = &self.program else {
            return Vec::new();
        };
        table
            .entries()
            .filter(|entry| entry.executable == program.main)
            .filter(|entry| {
                !entry
                    .arguments
                    .iter()
                    .any(|argument| argument.starts_with(HELPER_ARGUMENT))
            })
            .map(|entry| entry.pid)
            .collect()
    }

    fn sessions(&self, table: &ProcessTable, own_pid: u32) -> Vec<u32> {
        let is_cli = match self.service {
            Service::Claude => is_claude_code,
            Service::ChatGpt => is_codex,
        };
        let mut pids: Vec<u32> = table
            .entries()
            .filter(|entry| entry.pid != own_pid)
            .filter(|entry| is_cli(entry))
            .filter(|entry| !self.belongs_to_desktop(entry))
            .map(|entry| entry.pid)
            .collect();
        pids.sort_unstable();
        pids
    }

    fn is_noted_copy_unknown(&self, table: &ProcessTable, note: &UserNote) -> bool {
        table
            .entries()
            .filter(|entry| entry.pid == note.pid)
            // A younger process only got the number of one that has ended.
            .filter(|entry| entry.started <= note.written)
            // One that has ended but is still listed, or that belongs to somebody else.
            .filter(|entry| !entry.executable.as_os_str().is_empty())
            .any(|entry| !self.belongs_to_desktop(entry))
    }

    fn descends_from_desktop(&self, table: &ProcessTable, pid: u32) -> bool {
        table.ancestors(pid).any(|entry| self.is_in_app(entry))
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
        let Some(note) = UserNote::read(&self.data_dir) else {
            return Ok(false);
        };
        Ok(self.is_noted_copy_unknown(&ProcessTable::capture()?, &note))
    }
}

/// Chromium, inside both apps, notes the process that uses a data folder: a link to
/// `<computer>-<process number>`. The note can outlive the process.
struct UserNote {
    pid: u32,
    /// In seconds, like the start of a process.
    written: u64,
}

impl UserNote {
    fn read(data_dir: &Path) -> Option<Self> {
        let link = data_dir.join("SingletonLock");
        let written = std::fs::symlink_metadata(&link).ok()?.modified().ok()?;
        let note = std::fs::read_link(&link).ok()?;
        Some(Self {
            pid: note.to_str()?.rsplit_once('-')?.1.parse().ok()?,
            written: written.duration_since(UNIX_EPOCH).ok()?.as_secs(),
        })
    }
}

fn is_crash_reporter(entry: &ProcessEntry) -> bool {
    CRASH_REPORTERS.iter().any(|name| entry.is_program(name))
}

fn is_claude_code(entry: &ProcessEntry) -> bool {
    let native_install = entry
        .executable
        .parent()
        .is_some_and(|folder| folder.ends_with(NATIVE_INSTALL_FOLDER));
    let npm_script = || {
        entry.is_program(NODE_PROGRAM)
            && entry
                .arguments
                .iter()
                .any(|argument| argument.contains(NPM_PACKAGE))
    };
    entry.is_program(CLAUDE_CODE_PROGRAM) || native_install || npm_script()
}

fn is_codex(entry: &ProcessEntry) -> bool {
    entry.is_program(CODEX_PROGRAM)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pid: u32, parent: u32, executable: &str, arguments: &[&str]) -> ProcessEntry {
        ProcessEntry {
            pid,
            parent: Some(parent),
            started: u64::from(pid),
            executable: PathBuf::from(executable),
            arguments: arguments.iter().map(|&text| text.to_owned()).collect(),
        }
    }

    /// Both apps with a terminal in each, and another terminal next to them.
    fn snapshot() -> ProcessTable {
        let script = "/usr/lib/node_modules/@anthropic-ai/claude-code/cli.js";
        ProcessTable::of([
            entry(1, 0, "/usr/lib/systemd/systemd", &[]),
            entry(500, 1, "/usr/lib/app/main", &["main"]),
            entry(501, 500, "/usr/lib/app/main", &["main", "--type=renderer"]),
            entry(502, 1, "/usr/lib/app/browser_crashpad_handler", &[]),
            entry(510, 1, "", &[]),
            entry(503, 500, "/home/rider/.config/Data/bin/claude", &[]),
            entry(504, 500, "/usr/lib/app/resources/codex", &["codex"]),
            entry(505, 504, "/usr/bin/bash", &[]),
            entry(506, 505, "/usr/bin/yeehaw", &["yeehaw"]),
            entry(601, 1, "/usr/bin/bash", &[]),
            entry(602, 601, "/usr/bin/node", &["node", script]),
            entry(
                603,
                601,
                "/home/rider/.local/share/claude/versions/2.1",
                &[],
            ),
            entry(604, 601, "/opt/claude/claude", &["claude"]),
            entry(605, 601, "/home/rider/.npm/openai/codex", &["codex"]),
            entry(606, 601, "/usr/bin/node", &["node", "server.js"]),
            entry(607, 601, "/usr/bin/yeehaw", &["yeehaw"]),
        ])
    }

    fn processes(service: Service) -> ServiceProcesses {
        ServiceProcesses {
            service,
            program: Some(DesktopProgram::in_folder(PathBuf::from("/usr/lib/app"))),
            data_dir: PathBuf::from("/home/rider/.config/Data"),
        }
    }

    #[test]
    fn finds_terminal_sessions_but_not_the_apps_own() {
        let sessions = |service| processes(service).sessions(&snapshot(), 607);
        assert_eq!(sessions(Service::Claude), [602, 603, 604]);
        assert_eq!(sessions(Service::ChatGpt), [605]);
    }

    #[test]
    fn only_the_main_process_is_asked_to_quit() {
        assert_eq!(processes(Service::Claude).main_pids(&snapshot()), [500]);
    }

    #[test]
    fn the_app_runs_until_everything_but_its_crash_reporter_has_ended() {
        let running = |left: &[u32]| {
            let table = snapshot();
            let left = table
                .entries()
                .filter(|entry| left.contains(&entry.pid))
                .cloned();
            processes(Service::ChatGpt).is_desktop_running(&ProcessTable::of(left))
        };
        for pid in [500, 501, 503, 504] {
            assert!(running(&[pid, 502]), "{pid}");
        }
        assert!(!running(&[502, 505, 601, 605]));
    }

    #[test]
    fn detects_being_started_from_the_apps_terminal() {
        let processes = processes(Service::ChatGpt);
        assert!(processes.descends_from_desktop(&snapshot(), 506));
        assert!(!processes.descends_from_desktop(&snapshot(), 607));
    }

    #[test]
    fn without_the_app_there_is_nothing_to_quit() {
        let cli_only = ServiceProcesses {
            program: None,
            ..processes(Service::ChatGpt)
        };
        assert_eq!(cli_only.main_pids(&snapshot()), Vec::<u32>::new());
        assert!(!cli_only.descends_from_desktop(&snapshot(), 506));
    }

    #[test]
    fn only_a_running_copy_from_elsewhere_is_unknown() {
        let processes = processes(Service::ChatGpt);
        let unknown =
            |pid, written| processes.is_noted_copy_unknown(&snapshot(), &UserNote { pid, written });
        // In the snapshot a process starts at the second of its number.
        assert!(
            unknown(604, 700),
            "a program Yee-haw did not find installed"
        );
        assert!(!unknown(500, 700), "the installed app itself");
        assert!(!unknown(604, 600), "a number that is used again");
        assert!(!unknown(510, 700), "a process that has just ended");
        assert!(!unknown(999, 9999), "a process that has ended");
    }

    #[test]
    fn the_note_is_read_from_the_link() {
        let data_dir = tempfile::tempdir().unwrap();
        assert!(UserNote::read(data_dir.path()).is_none());
        let link = data_dir.path().join("SingletonLock");
        std::os::unix::fs::symlink("my-computer-1829", &link).unwrap();
        let note = UserNote::read(data_dir.path()).unwrap();
        assert_eq!(note.pid, 1829);
        assert!(note.written > 0);
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink("nonsense", &link).unwrap();
        assert!(UserNote::read(data_dir.path()).is_none());
    }
}

use super::install::{DesktopProgram, is_inside};
use crate::{Error, Locations, Result, platform::Processes};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Claude Desktop and Claude Code both use this name; only the folder tells them apart.
const CLAUDE_PROGRAM: &str = "claude.exe";
/// Claude's virtual machine service. Windows keeps it running when Claude quits.
const SERVICE_PROGRAM: &str = "cowork-svc.exe";
/// Electron marks every process but the main one with its job.
const HELPER_ARGUMENT: &str = "--type=";
/// Older npm versions of Claude Code run as a script inside Node.js.
const NODE_PROGRAM: &str = "node.exe";
const NPM_PACKAGE: &str = "/@anthropic-ai/claude-code/";
/// The native installer names each binary after its version, inside this folder.
const NATIVE_INSTALL_FOLDER: &str = r"claude\versions";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProcessEntry {
    pub pid: u32,
    pub parent: Option<u32>,
    /// In seconds; Windows reuses process numbers, and this tells the owners apart.
    pub started: u64,
    /// Empty for processes of the system and of other users, which Windows does not show.
    pub executable: PathBuf,
    pub arguments: Vec<String>,
}

impl ProcessEntry {
    fn is_program(&self, name: &str) -> bool {
        self.executable
            .file_name()
            .is_some_and(|file| file.eq_ignore_ascii_case(name))
    }
}

/// A snapshot of running processes.
pub(super) struct ProcessTable(HashMap<u32, ProcessEntry>);

impl ProcessTable {
    pub fn capture() -> Result<Self> {
        let mut system = System::new().map_err(|error| Error::Tool {
            tool: "listing processes".to_owned(),
            message: error.to_string(),
        })?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_exe(UpdateKind::Always)
                .with_cmd(UpdateKind::Always),
        );
        Ok(Self::of(system.processes().values().map(|process| {
            ProcessEntry {
                pid: process.pid().as_u32(),
                parent: process.parent().map(Pid::as_u32),
                started: process.start_time(),
                executable: process.exe().map_or_else(PathBuf::new, Path::to_owned),
                arguments: process
                    .cmd()
                    .iter()
                    .map(|argument| argument.to_string_lossy().into_owned())
                    .collect(),
            }
        })))
    }

    fn of(entries: impl IntoIterator<Item = ProcessEntry>) -> Self {
        Self(
            entries
                .into_iter()
                .map(|entry| (entry.pid, entry))
                .collect(),
        )
    }

    fn entries(&self) -> impl Iterator<Item = &ProcessEntry> {
        self.0.values()
    }

    /// The process's parent, its parent's parent, and so on. A "parent" younger than its child
    /// got the number of one that has ended.
    fn ancestors(&self, pid: u32) -> impl Iterator<Item = &ProcessEntry> {
        let mut current = self.0.get(&pid);
        std::iter::from_fn(move || {
            let child = current?;
            current = child
                .parent
                .filter(|&parent| parent != child.pid)
                .and_then(|parent| self.0.get(&parent))
                .filter(|parent| parent.started <= child.started);
            current
        })
    }
}

/// Finds Claude Desktop's processes and Claude Code sessions.
#[derive(Debug, Clone)]
pub(super) struct ClaudeProcesses {
    program: DesktopProgram,
    /// Desktop runs its own copy of Claude Code from inside its data folder.
    data_dir: PathBuf,
}

impl ClaudeProcesses {
    pub fn new(locations: &Locations) -> Self {
        Self {
            program: locations.desktop_program.clone(),
            data_dir: locations.desktop_data_dir.clone(),
        }
    }

    fn belongs_to_desktop(&self, entry: &ProcessEntry) -> bool {
        !entry.is_program(SERVICE_PROGRAM)
            && (self.program.contains(&entry.executable)
                || is_inside(&entry.executable, &self.data_dir))
    }

    pub fn is_desktop_running(&self, table: &ProcessTable) -> bool {
        table.entries().any(|entry| self.belongs_to_desktop(entry))
    }

    /// Claude Desktop's main process, the one that owns its window and can be asked to quit.
    pub fn main_pids(&self, table: &ProcessTable) -> Vec<u32> {
        table
            .entries()
            .filter(|entry| entry.is_program(CLAUDE_PROGRAM))
            .filter(|entry| self.program.contains(&entry.executable))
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
        let mut pids: Vec<u32> = table
            .entries()
            .filter(|entry| entry.pid != own_pid)
            .filter(|entry| is_claude_code(entry))
            .filter(|entry| !self.belongs_to_desktop(entry))
            .map(|entry| entry.pid)
            .collect();
        pids.sort_unstable();
        pids
    }

    fn descends_from_desktop(&self, table: &ProcessTable, pid: u32) -> bool {
        table
            .ancestors(pid)
            .any(|entry| self.program.contains(&entry.executable))
    }
}

impl Processes for ClaudeProcesses {
    fn claude_code_sessions(&self) -> Result<Vec<u32>> {
        Ok(self.sessions(&ProcessTable::capture()?, std::process::id()))
    }

    fn started_by_desktop(&self) -> Result<bool> {
        Ok(self.descends_from_desktop(&ProcessTable::capture()?, std::process::id()))
    }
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
                .any(|argument| argument.replace('\\', "/").contains(NPM_PACKAGE))
    };
    entry.is_program(CLAUDE_PROGRAM) || native_install || npm_script()
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = r"C:\Program Files\WindowsApps\Claude_20.3155.1.0_x64__pzs8sxrjxfjjc\app";
    const DATA: &str = r"C:\Users\rider\AppData\Local\Claude-Data\claude_pzs8sxrjxfjjc";

    fn entry(pid: u32, parent: u32, executable: &str, arguments: &[&str]) -> ProcessEntry {
        ProcessEntry {
            pid,
            parent: Some(parent),
            started: u64::from(pid),
            executable: PathBuf::from(executable),
            arguments: arguments.iter().map(|&text| text.to_owned()).collect(),
        }
    }

    /// Claude Desktop with a terminal in it, and another terminal next to it.
    fn snapshot() -> Vec<ProcessEntry> {
        let app = |file: &str| format!(r"{APP}\{file}");
        let script =
            r"C:\Users\rider\AppData\Roaming\npm\node_modules\@anthropic-ai\claude-code\cli.js";
        vec![
            entry(400, 1, "", &[]),
            entry(450, 1, &app(r"resources\cowork-svc.exe"), &[]),
            entry(500, 1, &app("Claude.exe"), &["Claude.exe", "--startup"]),
            entry(
                501,
                500,
                &app("claude.exe"),
                &["claude.exe", "--type=renderer"],
            ),
            entry(
                503,
                500,
                &format!(r"{DATA}\claude-code\2.1.358\a\claude.exe"),
                &[],
            ),
            entry(504, 503, r"C:\Windows\System32\cmd.exe", &[]),
            entry(
                505,
                504,
                r"C:\Users\rider\AppData\Local\Yee-haw\yeehaw.exe",
                &[],
            ),
            entry(601, 1, r"C:\Windows\System32\cmd.exe", &[]),
            entry(
                602,
                601,
                r"C:\Program Files\nodejs\node.exe",
                &["node", script],
            ),
            entry(
                603,
                601,
                r"C:\Users\rider\.local\bin\claude.exe",
                &["claude"],
            ),
            entry(
                604,
                601,
                r"C:\Users\rider\.local\share\claude\versions\2.1.278",
                &[],
            ),
            entry(
                605,
                601,
                r"C:\Users\rider\AppData\Local\Yee-haw\yeehaw.exe",
                &[],
            ),
            entry(
                606,
                601,
                r"C:\Program Files\nodejs\node.exe",
                &["node", "server.js"],
            ),
        ]
    }

    fn processes() -> ClaudeProcesses {
        ClaudeProcesses {
            program: DesktopProgram::Package(super::super::install::PACKAGES[0]),
            data_dir: PathBuf::from(DATA),
        }
    }

    #[test]
    fn finds_terminal_sessions_of_every_install_kind_but_not_desktops_own() {
        let table = ProcessTable::of(snapshot());
        assert_eq!(processes().sessions(&table, 605), [602, 603, 604]);
    }

    #[test]
    fn only_the_main_process_is_asked_to_quit() {
        let table = ProcessTable::of(snapshot());
        assert_eq!(processes().main_pids(&table), [500]);
    }

    #[test]
    fn desktop_runs_until_its_helpers_and_its_claude_code_have_ended() {
        let running = |ended: &[u32]| {
            let left = snapshot()
                .into_iter()
                .filter(|entry| !ended.contains(&entry.pid));
            processes().is_desktop_running(&ProcessTable::of(left))
        };
        assert!(running(&[]));
        assert!(running(&[500]));
        assert!(running(&[500, 501]));
        // The service never ends, and must not be waited for.
        assert!(!running(&[500, 501, 503]));
    }

    #[test]
    fn detects_being_started_from_desktops_terminal() {
        let table = ProcessTable::of(snapshot());
        assert!(processes().descends_from_desktop(&table, 505));
        assert!(!processes().descends_from_desktop(&table, 605));
    }

    #[test]
    fn a_reused_process_number_is_not_a_parent() {
        let mut entries = snapshot();
        let shell = entries.iter_mut().find(|entry| entry.pid == 601).unwrap();
        // The program that opened this terminal has ended; Claude, started later, has its number.
        shell.parent = Some(500);
        shell.started = 499;
        let table = ProcessTable::of(entries);
        assert!(!processes().descends_from_desktop(&table, 605));
    }

    #[test]
    fn the_real_process_list_shows_this_process() {
        let table = ProcessTable::capture().unwrap();
        let own = &table.0[&std::process::id()];
        assert_eq!(own.executable, std::env::current_exe().unwrap());
        assert!(own.arguments[0].contains("yeehaw"));
        assert!(table.ancestors(own.pid).next().is_some());
    }
}

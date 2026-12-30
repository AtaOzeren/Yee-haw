//! A snapshot of running processes, on the systems where Yee-haw reads it through a library.

use crate::{Error, Result};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// What Linux adds to the path of a program that was updated while it runs.
const REPLACED_MARK: &str = " (deleted)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProcessEntry {
    pub pid: u32,
    pub parent: Option<u32>,
    /// In seconds; process numbers are used again, and this tells the owners apart.
    pub started: u64,
    /// Empty for processes of the system and of other users, which stay hidden.
    pub executable: PathBuf,
    pub arguments: Vec<String>,
}

impl ProcessEntry {
    pub fn is_program(&self, name: &str) -> bool {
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
                .without_tasks()
                .with_exe(UpdateKind::Always)
                .with_cmd(UpdateKind::Always),
        );
        Ok(Self::of(system.processes().values().map(|process| {
            ProcessEntry {
                pid: process.pid().as_u32(),
                parent: process.parent().map(Pid::as_u32),
                started: process.start_time(),
                executable: process.exe().map_or_else(PathBuf::new, program_path),
                arguments: process
                    .cmd()
                    .iter()
                    .map(|argument| argument.to_string_lossy().into_owned())
                    .collect(),
            }
        })))
    }

    pub fn of(entries: impl IntoIterator<Item = ProcessEntry>) -> Self {
        Self(
            entries
                .into_iter()
                .map(|entry| (entry.pid, entry))
                .collect(),
        )
    }

    pub fn entries(&self) -> impl Iterator<Item = &ProcessEntry> {
        self.0.values()
    }

    /// The process's parent, its parent's parent, and so on. A "parent" younger than its child
    /// got the number of one that has ended.
    pub fn ancestors(&self, pid: u32) -> impl Iterator<Item = &ProcessEntry> {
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

/// Processes started before an update of their program still count as that program.
fn program_path(executable: &Path) -> PathBuf {
    executable
        .to_str()
        .and_then(|path| path.strip_suffix(REPLACED_MARK))
        .map_or_else(|| executable.to_owned(), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_updated_program_keeps_its_path() {
        for path in [
            "/usr/lib/chatgpt/ChatGPT",
            "/usr/lib/chatgpt/ChatGPT (deleted)",
        ] {
            assert_eq!(
                program_path(Path::new(path)),
                Path::new("/usr/lib/chatgpt/ChatGPT")
            );
        }
    }

    #[test]
    fn a_reused_process_number_is_not_a_parent() {
        let entry = |pid, parent, started| ProcessEntry {
            pid,
            parent: Some(parent),
            started,
            executable: PathBuf::new(),
            arguments: Vec::new(),
        };
        // The program that started 601 has ended; 500, started later, has its number.
        let table = ProcessTable::of([entry(601, 500, 499), entry(500, 1, 500)]);
        assert_eq!(table.ancestors(601).count(), 0);
    }

    #[test]
    fn the_real_process_list_shows_this_process() {
        let table = ProcessTable::capture().unwrap();
        let own = &table.0[&std::process::id()];
        assert_eq!(own.executable, std::env::current_exe().unwrap());
        assert!(own.arguments[0].contains("yeehaw"));
        assert!(table.ancestors(own.pid).next().is_some());
    }

    /// Threads look like processes of their own on Linux, and would be counted as sessions.
    #[test]
    fn threads_are_not_processes() {
        let (stop, wait) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::spawn(move || wait.recv());
        let table = ProcessTable::capture().unwrap();
        let own_program = std::env::current_exe().unwrap();
        let count = table
            .entries()
            .filter(|entry| {
                entry.pid == std::process::id() || entry.parent == Some(std::process::id())
            })
            .filter(|entry| entry.executable == own_program)
            .count();
        assert_eq!(count, 1);
        drop(stop);
        thread.join().unwrap().unwrap_err();
    }
}

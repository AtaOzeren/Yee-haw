use super::tool_failure;
use crate::{Error, Locations, Result, platform::Processes};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
};

/// File names of the Claude Code binary for npm, Homebrew and native installs.
const CLAUDE_CODE_BINARIES: [&str; 2] = ["claude", "claude.exe"];
/// The native installer names each binary after its version, inside this folder.
const NATIVE_INSTALL_FOLDER: [&str; 2] = ["claude", "versions"];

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

/// Finds Claude Desktop's processes and Claude Code sessions.
#[derive(Debug, Clone)]
pub(super) struct ClaudeProcesses {
    desktop_app_dir: PathBuf,
    /// Desktop runs its own copy of Claude Code from inside its data folder.
    desktop_data_dir: PathBuf,
}

impl ClaudeProcesses {
    pub fn new(locations: &Locations) -> Self {
        Self {
            desktop_app_dir: locations.desktop_app_dir.clone(),
            desktop_data_dir: locations.desktop_data_dir.clone(),
        }
    }

    fn belongs_to_desktop(&self, executable: &Path) -> bool {
        executable.starts_with(&self.desktop_app_dir)
            || executable.starts_with(&self.desktop_data_dir)
    }

    pub fn desktop_pids(&self, table: &ProcessTable) -> Vec<u32> {
        table
            .entries()
            .filter(|entry| self.belongs_to_desktop(&entry.executable))
            .map(|entry| entry.pid)
            .collect()
    }

    fn sessions(&self, table: &ProcessTable, own_pid: u32) -> Vec<u32> {
        let mut pids: Vec<u32> = table
            .entries()
            .filter(|entry| entry.pid != own_pid)
            .filter(|entry| is_claude_code(&entry.executable))
            .filter(|entry| !self.belongs_to_desktop(&entry.executable))
            .map(|entry| entry.pid)
            .collect();
        pids.sort_unstable();
        pids
    }

    fn descends_from_desktop(&self, table: &ProcessTable, pid: u32) -> bool {
        table
            .ancestors(pid)
            .any(|entry| entry.executable.starts_with(&self.desktop_app_dir))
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
";

    fn processes() -> ClaudeProcesses {
        ClaudeProcesses {
            desktop_app_dir: PathBuf::from("/Applications/Claude.app"),
            desktop_data_dir: PathBuf::from("/Users/rider/Library/Application Support/Claude"),
        }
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
}

use super::install::{DesktopProgram, is_inside};
use crate::{
    Locations, Result, Service,
    platform::{
        Processes,
        process_table::{ProcessEntry, ProcessTable},
    },
};
use std::path::PathBuf;

/// Claude Desktop and Claude Code both use this name; only the folder tells them apart.
const CLAUDE_PROGRAM: &str = "claude.exe";
/// Claude's virtual machine service. Windows keeps it running when Claude quits.
const SERVICE_PROGRAM: &str = "cowork-svc.exe";
const CHATGPT_PROGRAM: &str = "ChatGPT.exe";
/// Codex is the same program everywhere, also inside npm's package and the editor extensions.
const CODEX_PROGRAM: &str = "codex.exe";
/// ChatGPT runs its own Codex from a copy in here, inside `%LOCALAPPDATA%`.
const CHATGPT_RUNTIME_FOLDER: &str = r"OpenAI\Codex";
/// Electron and Chromium mark every process but the main one with its job.
const HELPER_ARGUMENT: &str = "--type=";
/// The apps' crash reporters: programs of their own, or the app with this job. A program the app
/// left running can keep them alive long after the app has quit.
const CRASH_REPORTERS: [&str; 2] = [
    "browser_crashpad_handler.exe",
    "chrome_crashpad_handler.exe",
];
const CRASH_REPORTER_ARGUMENT: &str = "--type=crashpad-handler";
/// Older npm versions of Claude Code run as a script inside Node.js.
const NODE_PROGRAM: &str = "node.exe";
const NPM_PACKAGE: &str = "/@anthropic-ai/claude-code/";
/// The native installer names each binary after its version, inside this folder.
const NATIVE_INSTALL_FOLDER: &str = r"claude\versions";

/// Finds the processes of a service's desktop app and the sessions of its command line tool.
#[derive(Debug, Clone)]
pub(super) struct ServiceProcesses {
    service: Service,
    program: Option<DesktopProgram>,
    /// The apps also run programs from outside their own files: Claude Desktop its own copy of
    /// Claude Code from its data folder, ChatGPT its own copy of Codex.
    program_dirs: Vec<PathBuf>,
}

impl ServiceProcesses {
    pub fn new(locations: &Locations) -> Self {
        let mut program_dirs = vec![locations.desktop_data_dir.clone()];
        if let (Service::ChatGpt, Some(local)) = (
            locations.service,
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        ) {
            program_dirs.push(local.join(CHATGPT_RUNTIME_FOLDER));
            if let Some(DesktopProgram::Package(package)) = &locations.desktop_program {
                // Where Windows really puts what the package writes there.
                program_dirs.push(
                    package
                        .local_cache(&local)
                        .join("Local")
                        .join(CHATGPT_RUNTIME_FOLDER),
                );
            }
        }
        Self {
            service: locations.service,
            program: locations.desktop_program.clone(),
            program_dirs,
        }
    }

    pub fn service(&self) -> Service {
        self.service
    }

    fn is_in_app(&self, entry: &ProcessEntry) -> bool {
        self.program
            .as_ref()
            .is_some_and(|program| program.contains(&entry.executable))
    }

    fn belongs_to_desktop(&self, entry: &ProcessEntry) -> bool {
        !entry.is_program(SERVICE_PROGRAM)
            && (self.is_in_app(entry)
                || self
                    .program_dirs
                    .iter()
                    .any(|folder| is_inside(&entry.executable, folder)))
    }

    pub fn is_desktop_running(&self, table: &ProcessTable) -> bool {
        table
            .entries()
            .filter(|entry| !is_crash_reporter(entry))
            .any(|entry| self.belongs_to_desktop(entry))
    }

    /// The desktop app's main process, the one that owns its window and can be asked to quit.
    pub fn main_pids(&self, table: &ProcessTable) -> Vec<u32> {
        let main_program = match self.service {
            Service::Claude => CLAUDE_PROGRAM,
            Service::ChatGpt => CHATGPT_PROGRAM,
        };
        table
            .entries()
            .filter(|entry| entry.is_program(main_program))
            .filter(|entry| self.is_in_app(entry))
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

    /// Windows itself refuses to move a folder that is in use.
    fn is_unknown_copy_running(&self) -> Result<bool> {
        Ok(false)
    }
}

fn is_crash_reporter(entry: &ProcessEntry) -> bool {
    CRASH_REPORTERS.iter().any(|name| entry.is_program(name))
        || entry
            .arguments
            .iter()
            .any(|argument| argument == CRASH_REPORTER_ARGUMENT)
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

fn is_codex(entry: &ProcessEntry) -> bool {
    entry.is_program(CODEX_PROGRAM)
}

#[cfg(test)]
mod tests {
    use super::{
        super::install::{CHATGPT_PACKAGE, CLAUDE_PACKAGE},
        *,
    };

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

    fn processes() -> ServiceProcesses {
        ServiceProcesses {
            service: Service::Claude,
            program: Some(DesktopProgram::Package(CLAUDE_PACKAGE)),
            program_dirs: vec![PathBuf::from(DATA)],
        }
    }

    const CHATGPT_APP: &str =
        r"C:\Program Files\WindowsApps\OpenAI.Codex_26.1215.5372.0_x64__2p2nqsd0c76g0\app";
    const CHATGPT_RUNTIME: &str = r"C:\Users\rider\AppData\Local\OpenAI\Codex";

    fn chatgpt_processes() -> ServiceProcesses {
        ServiceProcesses {
            service: Service::ChatGpt,
            program: Some(DesktopProgram::Package(CHATGPT_PACKAGE)),
            program_dirs: vec![PathBuf::from(CHATGPT_RUNTIME)],
        }
    }

    /// ChatGPT with its own Codex, and Codex in a terminal and in an editor.
    fn chatgpt_snapshot() -> ProcessTable {
        let app = |file: &str| format!(r"{CHATGPT_APP}\{file}");
        ProcessTable::of([
            entry(700, 1, &app("ChatGPT.exe"), &["ChatGPT.exe"]),
            entry(
                701,
                700,
                &app("ChatGPT.exe"),
                &["ChatGPT.exe", "--type=gpu-process"],
            ),
            entry(
                702,
                700,
                &app(r"resources\codex.exe"),
                &["codex", "app-server"],
            ),
            entry(
                703,
                700,
                &format!(r"{CHATGPT_RUNTIME}\bin\0123456789abcdef\codex.exe"),
                &["codex", "app-server"],
            ),
            entry(800, 1, r"C:\Users\rider\AppData\Roaming\npm\codex.exe", &[]),
            entry(
                801,
                1,
                r"C:\Users\rider\.vscode\extensions\openai.chatgpt\bin\windows-x86_64\codex.exe",
                &["codex", "app-server"],
            ),
        ])
    }

    #[test]
    fn chatgpts_own_codex_is_not_a_session() {
        let table = chatgpt_snapshot();
        assert_eq!(chatgpt_processes().sessions(&table, 1), [800, 801]);
        assert!(chatgpt_processes().is_desktop_running(&table));
    }

    #[test]
    fn a_crash_reporter_left_behind_is_not_waited_for() {
        let path = |file: &str| format!(r"{CHATGPT_APP}\{file}");
        let running = |entry| chatgpt_processes().is_desktop_running(&ProcessTable::of([entry]));
        assert!(!running(entry(
            710,
            1,
            &path("browser_crashpad_handler.exe"),
            &[]
        )));
        assert!(!running(entry(
            711,
            1,
            &path("ChatGPT.exe"),
            &["ChatGPT.exe", "--type=crashpad-handler", "--no-rate-limit"],
        )));
        assert!(running(entry(712, 1, &path("ChatGPT.exe"), &[])));
    }

    #[test]
    fn only_chatgpts_main_process_is_asked_to_quit() {
        assert_eq!(chatgpt_processes().main_pids(&chatgpt_snapshot()), [700]);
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
}

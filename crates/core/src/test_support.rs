//! Fakes for the operating system, so switching can be tested in a temporary folder.

use crate::{
    Error, Locations, Result, Service,
    chats::{ChatId, Message},
    fs_util,
    platform::{
        ChatToImport, CodexChats, CodexThread, DesktopApp, DesktopProgram, Processes, Recycler,
        SecretItem, SecretStore, System,
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

pub(crate) struct TestLocations {
    _root: tempfile::TempDir,
    pub locations: Locations,
}

impl TestLocations {
    pub fn new() -> Self {
        Self::of(Service::Claude)
    }

    pub fn of(service: Service) -> Self {
        let root = tempfile::tempdir().unwrap();
        let base = fs_util::resolved(root.path());
        let support_dir = base.join("Application Support");
        let trash_dir = base.join("Trash");
        fs::create_dir_all(&support_dir).unwrap();
        fs::create_dir_all(&trash_dir).unwrap();
        let locations = Locations {
            service,
            desktop_program: Some(DesktopProgram::in_folder(
                base.join("Programs").join(service.name()),
            )),
            desktop_data_dir: support_dir.join(match service {
                Service::Claude => "Claude",
                Service::ChatGpt => "Codex",
            }),
            yeehaw_dir: support_dir.join("Yee-haw"),
            support_dir,
            claude_code_config_file: base.join(".claude.json"),
            claude_code_credentials: SecretItem {
                service: "Claude Code-credentials".to_owned(),
                account: "tester".to_owned(),
            },
            claude_code_projects_dir: base.join(".claude/projects"),
            codex_home: base.join(".codex"),
            keychain_account: "tester".to_owned(),
            bin_dir: base.join("bin"),
            trash_dir,
            executable: base.join("release/yeehaw"),
        };
        Self {
            _root: root,
            locations,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FailureMode {
    Once,
    Always,
}

#[derive(Clone, Default)]
pub(crate) struct FakeSecrets {
    items: Rc<RefCell<HashMap<SecretItem, String>>>,
    failing_service: Rc<RefCell<Option<(String, FailureMode)>>>,
    size_limit: Rc<Cell<Option<usize>>>,
}

impl FakeSecrets {
    pub fn get(&self, item: &SecretItem) -> Option<String> {
        self.items.borrow().get(item).cloned()
    }

    pub fn set(&self, item: &SecretItem, value: &str) {
        self.items
            .borrow_mut()
            .insert(item.clone(), value.to_owned());
    }

    /// Every stored value, whatever its item.
    pub fn values(&self) -> Vec<String> {
        self.items.borrow().values().cloned().collect()
    }

    pub fn limit_size(&self, bytes: usize) {
        self.size_limit.set(Some(bytes));
    }

    pub fn fail_writes_to(&self, service: &str) {
        *self.failing_service.borrow_mut() = Some((service.to_owned(), FailureMode::Always));
    }

    pub fn fail_next_write_to(&self, service: &str) {
        *self.failing_service.borrow_mut() = Some((service.to_owned(), FailureMode::Once));
    }

    fn take_failure(&self, item: &SecretItem) -> bool {
        let mut failing = self.failing_service.borrow_mut();
        let Some((service, mode)) = failing.clone() else {
            return false;
        };
        if service != item.service {
            return false;
        }
        if mode == FailureMode::Once {
            *failing = None;
        }
        true
    }
}

impl SecretStore for FakeSecrets {
    fn read(&self, item: &SecretItem) -> Result<Option<String>> {
        Ok(self.get(item))
    }

    fn write(&self, item: &SecretItem, value: &str) -> Result<()> {
        if self.take_failure(item) {
            return Err(Error::Tool {
                tool: "security".to_owned(),
                message: format!("writing {} failed", item.service),
            });
        }
        self.set(item, value);
        Ok(())
    }

    fn delete(&self, item: &SecretItem) -> Result<()> {
        self.items.borrow_mut().remove(item);
        Ok(())
    }

    fn check_fits(&self, _item: &SecretItem, value: &str) -> Result<()> {
        if self
            .size_limit
            .get()
            .is_some_and(|limit| value.len() > limit)
        {
            return Err(Error::Inconsistent("the login is too large".to_owned()));
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
pub(crate) struct FakeDesktop {
    calls: Rc<RefCell<Vec<&'static str>>>,
    links: Rc<RefCell<Vec<String>>>,
    without_links: Rc<Cell<bool>>,
    launch_fails: Rc<Cell<bool>>,
}

impl FakeDesktop {
    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.borrow().clone()
    }

    /// The links the app was asked to open.
    pub fn links(&self) -> Vec<String> {
        self.links.borrow().clone()
    }

    pub fn refuse_links(&self) {
        self.without_links.set(true);
    }

    pub fn fail_launches(&self) {
        self.launch_fails.set(true);
    }

    fn start(&self) -> Result<()> {
        if self.launch_fails.get() {
            return Err(Error::Tool {
                tool: "open".to_owned(),
                message: "the app did not start".to_owned(),
            });
        }
        Ok(())
    }
}

impl DesktopApp for FakeDesktop {
    fn quit(&self) -> Result<()> {
        self.calls.borrow_mut().push("quit");
        Ok(())
    }

    fn launch(&self) -> Result<()> {
        self.calls.borrow_mut().push("launch");
        self.start()
    }

    fn can_open_links(&self) -> bool {
        !self.without_links.get()
    }

    fn open_link(&self, link: &str) -> Result<()> {
        self.calls.borrow_mut().push("open link");
        self.links.borrow_mut().push(link.to_owned());
        self.start()
    }
}

#[derive(Clone, Default)]
pub(crate) struct FakeProcesses {
    sessions: Rc<RefCell<Vec<u32>>>,
    unknown_copy_runs: Rc<Cell<bool>>,
}

impl FakeProcesses {
    pub fn run_unknown_copy(&self, runs: bool) {
        self.unknown_copy_runs.set(runs);
    }

    pub fn set_sessions(&self, pids: &[u32]) {
        *self.sessions.borrow_mut() = pids.to_vec();
    }
}

impl Processes for FakeProcesses {
    fn cli_sessions(&self) -> Result<Vec<u32>> {
        Ok(self.sessions.borrow().clone())
    }

    fn started_by_desktop(&self) -> Result<bool> {
        Ok(false)
    }

    fn is_unknown_copy_running(&self) -> Result<bool> {
        Ok(self.unknown_copy_runs.get())
    }
}

/// Takes every chat as the thread `thread`, or none without one, and has these chats of its own.
#[derive(Clone, Default)]
pub(crate) struct FakeCodex {
    thread: Option<ChatId>,
    threads: Vec<CodexThread>,
    messages: Vec<Message>,
    imported: Rc<RefCell<Vec<(PathBuf, PathBuf, String)>>>,
}

impl FakeCodex {
    pub fn taking_chats_as(thread: ChatId) -> Self {
        Self {
            thread: Some(thread),
            ..Self::default()
        }
    }

    pub fn listing(threads: Vec<CodexThread>) -> Self {
        Self {
            threads,
            ..Self::default()
        }
    }

    /// Every one of its chats consists of these messages.
    pub fn saying(messages: Vec<Message>) -> Self {
        Self {
            messages,
            ..Self::default()
        }
    }

    /// Transcript, folder and title of every chat.
    pub fn imported(&self) -> Vec<(PathBuf, PathBuf, String)> {
        self.imported.borrow().clone()
    }
}

impl CodexChats for FakeCodex {
    fn check_found(&self) -> Result<()> {
        Ok(())
    }

    fn import(&self, chat: &ChatToImport) -> Result<ChatId> {
        self.imported.borrow_mut().push((
            chat.transcript.to_owned(),
            chat.folder.to_owned(),
            chat.title.to_owned(),
        ));
        self.thread
            .ok_or_else(|| Error::ChatNotTaken(chat.title.to_owned()))
    }

    fn threads(&self) -> Result<Vec<CodexThread>> {
        Ok(self.threads.clone())
    }

    fn messages(&self, _thread: ChatId) -> Result<Vec<Message>> {
        Ok(self.messages.clone())
    }
}

/// A Recycle Bin that either takes everything or nothing.
#[derive(Clone, Copy)]
pub(crate) enum FakeRecycler {
    Takes,
    Refuses,
}

impl Recycler for FakeRecycler {
    fn recycle(&self, folder: &Path) -> Result<()> {
        match self {
            Self::Takes => fs::remove_dir_all(folder).map_err(Error::io_at("recycling", folder)),
            Self::Refuses => Err(Error::Inconsistent("the bin is full".to_owned())),
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct FakeSystem {
    pub secrets: FakeSecrets,
    pub desktop: FakeDesktop,
    /// Only the command line tool is on this computer.
    pub without_desktop: bool,
    pub processes: FakeProcesses,
    pub codex: Option<FakeCodex>,
    pub recycler: Option<FakeRecycler>,
}

impl FakeSystem {
    pub fn system(&self) -> System {
        System {
            secrets: Box::new(self.secrets.clone()),
            desktop: (!self.without_desktop)
                .then(|| Box::new(self.desktop.clone()) as Box<dyn DesktopApp>),
            processes: Box::new(self.processes.clone()),
            codex: self
                .codex
                .clone()
                .map(|codex| Box::new(codex) as Box<dyn CodexChats>),
            recycler: self
                .recycler
                .map(|recycler| Box::new(recycler) as Box<dyn Recycler>),
        }
    }
}

//! Fakes for the operating system, so switching can be tested in a temporary folder.

use crate::{
    Error, Locations, Result,
    platform::{DesktopApp, Processes, Recycler, SecretItem, SecretStore, System},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fs,
    path::Path,
    rc::Rc,
};

pub(crate) struct TestLocations {
    _root: tempfile::TempDir,
    pub locations: Locations,
}

impl TestLocations {
    pub fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().to_path_buf();
        let support_dir = base.join("Application Support");
        let trash_dir = base.join("Trash");
        fs::create_dir_all(&support_dir).unwrap();
        fs::create_dir_all(&trash_dir).unwrap();
        let locations = Locations {
            #[cfg(not(windows))]
            desktop_app_dir: base.join("Applications/Claude.app"),
            #[cfg(windows)]
            desktop_program: crate::platform::DesktopProgram::Folder(base.join("Programs/Claude")),
            desktop_data_dir: support_dir.join("Claude"),
            yeehaw_dir: support_dir.join("Yee-haw"),
            support_dir,
            claude_code_config_file: base.join(".claude.json"),
            claude_code_credentials: SecretItem {
                service: "Claude Code-credentials".to_owned(),
                account: "tester".to_owned(),
            },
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
    launch_fails: Rc<Cell<bool>>,
}

impl FakeDesktop {
    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.borrow().clone()
    }

    pub fn fail_launches(&self) {
        self.launch_fails.set(true);
    }
}

impl DesktopApp for FakeDesktop {
    fn quit(&self) -> Result<()> {
        self.calls.borrow_mut().push("quit");
        Ok(())
    }

    fn launch(&self) -> Result<()> {
        self.calls.borrow_mut().push("launch");
        if self.launch_fails.get() {
            return Err(Error::Tool {
                tool: "open".to_owned(),
                message: "Claude Desktop did not start".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
pub(crate) struct FakeProcesses {
    sessions: Rc<RefCell<Vec<u32>>>,
}

impl FakeProcesses {
    pub fn set_sessions(&self, pids: &[u32]) {
        *self.sessions.borrow_mut() = pids.to_vec();
    }
}

impl Processes for FakeProcesses {
    fn claude_code_sessions(&self) -> Result<Vec<u32>> {
        Ok(self.sessions.borrow().clone())
    }

    fn started_by_desktop(&self) -> Result<bool> {
        Ok(false)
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
    pub processes: FakeProcesses,
    pub recycler: Option<FakeRecycler>,
}

impl FakeSystem {
    pub fn system(&self) -> System {
        System {
            secrets: Box::new(self.secrets.clone()),
            desktop: Box::new(self.desktop.clone()),
            processes: Box::new(self.processes.clone()),
            recycler: self
                .recycler
                .map(|recycler| Box::new(recycler) as Box<dyn Recycler>),
        }
    }
}

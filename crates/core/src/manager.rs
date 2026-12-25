//! The operations the CLI and the menu bar app offer, each one complete: it takes the lock,
//! keeps the registry, the folders, the Keychain and the account commands in step, and undoes
//! its own changes when it fails halfway.

use crate::{
    Error, Locations, Result,
    accounts::{Account, AccountId, AccountRequest, Avatar, DisplayName, Registry},
    binding::StorageBinding,
    claude_code::{self, ClaudeCodeTarget},
    commands::{CommandLinks, LinkReport},
    desktop::DesktopTarget,
    fs_util,
    legacy::LegacySetup,
    lock::SwitchLock,
    platform::System,
    switcher::Switch,
    target::SwitchPlan,
};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupState {
    Ready,
    /// A claude-switch setup is waiting to be imported.
    LegacyFound,
    /// Nothing is set up yet.
    Fresh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// A display name (case ignored) or a command name.
    Account(String),
    /// The name after `yeehaw-claude-`.
    Command(String),
    Previous,
}

/// What to do when Claude Code sessions are running: they keep the old login in memory and may
/// write it back to the Keychain when they refresh it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPolicy {
    Refuse,
    Allow,
}

#[derive(Debug, Clone)]
pub struct SwitchRequest {
    pub destination: Destination,
    pub running_sessions: SessionPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchOutcome {
    Switched {
        from: Account,
        to: Account,
        /// The switch is complete even when Claude Desktop then fails to start.
        relaunch_error: Option<String>,
    },
    AlreadyActive(Account),
}

#[derive(Debug, Clone)]
pub struct AccountSummary {
    pub account: Account,
    pub active: bool,
    pub claude_code_email: Option<String>,
    /// Whether Claude Desktop already has data for the account (it was logged in before).
    pub has_desktop_data: bool,
}

#[derive(Debug)]
pub struct AccountChange {
    pub account: Account,
    pub links: LinkReport,
}

/// A new name and look for an account, saved together.
#[derive(Debug, Clone)]
pub struct AccountEdit {
    pub request: AccountRequest,
    pub avatar: Avatar,
}

#[derive(Debug)]
pub struct RemovedAccount {
    pub account: Account,
    pub data: RemovedData,
    pub links: LinkReport,
}

/// Where the stored data of a removed account went.
#[derive(Debug, PartialEq, Eq)]
pub enum RemovedData {
    /// The account had none.
    Nothing,
    /// It is in this folder in the Trash.
    Trashed(PathBuf),
    /// It is in the Recycle Bin, which has no folder to show.
    Recycled,
    /// The Recycle Bin did not take it, so Yee-haw kept it in this folder.
    Kept { folder: PathBuf, reason: String },
}

#[derive(Debug)]
pub struct ImportReport {
    pub accounts: Vec<Account>,
    pub active: Account,
    /// The account the current Claude Code login was given to, if Claude Code was logged in.
    pub claude_code_owner: Option<Account>,
    pub links: LinkReport,
}

#[derive(Debug, Default)]
pub struct DoctorReport {
    pub problems: Vec<String>,
    pub links: Option<LinkReport>,
}

/// Questions only the user can answer while setting up.
pub trait SetupQuestions {
    /// claude-switch left no marker: which name has the account that is logged in now?
    fn active_account_name(&self, stored_names: &[String]) -> Result<String>;
    /// Claude Code and Claude Desktop may be logged into different Claude accounts.
    fn claude_code_owner(&self, question: &OwnerQuestion) -> Result<AccountId>;
    /// Moving the Claude Code login away while sessions run lets them save it back.
    fn allow_running_sessions(&self, count: usize) -> Result<bool>;
}

pub struct OwnerQuestion<'a> {
    pub email: &'a str,
    pub accounts: &'a [Account],
    pub active: AccountId,
}

pub struct AccountManager {
    locations: Locations,
    system: System,
}

impl AccountManager {
    pub fn new(locations: Locations, system: System) -> Self {
        Self { locations, system }
    }

    pub fn locations(&self) -> &Locations {
        &self.locations
    }

    pub fn setup_state(&self) -> Result<SetupState> {
        if Registry::load(&self.locations.registry_file())?.is_some() {
            Ok(SetupState::Ready)
        } else if LegacySetup::detect(&self.locations)?.is_some() {
            Ok(SetupState::LegacyFound)
        } else {
            Ok(SetupState::Fresh)
        }
    }

    /// Names the account that is logged in now; Claude Desktop and Claude Code stay as they are.
    pub fn init(&self, request: AccountRequest) -> Result<AccountChange> {
        let _lock = self.lock()?;
        match self.setup_state()? {
            SetupState::Ready => return Err(Error::AlreadyInitialized),
            SetupState::LegacyFound => return Err(Error::LegacySetupFound),
            SetupState::Fresh => {}
        }
        let registry = Registry::new(request);
        let links = self.save_and_sync(&registry)?;
        StorageBinding::record(&self.locations)?;
        Ok(AccountChange {
            account: registry.active().clone(),
            links,
        })
    }

    /// Takes over a claude-switch setup without anyone logging in again.
    pub fn import(&self, questions: &dyn SetupQuestions) -> Result<ImportReport> {
        let _lock = self.lock()?;
        if Registry::load(&self.locations.registry_file())?.is_some() {
            return Err(Error::AlreadyInitialized);
        }
        let legacy = LegacySetup::detect(&self.locations)?.ok_or(Error::NoLegacySetup)?;
        let (mut registry, moves) = self.registry_from_legacy(&legacy, questions)?;
        let owner = self.claude_code_owner(&registry, questions)?;
        if owner
            .as_ref()
            .is_some_and(|owner| owner.id != registry.active().id)
        {
            self.confirm_running_sessions(questions)?;
        }

        move_folders(&moves)?;
        if let Err(cause) = self.commit_import(&mut registry, owner.as_ref()) {
            return Err(match undo_moves(&moves) {
                Ok(()) => cause,
                Err(undo) => Error::RollbackFailed {
                    cause: Box::new(cause),
                    undo: Box::new(undo),
                },
            });
        }
        StorageBinding::record(&self.locations)?;
        let links = self.links().sync(registry.accounts())?;
        Ok(ImportReport {
            accounts: registry.accounts().to_vec(),
            active: registry.active().clone(),
            claude_code_owner: owner,
            links,
        })
    }

    pub fn add(&self, request: AccountRequest) -> Result<AccountChange> {
        let _lock = self.lock()?;
        let mut registry = self.load()?;
        let account = registry.add(request)?;
        let links = self.save_and_sync(&registry)?;
        Ok(AccountChange { account, links })
    }

    pub fn rename(&self, query: &str, request: AccountRequest) -> Result<AccountChange> {
        let _lock = self.lock()?;
        let mut registry = self.load()?;
        let id = registry.find(query)?.id;
        let account = registry.rename(id, request)?;
        let links = self.save_and_sync(&registry)?;
        Ok(AccountChange { account, links })
    }

    /// Renames the account and changes its look in one save. An unchanged name is left alone,
    /// so a command name chosen with `--command` survives a change of look.
    pub fn edit(&self, query: &str, edit: AccountEdit) -> Result<AccountChange> {
        let _lock = self.lock()?;
        let mut registry = self.load()?;
        let current = registry.find(query)?.clone();
        if current.name != edit.request.name {
            registry.rename(current.id, edit.request)?;
        }
        let account = registry.set_avatar(current.id, edit.avatar)?;
        let links = self.save_and_sync(&registry)?;
        Ok(AccountChange { account, links })
    }

    /// Moves the account's stored data to the Trash, forgets the account, and only then deletes
    /// its saved Claude Code login, the one step that cannot be undone (logging in regains it).
    pub fn remove(&self, query: &str) -> Result<RemovedAccount> {
        let _lock = self.lock()?;
        let mut registry = self.load()?;
        let id = registry.find(query)?.id;
        let account = registry.remove(id)?;

        let account_dir = self.locations.account_dir(id);
        let trashed = if fs_util::exists(&account_dir) {
            let preferred = self
                .locations
                .trash_dir
                .join(format!("Yee-haw {}", account.name));
            Some(fs_util::move_to_free_name(&account_dir, &preferred)?)
        } else {
            None
        };
        if let Err(cause) = registry.save(&self.locations.registry_file()) {
            return Err(match &trashed {
                Some(trashed) => match fs_util::rename(trashed, &account_dir) {
                    Ok(()) => cause,
                    Err(undo) => Error::RollbackFailed {
                        cause: Box::new(cause),
                        undo: Box::new(undo),
                    },
                },
                None => cause,
            });
        }
        self.system
            .secrets
            .delete(&self.locations.claude_code_login_item(id))?;
        let links = self.links().sync(registry.accounts())?;
        Ok(RemovedAccount {
            account,
            data: trashed.map_or(RemovedData::Nothing, |folder| self.recycle(folder)),
            links,
        })
    }

    /// The last step of a removal, because nothing can be taken back from the Recycle Bin.
    fn recycle(&self, folder: PathBuf) -> RemovedData {
        let Some(recycler) = &self.system.recycler else {
            return RemovedData::Trashed(folder);
        };
        match recycler.recycle(&folder) {
            Ok(()) => RemovedData::Recycled,
            Err(error) => RemovedData::Kept {
                folder,
                reason: error.to_string(),
            },
        }
    }

    pub fn summaries(&self) -> Result<Vec<AccountSummary>> {
        let registry = self.load()?;
        let code = self.code_target();
        registry
            .accounts()
            .iter()
            .map(|account| {
                let active = account.id == registry.active().id;
                let (profile, desktop_data) = if active {
                    (
                        code.active_profile()?,
                        self.locations.desktop_data_dir.clone(),
                    )
                } else {
                    (
                        code.stored_profile(account.id)?,
                        self.locations.desktop_stash(account.id),
                    )
                };
                Ok(AccountSummary {
                    account: account.clone(),
                    active,
                    claude_code_email: profile
                        .as_ref()
                        .and_then(claude_code::email)
                        .map(str::to_owned),
                    has_desktop_data: fs_util::exists(&desktop_data),
                })
            })
            .collect()
    }

    pub fn resolve(&self, destination: &Destination) -> Result<Account> {
        resolve_in(&self.load()?, destination).cloned()
    }

    pub fn active_account(&self) -> Result<Account> {
        Ok(self.load()?.active().clone())
    }

    /// The Claude account Claude Code is logged into now, as shown to someone setting up.
    pub fn claude_code_email(&self) -> Result<Option<String>> {
        Ok(self
            .code_target()
            .active_profile()?
            .as_ref()
            .and_then(claude_code::email)
            .map(str::to_owned))
    }

    pub fn running_claude_code_sessions(&self) -> Result<Vec<u32>> {
        self.system.processes.claude_code_sessions()
    }

    pub fn started_by_desktop(&self) -> Result<bool> {
        self.system.processes.started_by_desktop()
    }

    /// Quits Claude Desktop, switches both Claude Desktop and Claude Code, and starts Claude
    /// Desktop again, as the new account or, after a failure, as the old one.
    pub fn switch(&self, request: &SwitchRequest) -> Result<SwitchOutcome> {
        let _lock = self.lock()?;
        let mut registry = self.load()?;
        let target = resolve_in(&registry, &request.destination)?.clone();
        let current = registry.active().clone();
        if target.id == current.id {
            self.system.desktop.launch()?;
            return Ok(SwitchOutcome::AlreadyActive(target));
        }
        if request.running_sessions == SessionPolicy::Refuse {
            let sessions = self.running_claude_code_sessions()?;
            if !sessions.is_empty() {
                return Err(Error::ClaudeCodeRunning(sessions.len()));
            }
        }

        let desktop = DesktopTarget::new(&self.locations);
        let code = self.code_target();
        let plan = SwitchPlan {
            from: &current,
            to: &target,
        };
        let checked = Switch::new(vec![&desktop, &code], plan).check()?;
        self.system.desktop.quit()?;
        let registry_file = self.locations.registry_file();
        let switched = checked.run(|| {
            registry.mark_active(target.id)?;
            registry.save(&registry_file)
        });
        match switched {
            Ok(()) => Ok(SwitchOutcome::Switched {
                from: current,
                to: target,
                relaunch_error: self
                    .system
                    .desktop
                    .launch()
                    .err()
                    .map(|error| error.to_string()),
            }),
            Err(error @ Error::RolledBack { .. }) => match self.system.desktop.launch() {
                Ok(()) => Err(error),
                Err(launch) => Err(Error::Inconsistent(format!(
                    "{error}; Claude Desktop could not be started again: {launch}"
                ))),
            },
            // Starting Claude now would create an empty data folder in the way of a manual fix.
            Err(error) => Err(error),
        }
    }

    /// Finds problems and repairs the account commands.
    pub fn doctor(&self) -> Result<DoctorReport> {
        let _lock = self.lock()?;
        let Some(registry) = Registry::load(&self.locations.registry_file())? else {
            let problem = match self.setup_state()? {
                SetupState::LegacyFound => Error::LegacySetupFound,
                _ => Error::NotInitialized,
            };
            return Ok(DoctorReport {
                problems: vec![problem.to_string()],
                links: None,
            });
        };
        let mut problems = Vec::new();
        let active = registry.active();
        let active_stash = self.locations.desktop_stash(active.id);
        if fs_util::exists(&active_stash) {
            problems.push(format!(
                "'{}' is in use, yet its Claude Desktop data is also stored in {}",
                active.name,
                active_stash.display()
            ));
        }
        if let Some(legacy) = LegacySetup::detect(&self.locations)?
            && !legacy.stored.is_empty()
        {
            problems.push(format!(
                "claude-switch folders exist again ({}); the old script must not be used alongside Yee-haw",
                legacy.stored_names().join(", ")
            ));
        }
        let links = self.links().sync(registry.accounts())?;
        for name in &links.blocked {
            problems.push(format!("{name} is taken by a file Yee-haw did not create"));
        }
        Ok(DoctorReport {
            problems,
            links: Some(links),
        })
    }

    fn lock(&self) -> Result<SwitchLock> {
        SwitchLock::acquire(&self.locations.lock_file())
    }

    fn load(&self) -> Result<Registry> {
        let registry =
            Registry::load(&self.locations.registry_file())?.ok_or(Error::NotInitialized)?;
        StorageBinding::verify(&self.locations)?;
        Ok(registry)
    }

    fn confirm_running_sessions(&self, questions: &dyn SetupQuestions) -> Result<()> {
        let sessions = self.running_claude_code_sessions()?;
        if sessions.is_empty() || questions.allow_running_sessions(sessions.len())? {
            Ok(())
        } else {
            Err(Error::ClaudeCodeRunning(sessions.len()))
        }
    }

    fn save_and_sync(&self, registry: &Registry) -> Result<LinkReport> {
        registry.save(&self.locations.registry_file())?;
        self.links().sync(registry.accounts())
    }

    fn links(&self) -> CommandLinks<'_> {
        CommandLinks::new(&self.locations.bin_dir, &self.locations.executable)
    }

    fn code_target(&self) -> ClaudeCodeTarget<'_> {
        ClaudeCodeTarget::new(self.system.secrets.as_ref(), &self.locations)
    }

    /// Builds the registry and lists which claude-switch folder goes where; changes nothing.
    fn registry_from_legacy(
        &self,
        legacy: &LegacySetup,
        questions: &dyn SetupQuestions,
    ) -> Result<(Registry, Vec<FolderMove>)> {
        let active_name = match &legacy.active {
            Some(name) => name.clone(),
            None => questions.active_account_name(&legacy.stored_names())?,
        };
        let active_name = DisplayName::parse(&active_name)?;
        if let Some(stored) = legacy
            .stored
            .iter()
            .find(|stored| active_name.matches(&stored.name))
        {
            return Err(Error::Inconsistent(format!(
                "claude-switch marks '{active_name}' as in use but also stored it in {}; check the folders",
                stored.folder.display()
            )));
        }
        let mut registry = Registry::new(AccountRequest::named(active_name));
        let mut moves = Vec::new();
        for stored in &legacy.stored {
            let account = registry.add(AccountRequest::named(DisplayName::parse(&stored.name)?))?;
            moves.push(FolderMove {
                from: stored.folder.clone(),
                to: self.locations.desktop_stash(account.id),
            });
        }
        Ok((registry, moves))
    }

    fn claude_code_owner(
        &self,
        registry: &Registry,
        questions: &dyn SetupQuestions,
    ) -> Result<Option<Account>> {
        let Some(profile) = self.code_target().active_profile()? else {
            return Ok(None);
        };
        if registry.accounts().len() == 1 {
            return Ok(Some(registry.active().clone()));
        }
        let email = claude_code::email(&profile).unwrap_or("an unknown account");
        let owner = questions.claude_code_owner(&OwnerQuestion {
            email,
            accounts: registry.accounts(),
            active: registry.active().id,
        })?;
        registry
            .get(owner)
            .cloned()
            .map(Some)
            .ok_or_else(|| Error::UnknownAccount(owner.to_string()))
    }

    /// Saves the registry. If the Claude Code login belongs to an account that is not in use,
    /// it is first saved for that account and Claude Code is logged out.
    fn commit_import(&self, registry: &mut Registry, owner: Option<&Account>) -> Result<()> {
        let registry_file = self.locations.registry_file();
        let active = registry.active().clone();
        let Some(owner) = owner.filter(|owner| owner.id != active.id) else {
            return registry.save(&registry_file);
        };
        let code = self.code_target();
        let plan = SwitchPlan {
            from: owner,
            to: &active,
        };
        Switch::new(vec![&code], plan)
            .check()?
            .run(|| registry.save(&registry_file))
    }
}

fn resolve_in<'r>(registry: &'r Registry, destination: &Destination) -> Result<&'r Account> {
    match destination {
        Destination::Account(query) => registry.find(query),
        Destination::Command(command) => registry.find_by_command(command),
        Destination::Previous => registry.previous().ok_or(Error::NoPreviousAccount),
    }
}

struct FolderMove {
    from: PathBuf,
    to: PathBuf,
}

/// Moves every folder or none.
fn move_folders(moves: &[FolderMove]) -> Result<()> {
    for (done, folder_move) in moves.iter().enumerate() {
        let outcome = folder_move
            .to
            .parent()
            .map_or(Ok(()), fs_util::create_private_dir)
            .and_then(|()| fs_util::rename(&folder_move.from, &folder_move.to));
        if let Err(cause) = outcome {
            return Err(match undo_moves(&moves[..done]) {
                Ok(()) => cause,
                Err(undo) => Error::RollbackFailed {
                    cause: Box::new(cause),
                    undo: Box::new(undo),
                },
            });
        }
    }
    Ok(())
}

fn undo_moves(moves: &[FolderMove]) -> Result<()> {
    let mut first_failure = None;
    for folder_move in moves.iter().rev() {
        if let Err(error) = fs_util::rename(&folder_move.to, &folder_move.from) {
            first_failure.get_or_insert(error);
        }
    }
    first_failure.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests;

//! The operations the CLI and the menu bar app offer, each one complete: it takes the lock,
//! keeps the registry, the folders, the Keychain and the account commands in step, and undoes
//! its own changes when it fails halfway. A manager looks after the accounts of one service.

use crate::{
    Error, Locations, Result, Service,
    accounts::{Account, AccountId, AccountRequest, Avatar, DisplayName, Registry},
    binding::StorageBinding,
    chats::{self, Chat, ChatId, DesktopList, Draft, NewTranscript},
    claude_code::{self, ClaudeCodeTarget},
    codex::CodexTarget,
    commands::{CommandLinks, LinkReport},
    desktop::DesktopTarget,
    fs_util,
    legacy::LegacySetup,
    lock::SwitchLock,
    platform::{ChatToImport, CodexChats, System},
    switcher::Switch,
    target::{LoginTarget, SwitchPlan, SwitchTarget},
};
use std::path::{Path, PathBuf};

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
    /// The name after `yeehaw-claude-` or `yeehaw-chatgpt-`.
    Command(String),
    Previous,
}

/// What to do when sessions of Claude Code or Codex are running: they keep the old login in memory
/// and may write it back when they refresh it.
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

/// A chat to continue with another account, and the switch to that account.
#[derive(Debug, Clone)]
pub struct ChatDelivery {
    pub chat: Chat,
    pub ride: SwitchRequest,
}

/// What the desktop app shows when it starts after a switch.
#[derive(Debug)]
enum Opening {
    LastView,
    Link(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchOutcome {
    Switched {
        from: Account,
        to: Account,
        desktop: DesktopStart,
    },
    AlreadyActive {
        account: Account,
        desktop: DesktopStart,
    },
}

/// How opening the desktop app went. A switch is complete whatever the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesktopStart {
    Started,
    Failed(String),
    /// Only the command line tool is used on this computer.
    NotInstalled,
}

#[derive(Debug, Clone)]
pub struct AccountSummary {
    pub account: Account,
    pub active: bool,
    /// The email, or another short description, of the command line tool's login.
    pub signed_in_as: Option<String>,
    /// Whether the desktop app already has data for the account (it was logged in before).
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

    pub fn service(&self) -> Service {
        self.locations.service
    }

    /// Whether the desktop app or the command line tool has ever been on this computer.
    pub fn is_service_present(&self) -> bool {
        let login_storage = match self.service() {
            Service::Claude => &self.locations.claude_code_config_file,
            Service::ChatGpt => &self.locations.codex_home,
        };
        self.locations.desktop_program.is_some()
            || fs_util::exists(&self.locations.desktop_data_dir)
            || fs_util::exists(login_storage)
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

    /// Names the account that is logged in now; nothing about that login changes.
    pub fn init(&self, request: AccountRequest) -> Result<AccountChange> {
        let _lock = self.lock()?;
        match self.setup_state()? {
            SetupState::Ready => return Err(Error::AlreadyInitialized(self.service())),
            SetupState::LegacyFound => return Err(Error::LegacySetupFound),
            SetupState::Fresh => {}
        }
        self.login_target().check_storage()?;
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
            return Err(Error::AlreadyInitialized(self.service()));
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
    /// its saved login, the one step that cannot be undone (logging in regains it).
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
                .join(trash_name(self.service(), &account));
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
        self.login_target().forget(id)?;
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
        registry
            .accounts()
            .iter()
            .map(|account| {
                let active = account.id == registry.active().id;
                let signed_in_as = self.signed_in_as_of(account, &registry)?;
                let desktop_data = self.desktop_data_of(account, &registry);
                Ok(AccountSummary {
                    account: account.clone(),
                    active,
                    signed_in_as,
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

    /// Whom the command line tool is logged in as now, as shown to someone setting up.
    pub fn signed_in_as(&self) -> Result<Option<String>> {
        self.login_target().signed_in_as()
    }

    /// Sessions of the command line tool outside the desktop app.
    pub fn running_sessions(&self) -> Result<Vec<u32>> {
        self.system.processes.cli_sessions()
    }

    pub fn started_by_desktop(&self) -> Result<bool> {
        self.system.processes.started_by_desktop()
    }

    /// Quits the desktop app, switches it and the command line tool, and starts the app again, as
    /// the new account or, after a failure, as the old one.
    pub fn switch(&self, request: &SwitchRequest) -> Result<SwitchOutcome> {
        let _lock = self.lock()?;
        self.switch_and_open(request, || Ok(Opening::LastView))
    }

    /// The chats of the service's command line tool on this computer, the one used last first.
    pub fn chats(&self) -> Result<Vec<Chat>> {
        let registry = self.load()?;
        if self.service() == Service::ChatGpt {
            return Ok(chats::of_codex(
                self.codex()?.threads()?,
                registry.accounts(),
            ));
        }
        let lists = registry
            .accounts()
            .iter()
            .map(|account| {
                let list = DesktopList::read(&self.desktop_data_of(account, &registry))?;
                Ok((account.clone(), list))
            })
            .collect::<Result<Vec<_>>>()?;
        chats::all(&self.locations.claude_code_projects_dir, &lists)
    }

    fn codex(&self) -> Result<&dyn CodexChats> {
        self.system.codex.as_deref().ok_or(Error::CodexNotFound)
    }

    /// Switches to an account and opens a chat there. Between Claude accounts it stays the same
    /// chat, and the accounts it was listed by before keep it in their lists. The other service
    /// gets a copy: ChatGPT one that further deliveries add to, Claude a new one every time. ChatGPT
    /// accounts share their chats, so between them only the account changes.
    pub fn send_chat(&self, delivery: &ChatDelivery) -> Result<SwitchOutcome> {
        let _lock = self.lock()?;
        let chat = &delivery.chat;
        self.check_can_send(chat, &delivery.ride.destination)?;
        let mut draft = None;
        let outcome = self.switch_and_open(&delivery.ride, || {
            let link = match (chat.home, self.service()) {
                (Service::Claude, Service::Claude) => chat.id.claude_link(),
                (Service::Claude, Service::ChatGpt) => self.import_chat(chat)?.codex_link(),
                (Service::ChatGpt, Service::Claude) => {
                    draft.insert(self.convert_chat(chat)?).id.claude_link()
                }
                // All ChatGPT accounts share the chats of Codex.
                (Service::ChatGpt, Service::ChatGpt) => self.check_has_thread(chat)?.codex_link(),
            };
            Ok(Opening::Link(link))
        })?;
        if let Some(draft) = draft {
            draft.keep();
        }
        Ok(outcome)
    }

    fn check_has_thread(&self, chat: &Chat) -> Result<ChatId> {
        let threads = self.codex()?.threads()?;
        let found = threads.iter().find(|thread| thread.id == chat.id);
        found
            .map(|thread| thread.id)
            .ok_or_else(|| Error::UnknownChat(chat.id.to_string()))
    }

    fn import_chat(&self, chat: &Chat) -> Result<ChatId> {
        let projects_dir = &self.locations.claude_code_projects_dir;
        self.codex()?.import(&ChatToImport {
            transcript: &chats::transcript_of(projects_dir, chat.id)?,
            folder: folder_of(chat)?,
            title: &chat.title,
        })
    }

    fn convert_chat(&self, chat: &Chat) -> Result<Draft> {
        let messages = self.codex()?.messages(chat.id)?;
        if messages.is_empty() {
            return Err(Error::EmptyChat(chat.title.clone()));
        }
        NewTranscript {
            title: &chat.title,
            folder: folder_of(chat)?,
            messages: &messages,
        }
        .write(&self.locations.claude_code_projects_dir)
    }

    /// Finds what would stop [`AccountManager::send_chat`] before it changes anything, apart from
    /// running sessions.
    pub fn check_can_send(&self, chat: &Chat, to: &Destination) -> Result<()> {
        let Some(app) = &self.system.desktop else {
            return Err(Error::DesktopNotInstalled(self.service()));
        };
        if !app.can_open_links() {
            return Err(Error::ChatLinksNotSupported);
        }
        self.check_source(chat)?;
        let registry = self.load()?;
        let receiver = resolve_in(&registry, to)?;
        if self.can_open_chats(receiver, &registry)? {
            Ok(())
        } else {
            Err(Error::NotSignedIn {
                service: self.service(),
                account: receiver.name.to_string(),
            })
        }
    }

    fn check_source(&self, chat: &Chat) -> Result<()> {
        if chat.home == Service::Claude {
            chats::transcript_of(&self.locations.claude_code_projects_dir, chat.id)?;
        }
        match (chat.home, self.service()) {
            (Service::Claude, Service::Claude) => return Ok(()),
            (Service::ChatGpt, Service::ChatGpt) => return self.codex()?.check_found(),
            _ => {}
        }
        self.codex()?.check_found()?;
        let folder = folder_of(chat)?;
        // Claude Code cannot work in a folder that is not there.
        if self.service() == Service::Claude && !folder.is_dir() {
            return Err(Error::ChatFolderGone(folder.to_owned()));
        }
        Ok(())
    }

    /// Whether the account is logged in to the desktop app, which would otherwise ask for that
    /// instead of opening a chat.
    fn can_open_chats(&self, account: &Account, registry: &Registry) -> Result<bool> {
        match self.service() {
            Service::Claude => chats::is_signed_in(&self.desktop_data_of(account, registry)),
            // The app shares its login with Codex.
            Service::ChatGpt => Ok(self.signed_in_as_of(account, registry)?.is_some()),
        }
    }

    /// Whom the command line tool of an account, in use or not, is logged in as.
    fn signed_in_as_of(&self, account: &Account, registry: &Registry) -> Result<Option<String>> {
        let login = self.login_target();
        if account.id == registry.active().id {
            login.signed_in_as()
        } else {
            login.stored_signed_in_as(account.id)
        }
    }

    /// The caller holds the lock. `prepare` runs once nothing but the switch itself can fail any
    /// more; when it fails, nothing is switched.
    fn switch_and_open(
        &self,
        request: &SwitchRequest,
        prepare: impl FnOnce() -> Result<Opening>,
    ) -> Result<SwitchOutcome> {
        let mut registry = self.load()?;
        let target = resolve_in(&registry, &request.destination)?.clone();
        let current = registry.active().clone();
        if target.id == current.id {
            return Ok(SwitchOutcome::AlreadyActive {
                account: target,
                desktop: self.start_desktop(&prepare()?),
            });
        }
        if request.running_sessions == SessionPolicy::Refuse {
            let sessions = self.running_sessions()?;
            if !sessions.is_empty() {
                return Err(self.sessions_running(sessions.len()));
            }
        }

        let desktop = DesktopTarget::new(&self.locations);
        let login = self.login_target();
        let login: &dyn SwitchTarget = login.as_ref();
        let plan = SwitchPlan {
            from: &current,
            to: &target,
        };
        let checked = Switch::new(vec![&desktop, login], plan).check()?;
        self.check_no_unknown_copy_runs()?;
        let opening = prepare()?;
        if let Some(app) = &self.system.desktop {
            app.quit()?;
        }
        let registry_file = self.locations.registry_file();
        let switched = checked.run(|| {
            registry.mark_active(target.id)?;
            registry.save(&registry_file)
        });
        match switched {
            Ok(()) => Ok(SwitchOutcome::Switched {
                from: current,
                to: target,
                desktop: self.start_desktop(&opening),
            }),
            Err(error @ Error::RolledBack { .. }) => match self.start_desktop(&Opening::LastView) {
                DesktopStart::Started | DesktopStart::NotInstalled => Err(error),
                DesktopStart::Failed(launch) => Err(Error::Inconsistent(format!(
                    "{error}; {} could not be started again: {launch}",
                    self.service().desktop_app()
                ))),
            },
            // Starting the app now would create an empty data folder in the way of a manual fix.
            Err(error) => Err(error),
        }
    }

    fn check_no_unknown_copy_runs(&self) -> Result<()> {
        if self.system.processes.is_unknown_copy_running()? {
            let app = self.service().desktop_app();
            return Err(Error::Inconsistent(format!(
                "a copy of {app} is running that Yee-haw did not find installed and cannot \
                 restart; quit it and try again"
            )));
        }
        Ok(())
    }

    fn start_desktop(&self, opening: &Opening) -> DesktopStart {
        let Some(app) = &self.system.desktop else {
            return DesktopStart::NotInstalled;
        };
        let started = match opening {
            Opening::LastView => app.launch(),
            Opening::Link(link) => app.open_link(link),
        };
        match started {
            Ok(()) => DesktopStart::Started,
            Err(error) => DesktopStart::Failed(error.to_string()),
        }
    }

    /// The desktop app's data of an account, in use or not.
    fn desktop_data_of(&self, account: &Account, registry: &Registry) -> PathBuf {
        if account.id == registry.active().id {
            self.locations.desktop_data_dir.clone()
        } else {
            self.locations.desktop_stash(account.id)
        }
    }

    /// Finds problems and repairs the account commands.
    pub fn doctor(&self) -> Result<DoctorReport> {
        let _lock = self.lock()?;
        let Some(registry) = Registry::load(&self.locations.registry_file())? else {
            let problem = match self.setup_state()? {
                SetupState::LegacyFound => Error::LegacySetupFound,
                _ => Error::NotInitialized(self.service()),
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
                "'{}' is in use, yet its {} data is also stored in {}",
                active.name,
                self.service().desktop_app(),
                active_stash.display()
            ));
        }
        if let Err(error) = self.login_target().check_storage() {
            problems.push(error.to_string());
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
        let registry = Registry::load(&self.locations.registry_file())?
            .ok_or(Error::NotInitialized(self.service()))?;
        StorageBinding::verify(&self.locations)?;
        Ok(registry)
    }

    fn confirm_running_sessions(&self, questions: &dyn SetupQuestions) -> Result<()> {
        let sessions = self.running_sessions()?;
        if sessions.is_empty() || questions.allow_running_sessions(sessions.len())? {
            Ok(())
        } else {
            Err(self.sessions_running(sessions.len()))
        }
    }

    fn sessions_running(&self, count: usize) -> Error {
        Error::SessionsRunning {
            service: self.service(),
            count,
        }
    }

    fn save_and_sync(&self, registry: &Registry) -> Result<LinkReport> {
        registry.save(&self.locations.registry_file())?;
        self.links().sync(registry.accounts())
    }

    fn links(&self) -> CommandLinks<'_> {
        CommandLinks {
            service: self.service(),
            bin_dir: &self.locations.bin_dir,
            executable: &self.locations.executable,
        }
    }

    fn login_target(&self) -> Box<dyn LoginTarget + '_> {
        match self.service() {
            Service::Claude => Box::new(self.claude_code()),
            Service::ChatGpt => Box::new(CodexTarget::new(
                self.system.secrets.as_ref(),
                &self.locations,
            )),
        }
    }

    fn claude_code(&self) -> ClaudeCodeTarget<'_> {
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
        let Some(profile) = self.claude_code().active_profile()? else {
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
        let code = self.claude_code();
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

fn folder_of(chat: &Chat) -> Result<&Path> {
    chat.folder
        .as_deref()
        .ok_or_else(|| Error::ChatWithoutFolder(chat.title.clone()))
}

/// What a removed account's data is called in the Trash.
fn trash_name(service: Service, account: &Account) -> String {
    match service {
        Service::Claude => format!("Yee-haw {}", account.name),
        Service::ChatGpt => format!("Yee-haw ChatGPT {}", account.name),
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
mod chat_tests;
#[cfg(test)]
mod chatgpt_tests;
#[cfg(test)]
mod tests;

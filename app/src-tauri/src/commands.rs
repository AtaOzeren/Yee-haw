//! What the board window can ask for. Every command runs on a worker thread: switching waits for
//! a desktop app to quit, which must not freeze the window.

use crate::{engine::Engine, links::Link, tray};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::SystemTime};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use yeehaw_core::{
    AccountEdit, AccountManager, AccountSummary, ChatDelivery, DesktopStart, Destination, Error,
    OwnerQuestion, Service, SessionPolicy, SetupQuestions, SetupState, SwitchOutcome,
    SwitchRequest,
    accounts::{AccountId, AccountRequest, Avatar, AvatarColor, AvatarIcon, DisplayName},
    chats::{Chat, ChatId},
    legacy::LegacySetup,
};

/// One tab of the board per service.
#[derive(Serialize)]
pub struct Board {
    claude: ServiceState,
    chatgpt: ServiceState,
}

#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ServiceState {
    /// The service has never been used on this computer.
    Absent,
    /// Nothing set up: the board asks for a name for the account logged in now.
    Fresh {
        signed_in_as: Option<String>,
    },
    /// A claude-switch setup waits to be brought in.
    LegacyFound {
        active: Option<String>,
        stored: Vec<String>,
        signed_in_as: Option<String>,
    },
    Ready {
        accounts: Vec<AccountView>,
    },
    /// The accounts cannot be read; those of the other service still can.
    Unreadable {
        message: String,
        /// Without any, the trouble only matters to someone who sets the service up.
        has_accounts: bool,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    name: String,
    command: String,
    icon: AvatarIcon,
    color: AvatarColor,
    active: bool,
    signed_in_as: Option<String>,
    has_desktop_data: bool,
}

impl From<AccountSummary> for AccountView {
    fn from(summary: AccountSummary) -> Self {
        Self {
            name: summary.account.name.to_string(),
            command: summary.account.command.to_string(),
            icon: summary.account.avatar.icon,
            color: summary.account.avatar.color,
            active: summary.active,
            signed_in_as: summary.signed_in_as,
            has_desktop_data: summary.has_desktop_data,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchView {
    account: String,
    relaunch_error: Option<String>,
}

/// What the window shows after a switch picked in the menu bar menu, when it needs an answer
/// or went wrong. A switch that went well needs no window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RideTrouble {
    /// Sessions of the command line tool are running: the board asks before switching anyway.
    SessionsRunning {
        service: Service,
        command: String,
        count: usize,
    },
    Failed {
        message: String,
    },
    /// Switched, but the desktop app did not start again.
    RelaunchFailed {
        service: Service,
        account: String,
        error: String,
    },
}

/// An account picked in the menu bar menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ride {
    pub service: Service,
    /// The account's command name.
    pub command: String,
}

impl RideTrouble {
    fn of(ride: Ride, outcome: CommandResult<SwitchView>) -> Option<Self> {
        let Ride { service, command } = ride;
        match outcome {
            Ok(SwitchView {
                relaunch_error: None,
                ..
            }) => None,
            Ok(SwitchView {
                account,
                relaunch_error: Some(error),
            }) => Some(Self::RelaunchFailed {
                service,
                account,
                error,
            }),
            Err(CommandError::SessionsRunning { count }) => Some(Self::SessionsRunning {
                service,
                command,
                count,
            }),
            Err(CommandError::Failed { message }) => Some(Self::Failed { message }),
        }
    }
}

/// Running sessions get their own error so the board can ask before trying again.
#[derive(Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CommandError {
    SessionsRunning { count: usize },
    Failed { message: String },
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        match error {
            Error::SessionsRunning { count, .. } => Self::SessionsRunning { count },
            other => Self::Failed {
                message: other.to_string(),
            },
        }
    }
}

type CommandResult<T> = Result<T, CommandError>;

/// The board's answer to "Claude Code sessions are running", or Codex's.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sessions {
    Refuse,
    Allow,
}

impl From<Sessions> for SessionPolicy {
    fn from(sessions: Sessions) -> Self {
        match sessions {
            Sessions::Refuse => SessionPolicy::Refuse,
            Sessions::Allow => SessionPolicy::Allow,
        }
    }
}

/// Everything the import may ask, answered up front by the board.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportAnswers {
    active_name: Option<String>,
    claude_code_owner: Option<String>,
    sessions: Sessions,
}

impl SetupQuestions for ImportAnswers {
    fn active_account_name(&self, _stored_names: &[String]) -> yeehaw_core::Result<String> {
        self.active_name.clone().ok_or_else(|| {
            Error::Inconsistent("the name of the account logged in now is missing".to_owned())
        })
    }

    fn claude_code_owner(&self, question: &OwnerQuestion) -> yeehaw_core::Result<AccountId> {
        let Some(owner) = &self.claude_code_owner else {
            return Ok(question.active);
        };
        question
            .accounts
            .iter()
            .find(|account| account.name.matches(owner))
            .map(|account| account.id)
            .ok_or_else(|| Error::UnknownAccount(owner.clone()))
    }

    fn allow_running_sessions(&self, _count: usize) -> yeehaw_core::Result<bool> {
        Ok(matches!(self.sessions, Sessions::Allow))
    }
}

#[tauri::command]
pub async fn board_state(app: AppHandle) -> CommandResult<Board> {
    on_worker(move || {
        let engine = app.state::<Engine>();
        let state_of = |service| {
            engine
                .manager(service)
                .and_then(|manager| service_state(&manager))
                .unwrap_or_else(|error| match (error, engine.has_accounts(service)) {
                    (Error::DesktopNotInstalled(_), false) => ServiceState::Absent,
                    (error, has_accounts) => ServiceState::Unreadable {
                        message: error.to_string(),
                        has_accounts,
                    },
                })
        };
        Board {
            claude: state_of(Service::Claude),
            chatgpt: state_of(Service::ChatGpt),
        }
    })
    .await
}

fn service_state(manager: &AccountManager) -> yeehaw_core::Result<ServiceState> {
    match manager.setup_state()? {
        SetupState::Fresh if !manager.is_service_present() => Ok(ServiceState::Absent),
        SetupState::Fresh => Ok(ServiceState::Fresh {
            signed_in_as: manager.signed_in_as()?,
        }),
        SetupState::LegacyFound => {
            let legacy = LegacySetup::detect(manager.locations())?.ok_or(Error::NoLegacySetup)?;
            Ok(ServiceState::LegacyFound {
                stored: legacy.stored_names(),
                active: legacy.active,
                signed_in_as: manager.signed_in_as()?,
            })
        }
        SetupState::Ready => Ok(ServiceState::Ready {
            accounts: manager
                .summaries()?
                .into_iter()
                .map(AccountView::from)
                .collect(),
        }),
    }
}

/// A name for a new account of a service.
#[derive(Debug, Deserialize)]
pub struct NewAccount {
    service: Service,
    name: String,
}

impl NewAccount {
    fn request(&self) -> yeehaw_core::Result<AccountRequest> {
        DisplayName::parse(&self.name).map(AccountRequest::named)
    }
}

#[tauri::command]
pub async fn init_account(app: AppHandle, account: NewAccount) -> CommandResult<()> {
    let request = account.request()?;
    changing(app, account.service, move |manager| {
        manager.init(request).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn import_setup(app: AppHandle, answers: ImportAnswers) -> CommandResult<()> {
    // The script only ever knew Claude.
    changing(app, Service::Claude, move |manager| {
        manager.import(&answers).map(|_| ())
    })
    .await
}

/// Which account to switch to, and the answer about running sessions.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchChoice {
    service: Service,
    command: String,
    sessions: Sessions,
}

#[tauri::command]
pub async fn switch_account(app: AppHandle, choice: SwitchChoice) -> CommandResult<SwitchView> {
    let request = SwitchRequest {
        destination: Destination::Command(choice.command),
        running_sessions: choice.sessions.into(),
    };
    changing(app, choice.service, move |manager| {
        refuse_when_started_by_desktop(manager, &request.destination)?;
        manager.switch(&request).map(SwitchView::from)
    })
    .await
}

impl From<SwitchOutcome> for SwitchView {
    fn from(outcome: SwitchOutcome) -> Self {
        let (account, desktop) = match outcome {
            SwitchOutcome::Switched { to, desktop, .. } => (to, desktop),
            SwitchOutcome::AlreadyActive { account, desktop } => (account, desktop),
        };
        Self {
            account: account.name.to_string(),
            relaunch_error: match desktop {
                DesktopStart::Failed(error) => Some(error),
                DesktopStart::Started | DesktopStart::NotInstalled => None,
            },
        }
    }
}

/// Switches to the account picked in the menu bar menu without asking first. Running sessions
/// stop the switch, so the board can ask about them.
pub async fn switch_from_menu_bar(app: AppHandle, ride: Ride) -> Option<RideTrouble> {
    let choice = SwitchChoice {
        service: ride.service,
        command: ride.command.clone(),
        sessions: Sessions::Refuse,
    };
    RideTrouble::of(ride, switch_account(app, choice).await)
}

/// Where to start Yee-haw so that it does not belong to a desktop app it has to quit.
const START_FROM: &str = if cfg!(windows) {
    "the Start menu"
} else if cfg!(target_os = "macos") {
    "Finder or Terminal.app"
} else {
    "the applications menu"
};

/// Quitting a desktop app ends every process it started; a Yee-haw launched from the app's own
/// terminal (for example during development) would be stopped halfway through the switch.
fn refuse_when_started_by_desktop(
    manager: &AccountManager,
    destination: &Destination,
) -> yeehaw_core::Result<()> {
    let quits_the_app = manager.resolve(destination)?.id != manager.active_account()?.id;
    if quits_the_app && manager.started_by_desktop()? {
        let app = manager.service().desktop_app();
        return Err(Error::Inconsistent(format!(
            "Yee-haw was started from a terminal in {app}, so quitting {app} would stop it \
             halfway; start Yee-haw from {START_FROM} to switch"
        )));
    }
    Ok(())
}

#[tauri::command]
pub async fn add_account(app: AppHandle, account: NewAccount) -> CommandResult<()> {
    let request = account.request()?;
    changing(app, account.service, move |manager| {
        manager.add(request).map(|_| ())
    })
    .await
}

/// An account's new name and look, from the board's edit dialog.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    service: Service,
    command: String,
    name: String,
    icon: AvatarIcon,
    color: AvatarColor,
}

#[tauri::command]
pub async fn edit_account(app: AppHandle, edit: Edit) -> CommandResult<()> {
    let change = AccountEdit {
        request: AccountRequest::named(DisplayName::parse(&edit.name)?),
        avatar: Avatar {
            icon: edit.icon,
            color: edit.color,
        },
    };
    changing(app, edit.service, move |manager| {
        manager.edit(&edit.command, change).map(|_| ())
    })
    .await
}

/// The account to remove.
#[derive(Debug, Deserialize)]
pub struct Removal {
    service: Service,
    command: String,
}

#[tauri::command]
pub async fn remove_account(app: AppHandle, removal: Removal) -> CommandResult<()> {
    changing(app, removal.service, move |manager| {
        manager.remove(&removal.command).map(|_| ())
    })
    .await
}

/// A chat on the Pony Express page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatView {
    id: String,
    title: String,
    /// The name of the folder the chat works in.
    folder: Option<String>,
    /// Where that folder is: two can have the same name.
    path: Option<String>,
    /// Milliseconds since 1970, as JavaScript counts.
    last_active: u64,
    /// The command names of the accounts whose desktop app lists the chat.
    listed_by: Vec<String>,
}

impl From<Chat> for ChatView {
    fn from(chat: Chat) -> Self {
        let since_epoch = chat.last_active.duration_since(SystemTime::UNIX_EPOCH);
        let folder = chat.folder.as_deref().and_then(Path::file_name);
        Self {
            id: chat.id.to_string(),
            title: chat.title,
            folder: folder.map(|name| name.to_string_lossy().into_owned()),
            path: chat
                .folder
                .as_deref()
                .map(|path| path.to_string_lossy().into_owned()),
            last_active: since_epoch
                .ok()
                .and_then(|time| u64::try_from(time.as_millis()).ok())
                .unwrap_or_default(),
            listed_by: chat
                .listed_by
                .iter()
                .map(|account| account.command.to_string())
                .collect(),
        }
    }
}

/// The chats of Claude Code or Codex, the one used last first.
#[tauri::command]
pub async fn list_chats(app: AppHandle, service: Service) -> CommandResult<Vec<ChatView>> {
    let chats = on_worker(move || app.state::<Engine>().manager(service)?.chats()).await??;
    Ok(chats.into_iter().map(ChatView::from).collect())
}

/// A chat and the account it goes to, and the answer about running sessions.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parcel {
    chat: String,
    /// The service whose command line tool the chat is of.
    from: Service,
    service: Service,
    command: String,
    sessions: Sessions,
}

#[tauri::command]
pub async fn send_chat(app: AppHandle, parcel: Parcel) -> CommandResult<SwitchView> {
    let id: ChatId = parcel.chat.parse()?;
    let ride = SwitchRequest {
        destination: Destination::Command(parcel.command),
        running_sessions: parcel.sessions.into(),
    };
    let handle = app.clone();
    changing(app, parcel.service, move |manager| {
        refuse_when_started_by_desktop(manager, &ride.destination)?;
        let chats = handle.state::<Engine>().manager(parcel.from)?.chats()?;
        let chat = chats
            .into_iter()
            .find(|chat| chat.id == id)
            .ok_or(Error::UnknownChat(parcel.chat))?;
        manager
            .send_chat(&ChatDelivery { chat, ride })
            .map(SwitchView::from)
    })
    .await
}

/// Opens one of the About page's links in the browser.
#[tauri::command]
pub async fn open_link(app: AppHandle, link: Link) -> CommandResult<()> {
    app.opener()
        .open_url(link.url(), None::<&str>)
        .map_err(|error| CommandError::Failed {
            message: format!("{} could not be opened: {error}", link.url()),
        })
}

#[tauri::command]
pub async fn quit(app: AppHandle) {
    app.exit(0);
}

async fn on_worker<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CommandError::Failed {
            message: format!("the request stopped unexpectedly: {error}"),
        })
}

/// Runs `work` on a worker thread with a fresh `AccountManager`; the menu bar follows right away.
async fn changing<T: Send + 'static>(
    app: AppHandle,
    service: Service,
    work: impl FnOnce(&AccountManager) -> yeehaw_core::Result<T> + Send + 'static,
) -> CommandResult<T> {
    let handle = app.clone();
    let outcome = on_worker(move || {
        let manager = handle.state::<Engine>().manager(service)?;
        work(&manager)
    })
    .await;
    tray::refresh(&app);
    Ok(outcome??)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use yeehaw_core::accounts::Registry;

    fn accounts() -> Vec<yeehaw_core::accounts::Account> {
        let request = |name| AccountRequest::named(DisplayName::parse(name).unwrap());
        let mut registry = Registry::new(request("ata"));
        registry.add(request("ahmet")).unwrap();
        registry.accounts().to_vec()
    }

    fn answers(owner: Option<&str>) -> ImportAnswers {
        ImportAnswers {
            active_name: None,
            claude_code_owner: owner.map(str::to_owned),
            sessions: Sessions::Refuse,
        }
    }

    #[test]
    fn board_state_matches_the_typescript_types() {
        let board = Board {
            claude: ServiceState::LegacyFound {
                active: None,
                stored: vec!["ahmet".to_owned()],
                signed_in_as: None,
            },
            chatgpt: ServiceState::Fresh {
                signed_in_as: Some("a@example.com".to_owned()),
            },
        };
        assert_eq!(
            serde_json::to_value(board).unwrap(),
            json!({
                "claude": {
                    "kind": "legacyFound", "active": null, "stored": ["ahmet"], "signedInAs": null
                },
                "chatgpt": {"kind": "fresh", "signedInAs": "a@example.com"},
            })
        );
    }

    #[test]
    fn a_tab_without_accounts_matches_the_typescript_types() {
        let state = |state: ServiceState| serde_json::to_value(state).unwrap();
        assert_eq!(state(ServiceState::Absent), json!({"kind": "absent"}));
        let message = "two copies".to_owned();
        assert_eq!(
            state(ServiceState::Unreadable {
                message,
                has_accounts: true
            }),
            json!({"kind": "unreadable", "message": "two copies", "hasAccounts": true})
        );
    }

    #[test]
    fn every_way_the_app_can_start_reaches_the_board() {
        let relaunch_error = |desktop| {
            SwitchView::from(SwitchOutcome::AlreadyActive {
                account: accounts().remove(0),
                desktop,
            })
            .relaunch_error
        };
        assert_eq!(relaunch_error(DesktopStart::Started), None);
        assert_eq!(relaunch_error(DesktopStart::NotInstalled), None);
        assert_eq!(
            relaunch_error(DesktopStart::Failed("timed out".to_owned())).as_deref(),
            Some("timed out")
        );
    }

    #[test]
    fn account_arguments_match_the_typescript_calls() {
        let account: NewAccount =
            serde_json::from_value(json!({"service": "chatgpt", "name": " Work "})).unwrap();
        assert_eq!(account.service, Service::ChatGpt);
        assert_eq!(account.request().unwrap().name.as_str(), "Work");
        let removal: Removal =
            serde_json::from_value(json!({"service": "claude", "command": "work"})).unwrap();
        assert_eq!(
            (removal.service, removal.command.as_str()),
            (Service::Claude, "work")
        );
    }

    #[test]
    fn chats_match_the_typescript_types() {
        let id = "5cf255c5-b3e4-4c0f-b9e2-61464d45338c";
        let chat = Chat {
            id: id.parse().unwrap(),
            home: Service::Claude,
            title: "Login".to_owned(),
            folder: Some("/work/yee-haw".into()),
            last_active: SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(1_500),
            listed_by: accounts(),
        };
        assert_eq!(
            serde_json::to_value(ChatView::from(chat)).unwrap(),
            json!({
                "id": id, "title": "Login", "folder": "yee-haw",
                "path": "/work/yee-haw", "lastActive": 1500, "listedBy": ["ata", "ahmet"]
            })
        );
        let parcel: Parcel = serde_json::from_value(json!({
            "chat": id, "from": "chatgpt", "service": "claude", "command": "ata",
            "sessions": "allow"
        }))
        .unwrap();
        assert_eq!(
            (parcel.from, parcel.service),
            (Service::ChatGpt, Service::Claude)
        );
    }

    #[test]
    fn running_sessions_reach_the_board_as_their_own_error() {
        let error = CommandError::from(Error::SessionsRunning {
            service: Service::ChatGpt,
            count: 2,
        });
        assert_eq!(
            serde_json::to_value(error).unwrap(),
            json!({"kind": "sessionsRunning", "count": 2})
        );
        let error = CommandError::from(Error::NoPreviousAccount);
        assert_eq!(serde_json::to_value(error).unwrap()["kind"], "failed");
    }

    #[test]
    fn sessions_answer_is_read_from_the_board() {
        let parsed: ImportAnswers = serde_json::from_value(json!({
            "activeName": "ata", "claudeCodeOwner": null, "sessions": "allow"
        }))
        .unwrap();
        assert!(parsed.allow_running_sessions(1).unwrap());
        assert!(!answers(None).allow_running_sessions(1).unwrap());
    }

    #[test]
    fn claude_code_owner_is_found_by_name() {
        let accounts = accounts();
        let question = OwnerQuestion {
            email: "x@example.com",
            accounts: &accounts,
            active: accounts[0].id,
        };
        assert_eq!(
            answers(Some("AHMET")).claude_code_owner(&question).unwrap(),
            accounts[1].id
        );
        assert_eq!(
            answers(None).claude_code_owner(&question).unwrap(),
            accounts[0].id
        );
        assert!(
            answers(Some("nobody"))
                .claude_code_owner(&question)
                .is_err()
        );
    }

    #[test]
    fn switch_arguments_match_the_typescript_call() {
        let choice: SwitchChoice = serde_json::from_value(
            json!({"service": "chatgpt", "command": "ahmet", "sessions": "refuse"}),
        )
        .unwrap();
        assert_eq!(choice.service, Service::ChatGpt);
        assert_eq!(choice.command, "ahmet");
        assert!(matches!(choice.sessions, Sessions::Refuse));
    }

    #[test]
    fn edit_matches_the_typescript_call() {
        let edit: Edit = serde_json::from_value(json!({
            "service": "chatgpt", "command": "ata", "name": "Ata Bey",
            "icon": "wagon-wheel", "color": "sage"
        }))
        .unwrap();
        assert_eq!(
            (edit.command.as_str(), edit.name.as_str()),
            ("ata", "Ata Bey")
        );
        assert_eq!(edit.icon, AvatarIcon::WagonWheel);
        assert_eq!(edit.color, AvatarColor::Sage);
    }

    #[test]
    fn missing_active_name_is_an_error() {
        assert!(answers(None).active_account_name(&[]).is_err());
    }

    fn ride_trouble(outcome: CommandResult<SwitchView>) -> Option<RideTrouble> {
        let ride = Ride {
            service: Service::ChatGpt,
            command: "ahmet".to_owned(),
        };
        RideTrouble::of(ride, outcome)
    }

    #[test]
    fn a_menu_bar_switch_that_went_well_needs_no_window() {
        let switched = SwitchView {
            account: "ahmet".to_owned(),
            relaunch_error: None,
        };
        assert_eq!(ride_trouble(Ok(switched)), None);
    }

    #[test]
    fn a_menu_bar_switch_reports_its_trouble() {
        let not_relaunched = SwitchView {
            account: "ahmet".to_owned(),
            relaunch_error: Some("timed out".to_owned()),
        };
        assert_eq!(
            ride_trouble(Ok(not_relaunched)),
            Some(RideTrouble::RelaunchFailed {
                service: Service::ChatGpt,
                account: "ahmet".to_owned(),
                error: "timed out".to_owned()
            })
        );
        assert_eq!(
            ride_trouble(Err(CommandError::SessionsRunning { count: 2 })),
            Some(RideTrouble::SessionsRunning {
                service: Service::ChatGpt,
                command: "ahmet".to_owned(),
                count: 2
            })
        );
        let failed = CommandError::Failed {
            message: "no such account".to_owned(),
        };
        assert_eq!(
            ride_trouble(Err(failed)),
            Some(RideTrouble::Failed {
                message: "no such account".to_owned()
            })
        );
    }

    #[test]
    fn ride_trouble_matches_the_typescript_type() {
        let running = RideTrouble::SessionsRunning {
            service: Service::Claude,
            command: "ahmet".to_owned(),
            count: 1,
        };
        assert_eq!(
            serde_json::to_value(running).unwrap(),
            json!({"kind": "sessionsRunning", "service": "claude", "command": "ahmet", "count": 1})
        );
        let not_relaunched = RideTrouble::RelaunchFailed {
            service: Service::ChatGpt,
            account: "ahmet".to_owned(),
            error: "timed out".to_owned(),
        };
        assert_eq!(
            serde_json::to_value(not_relaunched).unwrap(),
            json!({
                "kind": "relaunchFailed", "service": "chatgpt", "account": "ahmet",
                "error": "timed out"
            })
        );
    }
}

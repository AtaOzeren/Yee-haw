//! What the board window can ask for. Every command runs on a worker thread: switching waits for
//! Claude Desktop to quit, which must not freeze the window.

use crate::{engine::Engine, links::Link, tray};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use yeehaw_core::{
    AccountEdit, AccountManager, AccountSummary, Destination, Error, OwnerQuestion, SessionPolicy,
    SetupQuestions, SetupState, SwitchOutcome, SwitchRequest,
    accounts::{AccountId, AccountRequest, Avatar, AvatarColor, AvatarIcon, DisplayName},
    legacy::LegacySetup,
};

#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BoardState {
    /// Nothing set up: the board asks for a name for the account logged in now.
    Fresh {
        claude_code_email: Option<String>,
    },
    /// A claude-switch setup waits to be brought in.
    LegacyFound {
        active: Option<String>,
        stored: Vec<String>,
        claude_code_email: Option<String>,
    },
    Ready {
        accounts: Vec<AccountView>,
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
    claude_code_email: Option<String>,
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
            claude_code_email: summary.claude_code_email,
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
    /// Claude Code sessions are running: the board asks before switching anyway.
    ClaudeCodeRunning {
        command: String,
        count: usize,
    },
    Failed {
        message: String,
    },
    /// Switched, but Claude Desktop did not start again.
    RelaunchFailed {
        account: String,
        error: String,
    },
}

impl RideTrouble {
    fn of(command: String, outcome: CommandResult<SwitchView>) -> Option<Self> {
        match outcome {
            Ok(SwitchView {
                relaunch_error: None,
                ..
            }) => None,
            Ok(SwitchView {
                account,
                relaunch_error: Some(error),
            }) => Some(Self::RelaunchFailed { account, error }),
            Err(CommandError::ClaudeCodeRunning { count }) => {
                Some(Self::ClaudeCodeRunning { command, count })
            }
            Err(CommandError::Failed { message }) => Some(Self::Failed { message }),
        }
    }
}

/// Running Claude Code sessions get their own error so the board can ask before trying again.
#[derive(Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CommandError {
    ClaudeCodeRunning { count: usize },
    Failed { message: String },
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        match error {
            Error::ClaudeCodeRunning(count) => Self::ClaudeCodeRunning { count },
            other => Self::Failed {
                message: other.to_string(),
            },
        }
    }
}

type CommandResult<T> = Result<T, CommandError>;

/// The board's answer to "Claude Code sessions are running".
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
pub async fn board_state(app: AppHandle) -> CommandResult<BoardState> {
    run(app, |manager| match manager.setup_state()? {
        SetupState::Fresh => Ok(BoardState::Fresh {
            claude_code_email: manager.claude_code_email()?,
        }),
        SetupState::LegacyFound => {
            let legacy = LegacySetup::detect(manager.locations())?.ok_or(Error::NoLegacySetup)?;
            Ok(BoardState::LegacyFound {
                stored: legacy.stored_names(),
                active: legacy.active,
                claude_code_email: manager.claude_code_email()?,
            })
        }
        SetupState::Ready => Ok(BoardState::Ready {
            accounts: manager
                .summaries()?
                .into_iter()
                .map(AccountView::from)
                .collect(),
        }),
    })
    .await
}

#[tauri::command]
pub async fn init_account(app: AppHandle, name: String) -> CommandResult<()> {
    let request = AccountRequest::named(DisplayName::parse(&name)?);
    changing(app, move |manager| manager.init(request).map(|_| ())).await
}

#[tauri::command]
pub async fn import_setup(app: AppHandle, answers: ImportAnswers) -> CommandResult<()> {
    changing(app, move |manager| manager.import(&answers).map(|_| ())).await
}

/// Which account to switch to, and the answer about running Claude Code sessions.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchChoice {
    command: String,
    sessions: Sessions,
}

#[tauri::command]
pub async fn switch_account(app: AppHandle, choice: SwitchChoice) -> CommandResult<SwitchView> {
    let request = SwitchRequest {
        destination: Destination::Command(choice.command),
        running_sessions: choice.sessions.into(),
    };
    changing(app, move |manager| {
        refuse_when_started_by_desktop(manager, &request.destination)?;
        Ok(match manager.switch(&request)? {
            SwitchOutcome::Switched {
                to, relaunch_error, ..
            } => SwitchView {
                account: to.name.to_string(),
                relaunch_error,
            },
            SwitchOutcome::AlreadyActive(account) => SwitchView {
                account: account.name.to_string(),
                relaunch_error: None,
            },
        })
    })
    .await
}

/// Switches to the account picked in the menu bar menu without asking first. Running Claude
/// Code sessions stop the switch, so the board can ask about them.
pub async fn switch_from_menu_bar(app: AppHandle, command: String) -> Option<RideTrouble> {
    let choice = SwitchChoice {
        command: command.clone(),
        sessions: Sessions::Refuse,
    };
    RideTrouble::of(command, switch_account(app, choice).await)
}

/// Where to start Yee-haw so that it does not belong to Claude Desktop.
const START_FROM: &str = if cfg!(windows) {
    "the Start menu"
} else {
    "Finder or Terminal.app"
};

/// Quitting Claude Desktop ends every process it started; an app launched from Claude's own
/// terminal (for example during development) would be stopped halfway through the switch.
fn refuse_when_started_by_desktop(
    manager: &AccountManager,
    destination: &Destination,
) -> yeehaw_core::Result<()> {
    let quits_claude = manager.resolve(destination)?.id != manager.active_account()?.id;
    if quits_claude && manager.started_by_desktop()? {
        return Err(Error::Inconsistent(format!(
            "Yee-haw was started from Claude Desktop's terminal, so quitting Claude would stop it \
             halfway; start Yee-haw from {START_FROM} to switch"
        )));
    }
    Ok(())
}

#[tauri::command]
pub async fn add_account(app: AppHandle, name: String) -> CommandResult<()> {
    let request = AccountRequest::named(DisplayName::parse(&name)?);
    changing(app, move |manager| manager.add(request).map(|_| ())).await
}

/// An account's new name and look, from the board's edit dialog.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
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
    changing(app, move |manager| {
        manager.edit(&edit.command, change).map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn remove_account(app: AppHandle, command: String) -> CommandResult<()> {
    changing(app, move |manager| manager.remove(&command).map(|_| ())).await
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

/// Runs `work` on a worker thread with a fresh `AccountManager`.
async fn run<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AccountManager) -> yeehaw_core::Result<T> + Send + 'static,
) -> CommandResult<T> {
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let manager = app.state::<Engine>().manager()?;
        work(&manager)
    })
    .await
    .map_err(|error| CommandError::Failed {
        message: format!("the request stopped unexpectedly: {error}"),
    })?;
    Ok(outcome?)
}

/// Like `run`, for requests that change accounts: the menu bar follows right away.
async fn changing<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AccountManager) -> yeehaw_core::Result<T> + Send + 'static,
) -> CommandResult<T> {
    let outcome = run(app.clone(), work).await;
    tray::refresh(&app);
    outcome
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
        let fresh = BoardState::Fresh {
            claude_code_email: Some("a@example.com".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(fresh).unwrap(),
            json!({"kind": "fresh", "claudeCodeEmail": "a@example.com"})
        );
        let legacy = BoardState::LegacyFound {
            active: None,
            stored: vec!["ahmet".to_owned()],
            claude_code_email: None,
        };
        assert_eq!(
            serde_json::to_value(legacy).unwrap(),
            json!({"kind": "legacyFound", "active": null, "stored": ["ahmet"], "claudeCodeEmail": null})
        );
    }

    #[test]
    fn running_sessions_reach_the_board_as_their_own_error() {
        let error = CommandError::from(Error::ClaudeCodeRunning(2));
        assert_eq!(
            serde_json::to_value(error).unwrap(),
            json!({"kind": "claudeCodeRunning", "count": 2})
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
        let choice: SwitchChoice =
            serde_json::from_value(json!({"command": "ahmet", "sessions": "refuse"})).unwrap();
        assert_eq!(choice.command, "ahmet");
        assert!(matches!(choice.sessions, Sessions::Refuse));
    }

    #[test]
    fn edit_matches_the_typescript_call() {
        let edit: Edit = serde_json::from_value(
            json!({"command": "ata", "name": "Ata Bey", "icon": "wagon-wheel", "color": "sage"}),
        )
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
        RideTrouble::of("ahmet".to_owned(), outcome)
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
                account: "ahmet".to_owned(),
                error: "timed out".to_owned()
            })
        );
        assert_eq!(
            ride_trouble(Err(CommandError::ClaudeCodeRunning { count: 2 })),
            Some(RideTrouble::ClaudeCodeRunning {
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
        let running = RideTrouble::ClaudeCodeRunning {
            command: "ahmet".to_owned(),
            count: 1,
        };
        assert_eq!(
            serde_json::to_value(running).unwrap(),
            json!({"kind": "claudeCodeRunning", "command": "ahmet", "count": 1})
        );
        let not_relaunched = RideTrouble::RelaunchFailed {
            account: "ahmet".to_owned(),
            error: "timed out".to_owned(),
        };
        assert_eq!(
            serde_json::to_value(not_relaunched).unwrap(),
            json!({"kind": "relaunchFailed", "account": "ahmet", "error": "timed out"})
        );
    }
}

use crate::Service;
use std::{
    io,
    path::{Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
    #[error("{context}: {message}")]
    Format { context: String, message: String },
    #[error("{tool} failed: {message}")]
    Tool { tool: String, message: String },

    #[error("invalid account name '{name}': {reason}")]
    InvalidName { name: String, reason: &'static str },
    #[error("invalid command name '{name}': {reason}")]
    InvalidCommand { name: String, reason: &'static str },
    #[error("'{0}' is already the name or command of another account")]
    DuplicateName(String),
    #[error("the command name '{0}' would clash with another account's name or command")]
    DuplicateCommand(String),
    #[error("no account matches '{0}'")]
    UnknownAccount(String),
    #[error("'{0}' is the active account; switch to another account first")]
    AccountIsActive(String),
    #[error("there is no previous account to go back to")]
    NoPreviousAccount,

    #[error(
        "no {0} accounts yet; run `yeehaw init <name>{option}` to name the account that is logged in now",
        option = .0.cli_option()
    )]
    NotInitialized(Service),
    #[error("Yee-haw is already set up for {0}")]
    AlreadyInitialized(Service),
    #[error("a claude-switch setup was found; run `yeehaw import` to bring it in")]
    LegacySetupFound,
    #[error("no claude-switch setup was found")]
    NoLegacySetup,

    #[error("no chat matches '{0}'")]
    UnknownChat(String),
    #[error("{count} chats match '{query}'; use more of the chat's id")]
    AmbiguousChat { query: String, count: usize },
    #[error("sending a chat of Codex to a ChatGPT account is not supported yet")]
    CodexChatToChatGpt,
    #[error("sending chats is only possible on macOS so far")]
    ChatLinksNotSupported,
    #[error(
        "'{account}' is not logged in to {app} yet; switch to it and log in once first",
        app = .service.desktop_app()
    )]
    NotSignedIn { service: Service, account: String },
    #[error("the Codex program was not found in the ChatGPT app; update the app and try again")]
    CodexNotFound,
    #[error("the chat '{0}' does not say which folder it works in, which ChatGPT needs to know")]
    ChatWithoutFolder(String),
    #[error(
        "ChatGPT did not take the chat '{0}': it is empty, or it was deleted in ChatGPT before"
    )]
    ChatNotTaken(String),
    #[error("the folder of the chat is gone: {}", .0.display())]
    ChatFolderGone(PathBuf),
    #[error("there is nothing in the chat '{0}' to send")]
    EmptyChat(String),

    #[error("another Yee-haw switch is in progress")]
    Busy,
    #[error("{app} was not found; install it, open it once and try again", app = .0.desktop_app())]
    DesktopNotInstalled(Service),
    #[error("{app} has no data yet; open it once and try again", app = .0.desktop_app())]
    DesktopNeverOpened(Service),
    #[error("{count} {cli} session(s) are running", cli = .service.cli())]
    SessionsRunning { service: Service, count: usize },
    #[error(
        "{app} did not quit within {seconds} seconds (a dialog may be open); quit it and try again",
        app = .service.desktop_app()
    )]
    QuitTimeout { service: Service, seconds: u64 },
    #[error("{0}")]
    Inconsistent(String),

    #[error("switching failed ({cause}); the previous account was restored")]
    RolledBack { cause: Box<Error> },
    #[error("switching failed ({cause}) and restoring the previous account also failed ({undo})")]
    RollbackFailed { cause: Box<Error>, undo: Box<Error> },
}

impl Error {
    pub(crate) fn io(context: impl Into<String>) -> impl FnOnce(io::Error) -> Error {
        let context = context.into();
        move |source| Error::Io { context, source }
    }

    pub(crate) fn io_at(action: &str, path: &Path) -> impl FnOnce(io::Error) -> Error {
        Self::io(format!("{action} {}", path.display()))
    }

    pub(crate) fn format(context: impl Into<String>, message: &dyn std::fmt::Display) -> Error {
        Error::Format {
            context: context.into(),
            message: message.to_string(),
        }
    }
}

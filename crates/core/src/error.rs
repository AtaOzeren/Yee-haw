use std::{io, path::Path};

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
    #[error("yeehaw-claude-{0} would clash with another account's name or command")]
    DuplicateCommand(String),
    #[error("no account matches '{0}'")]
    UnknownAccount(String),
    #[error("'{0}' is the active account; switch to another account first")]
    AccountIsActive(String),
    #[error("there is no previous account to go back to")]
    NoPreviousAccount,

    #[error("no accounts yet; run `yeehaw init <name>` to name the account that is logged in now")]
    NotInitialized,
    #[error("Yee-haw is already set up")]
    AlreadyInitialized,
    #[error("a claude-switch setup was found; run `yeehaw import` to bring it in")]
    LegacySetupFound,
    #[error("no claude-switch setup was found")]
    NoLegacySetup,

    #[error("another Yee-haw switch is in progress")]
    Busy,
    #[error("Claude Desktop was not found; install it, open it once and try again")]
    DesktopNotInstalled,
    #[error("Claude Desktop has no data yet; open it once and try again")]
    DesktopNeverOpened,
    #[error("{0} Claude Code session(s) are running")]
    ClaudeCodeRunning(usize),
    #[error(
        "Claude Desktop did not quit within {0} seconds (a dialog may be open); quit it and try again"
    )]
    QuitTimeout(u64),
    #[error("{0}")]
    Inconsistent(String),

    #[error("switching failed ({cause}); the previous account was restored")]
    RolledBack { cause: Box<Error> },
    #[error("switching failed ({cause}) and restoring the previous account also failed ({undo})")]
    RollbackFailed { cause: Box<Error>, undo: Box<Error> },

    #[error("this platform is not supported yet")]
    UnsupportedPlatform,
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

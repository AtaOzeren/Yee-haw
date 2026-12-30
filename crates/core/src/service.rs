//! The services whose accounts Yee-haw switches, and what each one calls its parts. The two have
//! nothing to do with each other: each has its own list of accounts and its own active one.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    Claude,
    ChatGpt,
}

impl Service {
    pub const ALL: [Self; 2] = [Self::Claude, Self::ChatGpt];

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::ChatGpt => "ChatGPT",
        }
    }

    pub fn desktop_app(self) -> &'static str {
        match self {
            Self::Claude => "Claude Desktop",
            Self::ChatGpt => "ChatGPT",
        }
    }

    /// The command line tool that shares the account with the desktop app.
    pub fn cli(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::ChatGpt => "Codex",
        }
    }

    /// What `yeehaw --service` and the settings files call it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::ChatGpt => "chatgpt",
        }
    }

    /// The start of the name of every account command, such as `yeehaw-claude-ata`.
    pub fn command_prefix(self) -> &'static str {
        match self {
            Self::Claude => "yeehaw-claude-",
            Self::ChatGpt => "yeehaw-chatgpt-",
        }
    }

    /// The option a `yeehaw` command needs to mean this service; Claude is what it means without.
    pub fn cli_option(self) -> &'static str {
        match self {
            Self::Claude => "",
            Self::ChatGpt => " --service chatgpt",
        }
    }

    /// The list of accounts, in [`crate::Environment::yeehaw_dir`]. Claude's keeps the name it
    /// had when there was only Claude.
    pub fn registry_file(self) -> &'static str {
        match self {
            Self::Claude => "accounts.toml",
            Self::ChatGpt => "chatgpt-accounts.toml",
        }
    }
}

impl fmt::Display for Service {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn services_never_share_files_or_commands() {
        let distinct = |of: fn(Service) -> &'static str| {
            Service::ALL
                .map(of)
                .into_iter()
                .collect::<HashSet<_>>()
                .len()
        };
        assert_eq!(distinct(Service::registry_file), Service::ALL.len());
        assert_eq!(distinct(Service::command_prefix), Service::ALL.len());
    }

    #[test]
    fn the_id_is_also_the_name_in_json() {
        for service in Service::ALL {
            assert_eq!(serde_json::to_value(service).unwrap(), service.id());
        }
    }
}

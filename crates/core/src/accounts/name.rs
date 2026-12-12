use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fmt;

const MAX_LENGTH: usize = 32;
const FALLBACK_COMMAND: &str = "account";

/// The name a user gives an account, such as `ata`, `Work` or `Side Project`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DisplayName(String);

impl DisplayName {
    pub fn parse(raw: &str) -> Result<Self> {
        let invalid = |reason| Error::InvalidName {
            name: raw.to_owned(),
            reason,
        };
        let trimmed = raw.trim();
        let length = trimmed.chars().count();
        if length == 0 {
            return Err(invalid("it is empty"));
        }
        if length > MAX_LENGTH {
            return Err(invalid("it is longer than 32 characters"));
        }
        if trimmed.chars().any(char::is_control) {
            return Err(invalid("it contains control characters"));
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Names are compared without regard to case: `Work` and `work` are the same account.
    pub fn matches(&self, query: &str) -> bool {
        self.0.to_lowercase() == query.trim().to_lowercase()
    }
}

impl TryFrom<String> for DisplayName {
    type Error = Error;
    fn try_from(raw: String) -> Result<Self> {
        Self::parse(&raw)
    }
}

impl From<DisplayName> for String {
    fn from(name: DisplayName) -> Self {
        name.0
    }
}

impl fmt::Display for DisplayName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The part after `yeehaw-claude-` in an account's terminal command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CommandName(String);

impl CommandName {
    pub fn parse(raw: &str) -> Result<Self> {
        let invalid = |reason| Error::InvalidCommand {
            name: raw.to_owned(),
            reason,
        };
        if raw.is_empty() || raw.len() > MAX_LENGTH {
            return Err(invalid("it must be 1 to 32 characters"));
        }
        let allowed =
            |character: char| character.is_ascii_lowercase() || character.is_ascii_digit();
        if !raw
            .split('-')
            .all(|part| !part.is_empty() && part.chars().all(allowed))
        {
            return Err(invalid(
                "use lowercase letters and digits, joined by single hyphens",
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    /// `Side Project` becomes `side-project`, `Ahmet Öz` becomes `ahmet-oz`.
    pub fn derive_from(name: &DisplayName) -> Self {
        let ascii = deunicode::deunicode(name.as_str()).to_lowercase();
        let words: Vec<&str> = ascii
            .split(|character: char| !character.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        let joined = words.join("-");
        let shortened = truncate_at_hyphen(&joined, MAX_LENGTH);
        if shortened.is_empty() {
            Self(FALLBACK_COMMAND.to_owned())
        } else {
            Self(shortened.to_owned())
        }
    }

    /// `ahmet` with suffix 2 becomes `ahmet-2`, shortened if needed to stay within the limit.
    #[must_use]
    pub fn with_suffix(&self, suffix: u32) -> Self {
        let ending = format!("-{suffix}");
        let base = truncate_at_hyphen(&self.0, MAX_LENGTH - ending.len());
        Self(format!("{base}{ending}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn truncate_at_hyphen(text: &str, limit: usize) -> &str {
    let shortened = if text.len() > limit {
        &text[..limit]
    } else {
        text
    };
    shortened.trim_end_matches('-')
}

impl TryFrom<String> for CommandName {
    type Error = Error;
    fn try_from(raw: String) -> Result<Self> {
        Self::parse(&raw)
    }
}

impl From<CommandName> for String {
    fn from(name: CommandName) -> Self {
        name.0
    }
}

impl fmt::Display for CommandName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn derived(name: &str) -> String {
        CommandName::derive_from(&DisplayName::parse(name).unwrap()).0
    }

    #[test]
    fn display_name_is_trimmed() {
        assert_eq!(DisplayName::parse("  ata ").unwrap().as_str(), "ata");
    }

    #[test]
    fn display_name_accepts_spaces_turkish_letters_and_emoji() {
        for name in ["Side Project", "Ahmet Öz", "İş", "🤠 Sheriff"] {
            assert!(DisplayName::parse(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn display_name_rejects_empty_and_blank() {
        assert!(DisplayName::parse("").is_err());
        assert!(DisplayName::parse("   ").is_err());
    }

    #[test]
    fn display_name_length_limit_counts_characters_not_bytes() {
        assert!(DisplayName::parse(&"ö".repeat(32)).is_ok());
        assert!(DisplayName::parse(&"a".repeat(33)).is_err());
    }

    #[test]
    fn display_name_rejects_control_characters() {
        assert!(DisplayName::parse("ata\nahmet").is_err());
    }

    #[test]
    fn display_name_matching_ignores_case_and_surrounding_spaces() {
        let name = DisplayName::parse("Work").unwrap();
        assert!(name.matches(" work "));
        assert!(name.matches("WORK"));
        assert!(!name.matches("works"));
    }

    #[test]
    fn command_name_is_derived_from_display_name() {
        assert_eq!(derived("ata"), "ata");
        assert_eq!(derived("Side Project"), "side-project");
        assert_eq!(derived("Ahmet Öz"), "ahmet-oz");
        assert_eq!(derived("Şule Çağlı"), "sule-cagli");
        assert_eq!(derived("  --Work!!  2  "), "work-2");
    }

    #[test]
    fn command_name_falls_back_when_nothing_is_usable() {
        assert_eq!(derived("!!!"), FALLBACK_COMMAND);
    }

    #[test]
    fn command_name_stays_within_limit_without_trailing_hyphen() {
        // Transliteration can make a short name long: each of these becomes a whole word.
        let command = derived("北京北京北京北京北京北京");
        assert!(command.starts_with("bei-jing-"));
        assert!(command.len() <= MAX_LENGTH);
        assert!(!command.ends_with('-'));
    }

    #[test]
    fn command_name_suffix_keeps_limit() {
        let long = CommandName::parse(&"a".repeat(32)).unwrap();
        let suffixed = long.with_suffix(12);
        assert_eq!(suffixed.as_str().len(), MAX_LENGTH);
        assert!(suffixed.as_str().ends_with("-12"));
        assert_eq!(
            CommandName::parse("ahmet").unwrap().with_suffix(2).as_str(),
            "ahmet-2"
        );
    }

    #[test]
    fn command_name_parse_enforces_format() {
        assert!(CommandName::parse("side-project").is_ok());
        assert!(CommandName::parse("work2").is_ok());
        for invalid in ["", "Work", "side--project", "-ata", "ata-", "ata_1", "öz"] {
            assert!(CommandName::parse(invalid).is_err(), "{invalid}");
        }
        assert!(CommandName::parse(&"a".repeat(33)).is_err());
    }
}

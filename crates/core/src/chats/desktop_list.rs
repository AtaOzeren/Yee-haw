//! The list of chats in the Code tab of Claude Desktop. It has one folder per account and
//! organization, and only the one of the account that is logged in is shown.

use super::{ChatId, title_line};
use crate::{Error, Result, fs_util};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use uuid::Uuid;

const LISTS_FOLDER: &str = "claude-code-sessions";
const SETTINGS_FILE: &str = "config.json";
const RECORD_PREFIX: &str = "local_";
const DELETED_PREFIX: &str = "deleted_";

/// One chat in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    pub id: ChatId,
    pub title: String,
    pub folder: Option<PathBuf>,
    pub last_active: SystemTime,
    /// What the chat was called before it was rewound or cleared.
    pub earlier: Vec<ChatId>,
    /// Lists of accounts that used the app earlier can lie next to the one that is shown.
    pub is_shown: bool,
}

#[derive(Debug, Default)]
pub(crate) struct DesktopList {
    pub(super) entries: Vec<Entry>,
    pub(super) deleted: Vec<ChatId>,
}

impl DesktopList {
    /// Reads every list in a Claude Desktop data folder.
    pub fn read(data_dir: &Path) -> Result<Self> {
        let shown = SignedIn::read(data_dir)?.and_then(|signed_in| signed_in.list_in(data_dir));
        let mut list = Self::default();
        for account in fs_util::folder_entries(&data_dir.join(LISTS_FOLDER))? {
            if !account.is_dir() {
                continue;
            }
            for organization in fs_util::folder_entries(&account)? {
                if organization.is_dir() {
                    let is_shown = shown.as_ref() == Some(&organization);
                    list.add_folder(&organization, is_shown)?;
                }
            }
        }
        Ok(list)
    }

    fn add_folder(&mut self, folder: &Path, is_shown: bool) -> Result<()> {
        for file in fs_util::folder_entries(folder)? {
            let Some(name) = file.file_stem().and_then(|name| name.to_str()) else {
                continue;
            };
            if let Some(id) = name.strip_prefix(DELETED_PREFIX) {
                self.deleted.extend(id.parse::<ChatId>());
            } else if name.starts_with(RECORD_PREFIX) {
                self.entries.extend(read_entry(&file, is_shown)?);
            }
        }
        Ok(())
    }
}

/// Whether someone is logged in to Claude Desktop with this data folder.
pub(crate) fn is_signed_in(data_dir: &Path) -> Result<bool> {
    Ok(SignedIn::read(data_dir)?.is_some())
}

struct SignedIn {
    account: Uuid,
    organization: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    last_known_account_uuid: Option<String>,
    last_active_org_uuid: Option<String>,
}

impl SignedIn {
    fn read(data_dir: &Path) -> Result<Option<Self>> {
        let path = data_dir.join(SETTINGS_FILE);
        let Some(text) = fs_util::read_optional(&path)? else {
            return Ok(None);
        };
        let settings: Settings = serde_json::from_str(&text)
            .map_err(|error| Error::format(path.display().to_string(), &error))?;
        // They name folders, so nothing but an id may get through.
        let id = |text: Option<String>| text.and_then(|text| Uuid::try_parse(&text).ok());
        Ok(id(settings.last_known_account_uuid).map(|account| Self {
            account,
            organization: id(settings.last_active_org_uuid),
        }))
    }

    fn list_in(&self, data_dir: &Path) -> Option<PathBuf> {
        let organization = self.organization?.hyphenated().to_string();
        let account = self.account.hyphenated().to_string();
        Some(data_dir.join(LISTS_FOLDER).join(account).join(organization))
    }
}

/// The parts of Claude Desktop's record of a chat that Yee-haw needs.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    cli_session_id: Uuid,
    #[serde(default)]
    title: String,
    cwd: Option<PathBuf>,
    last_activity_at: u64,
    #[serde(default)]
    prior_cli_session_ids: Vec<Uuid>,
}

/// `None` for a record in a form Yee-haw does not know, such as one without a transcript on this
/// computer. The transcript alone is enough to list a chat, so one record must not hide the rest.
fn read_entry(file: &Path, is_shown: bool) -> Result<Option<Entry>> {
    let Some(text) = fs_util::read_optional(file)? else {
        return Ok(None);
    };
    let Ok(record) = serde_json::from_str::<Record>(&text) else {
        return Ok(None);
    };
    let since_epoch = Duration::from_millis(record.last_activity_at);
    let Some(last_active) = SystemTime::UNIX_EPOCH.checked_add(since_epoch) else {
        return Ok(None);
    };
    Ok(Some(Entry {
        id: ChatId(record.cli_session_id),
        title: title_line(&record.title),
        folder: record.cwd,
        last_active,
        earlier: record
            .prior_cli_session_ids
            .into_iter()
            .map(ChatId)
            .collect(),
        is_shown,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    fn with_settings(text: &str) -> tempfile::TempDir {
        let data_dir = tempfile::tempdir().unwrap();
        fs::write(data_dir.path().join(SETTINGS_FILE), text).unwrap();
        data_dir
    }

    #[test]
    fn only_a_known_account_counts_as_signed_in() {
        let empty = tempfile::tempdir().unwrap();
        assert!(!is_signed_in(empty.path()).unwrap());
        assert!(!is_signed_in(&empty.path().join("missing")).unwrap());

        let account = "60ed1ad4-6366-4d74-a704-8ae7860e2ceb";
        for (settings, expected) in [
            (json!({}), false),
            (json!({"lastKnownAccountUuid": null}), false),
            (json!({"lastKnownAccountUuid": ""}), false),
            (json!({"lastKnownAccountUuid": "../../elsewhere"}), false),
            (json!({"lastKnownAccountUuid": account}), true),
        ] {
            let data_dir = with_settings(&settings.to_string());
            assert_eq!(is_signed_in(data_dir.path()).unwrap(), expected);
        }
    }

    #[test]
    fn unreadable_settings_are_an_error() {
        let data_dir = with_settings("{");
        assert!(is_signed_in(data_dir.path()).is_err());
    }

    #[test]
    fn a_data_folder_without_lists_has_no_chats() {
        let data_dir = tempfile::tempdir().unwrap();
        let list = DesktopList::read(data_dir.path()).unwrap();
        assert!(list.entries.is_empty() && list.deleted.is_empty());
    }
}

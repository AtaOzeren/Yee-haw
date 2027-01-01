//! Chats of Claude Code and Codex on this computer. They belong to no account; only the lists in
//! Claude Desktop do, one per account.

mod conversion;
mod desktop_list;
mod transcript;

pub(crate) use conversion::{Draft, NewTranscript};
pub use conversion::{Message, Speaker};
pub(crate) use desktop_list::{DesktopList, is_signed_in};

use crate::{Error, Result, Service, accounts::Account, fs_util, platform::CodexThread};
use desktop_list::Entry;
use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
    time::SystemTime,
};
use transcript::TranscriptInfo;
use uuid::Uuid;

const TRANSCRIPT_EXTENSION: &str = "jsonl";
const UNTITLED: &str = "Untitled chat";
const LONGEST_TITLE: usize = 80;

/// A chat of Claude Code, or a thread of Codex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChatId(Uuid);

impl ChatId {
    /// The link that makes Claude Desktop open the chat and list it for the account in use.
    pub(crate) fn claude_link(self) -> String {
        format!("claude://resume?session={self}")
    }

    /// The link that makes the ChatGPT app open one of Codex's threads.
    pub(crate) fn codex_link(self) -> String {
        format!("codex://threads/{self}")
    }
}

impl fmt::Display for ChatId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.hyphenated().fmt(formatter)
    }
}

impl FromStr for ChatId {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        Uuid::try_parse(text)
            .map(Self)
            .map_err(|_| Error::UnknownChat(text.to_owned()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub id: ChatId,
    /// Whose command line tool the chat is of.
    pub home: Service,
    pub title: String,
    /// The folder the chat works in.
    pub folder: Option<PathBuf>,
    pub last_active: SystemTime,
    /// The accounts whose desktop app lists the chat; none for a chat of the terminal. All ChatGPT
    /// accounts share the chats of Codex.
    pub listed_by: Vec<Account>,
}

/// The chat whose title is `query`, or whose id starts with it.
pub fn find<'c>(chats: &'c [Chat], query: &str) -> Result<&'c Chat> {
    let wanted = query.trim().to_lowercase();
    let matches: Vec<&Chat> = chats
        .iter()
        .filter(|chat| {
            !wanted.is_empty()
                && (chat.id.to_string().starts_with(&wanted) || chat.title.to_lowercase() == wanted)
        })
        .collect();
    match matches[..] {
        [] => Err(Error::UnknownChat(query.to_owned())),
        [chat] => Ok(chat),
        _ => Err(Error::AmbiguousChat {
            query: query.to_owned(),
            count: matches.len(),
        }),
    }
}

/// A title as one short line. It can come from a prompt, which can hold anything, even characters
/// that control the terminal it is shown in.
fn title_line(text: &str) -> String {
    let visible = text.replace(|character: char| character.is_control(), " ");
    let line = visible.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LONGEST_TITLE {
        return line;
    }
    let shortened: String = line.chars().take(LONGEST_TITLE - 1).collect();
    format!("{}…", shortened.trim_end())
}

/// The chats of Codex, the one used last first.
pub(crate) fn of_codex(threads: Vec<CodexThread>, accounts: &[Account]) -> Vec<Chat> {
    let mut chats: Vec<Chat> = threads
        .into_iter()
        .map(|thread| Chat {
            id: thread.id,
            home: Service::ChatGpt,
            title: titled(title_line(&thread.title)),
            folder: Some(thread.folder),
            last_active: thread.last_active,
            listed_by: accounts.to_vec(),
        })
        .collect();
    sort(&mut chats);
    chats
}

fn sort(chats: &mut [Chat]) {
    chats.sort_by_key(|chat| std::cmp::Reverse(chat.last_active));
}

fn titled(title: String) -> String {
    if title.is_empty() {
        UNTITLED.to_owned()
    } else {
        title
    }
}

/// Every chat with a transcript in `projects_dir`, the one used last first.
pub(crate) fn all(projects_dir: &Path, lists: &[(Account, DesktopList)]) -> Result<Vec<Chat>> {
    let index = ListIndex::of(lists);
    let mut chats: Vec<Chat> = transcripts(projects_dir)?
        .into_iter()
        .filter(|(id, _)| !index.is_left_over(*id))
        .map(|(id, file)| index.chat(id, &file))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    sort(&mut chats);
    Ok(chats)
}

pub(crate) fn transcript_of(projects_dir: &Path, id: ChatId) -> Result<PathBuf> {
    transcripts(projects_dir)?
        .remove(&id)
        .ok_or_else(|| Error::UnknownChat(id.to_string()))
}

/// Claude Code keeps one folder per working folder, and a transcript per chat in it.
fn transcripts(projects_dir: &Path) -> Result<HashMap<ChatId, PathBuf>> {
    let mut found = HashMap::new();
    for folder in fs_util::folder_entries(projects_dir)? {
        if !folder.is_dir() {
            continue;
        }
        for file in fs_util::folder_entries(&folder)? {
            if let Some(id) = transcript_id(&file) {
                found.insert(id, file);
            }
        }
    }
    Ok(found)
}

fn transcript_id(file: &Path) -> Option<ChatId> {
    let is_transcript = file
        .extension()
        .is_some_and(|extension| extension == TRANSCRIPT_EXTENSION);
    is_transcript
        .then(|| file.file_stem()?.to_str()?.parse().ok())
        .flatten()
}

/// What the lists of all accounts say about each chat.
struct ListIndex<'l> {
    /// The newest entry of each chat: a list an account no longer shows can hold an old one.
    newest: HashMap<ChatId, &'l Entry>,
    listed_by: HashMap<ChatId, Vec<&'l Account>>,
    /// Deleted chats, and what a chat was before it was rewound or cleared. Their transcripts can
    /// stay for a long time.
    left_over: HashSet<ChatId>,
}

impl<'l> ListIndex<'l> {
    fn of(lists: &'l [(Account, DesktopList)]) -> Self {
        let mut index = Self {
            newest: HashMap::new(),
            listed_by: HashMap::new(),
            left_over: HashSet::new(),
        };
        for (account, list) in lists {
            for entry in &list.entries {
                index.add(account, entry);
            }
            index.left_over.extend(&list.deleted);
        }
        index
    }

    fn add(&mut self, account: &'l Account, entry: &'l Entry) {
        self.left_over.extend(&entry.earlier);
        if entry.is_shown {
            let accounts = self.listed_by.entry(entry.id).or_default();
            if !accounts.iter().any(|listed| listed.id == account.id) {
                accounts.push(account);
            }
        }
        self.newest
            .entry(entry.id)
            .and_modify(|known| {
                if entry.last_active > known.last_active {
                    *known = entry;
                }
            })
            .or_insert(entry);
    }

    /// Deleted in one account, a chat can still be in the list of another.
    fn is_left_over(&self, id: ChatId) -> bool {
        self.left_over.contains(&id) && !self.listed_by.contains_key(&id)
    }

    /// `None` when the transcript was deleted meanwhile.
    fn chat(&self, id: ChatId, transcript: &Path) -> Result<Option<Chat>> {
        let entry = self.newest.get(&id).copied();
        let listed_by = self
            .listed_by
            .get(&id)
            .map_or_default(|accounts| accounts.iter().copied().cloned().collect());
        if let Some(entry) = entry.filter(|entry| !entry.title.is_empty()) {
            return Ok(Some(Chat {
                id,
                home: Service::Claude,
                title: entry.title.clone(),
                folder: entry.folder.clone(),
                last_active: entry.last_active,
                listed_by,
            }));
        }
        let Some(info) = TranscriptInfo::read(transcript)? else {
            return Ok(None);
        };
        Ok(Some(Chat {
            id,
            home: Service::Claude,
            title: titled(info.title.unwrap_or_default()),
            folder: entry.and_then(|entry| entry.folder.clone()).or(info.folder),
            last_active: entry.map_or(info.last_active, |entry| entry.last_active),
            listed_by,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = "5cf255c5-b3e4-4c0f-b9e2-61464d45338c";
    const SECOND: &str = "5cf2aaaa-b3e4-4c0f-b9e2-61464d45338c";

    fn chat(id: &str, title: &str) -> Chat {
        Chat {
            id: id.parse().unwrap(),
            home: Service::Claude,
            title: title.to_owned(),
            folder: None,
            last_active: SystemTime::UNIX_EPOCH,
            listed_by: Vec::new(),
        }
    }

    #[test]
    fn a_chat_is_found_by_its_title_or_the_start_of_its_id() {
        let chats = [chat(FIRST, "Fix the login"), chat(SECOND, "Tray icon")];
        for query in [
            "5cf255",
            "5CF255C5",
            FIRST,
            "fix the LOGIN",
            " Fix the login ",
        ] {
            assert_eq!(find(&chats, query).unwrap(), &chats[0], "{query}");
        }
    }

    #[test]
    fn no_chat_is_guessed() {
        let chats = [chat(FIRST, "Login"), chat(SECOND, "Login")];
        for query in ["5cf2", "login"] {
            let error = find(&chats, query).unwrap_err();
            assert!(matches!(error, Error::AmbiguousChat { count: 2, .. }));
        }
        for query in ["", "  ", "Log", "ffff"] {
            assert!(matches!(find(&chats, query), Err(Error::UnknownChat(_))));
        }
    }

    #[test]
    fn a_title_is_one_short_line_without_control_characters() {
        assert_eq!(title_line(" Fix\n\tthe  login "), "Fix the login");
        assert_eq!(title_line("\u{1b}[31mred\u{7}"), "[31mred");
        assert_eq!(title_line(" \n "), "");
        let longest = "ş".repeat(LONGEST_TITLE);
        assert_eq!(title_line(&longest), longest);
        let shortened = title_line(&format!("{longest}x"));
        assert_eq!(shortened.chars().count(), LONGEST_TITLE);
        assert!(shortened.ends_with('…'));
    }

    #[test]
    fn only_an_id_gets_into_a_link() {
        let id: ChatId = FIRST.parse().unwrap();
        assert_eq!(id.claude_link(), format!("claude://resume?session={FIRST}"));
        assert_eq!(id.codex_link(), format!("codex://threads/{FIRST}"));
        for text in ["", "5cf255c5", "x&cwd=/tmp", "../secret"] {
            assert!(text.parse::<ChatId>().is_err(), "{text}");
        }
    }
}

//! What a transcript says about its chat. Transcripts can be tens of megabytes, so only their two
//! ends are read: the folder is near the start, and Claude Code repeats the title near the end.

use super::title_line;
use crate::{Error, Result};
use serde::Deserialize;
use std::{
    fs::File,
    io::{self, ErrorKind, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

const END_SIZE: u64 = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct TranscriptInfo {
    pub title: Option<String>,
    pub folder: Option<PathBuf>,
    pub last_active: SystemTime,
}

impl TranscriptInfo {
    /// `None` when there is no such transcript (any more).
    pub fn read(path: &Path) -> Result<Option<Self>> {
        match Self::read_ends(path) {
            Ok(info) => Ok(Some(info)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::io_at("reading", path)(error)),
        }
    }

    fn read_ends(path: &Path) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let metadata = file.metadata()?;
        let start = read_at(&mut file, 0)?;
        let end = read_at(&mut file, metadata.len().saturating_sub(END_SIZE))?;
        Ok(Self {
            title: title_in(&end),
            folder: folder_in(&start),
            last_active: metadata.modified()?,
        })
    }
}

fn read_at(file: &mut File, position: u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(position))?;
    let mut bytes = Vec::new();
    file.take(END_SIZE).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The lines about the title; one cut off at the edge of what was read counts as any other line.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum TitleLine {
    CustomTitle { custom_title: String },
    AiTitle { ai_title: String },
    LastPrompt { last_prompt: String },
}

/// The title the user or the app gave, or else the one Claude made up, or else the last prompt.
fn title_in(end: &[u8]) -> Option<String> {
    let (mut custom, mut made_up, mut prompt) = (None, None, None);
    for line in lines(end) {
        match serde_json::from_slice(line) {
            Ok(TitleLine::CustomTitle { custom_title }) => custom = Some(custom_title),
            Ok(TitleLine::AiTitle { ai_title }) => made_up = Some(ai_title),
            Ok(TitleLine::LastPrompt { last_prompt }) => prompt = Some(last_prompt),
            Err(_) => {}
        }
    }
    [custom, made_up, prompt]
        .into_iter()
        .flatten()
        .map(|title| title_line(&title))
        .find(|title| !title.is_empty())
}

#[derive(Deserialize)]
struct FolderLine {
    cwd: PathBuf,
}

fn folder_in(start: &[u8]) -> Option<PathBuf> {
    lines(start)
        .find_map(|line| serde_json::from_slice::<FolderLine>(line).ok())
        .map(|line| line.cwd)
}

fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|byte| *byte == b'\n')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    fn info(contents: &str) -> TranscriptInfo {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("chat.jsonl");
        fs::write(&path, contents).unwrap();
        TranscriptInfo::read(&path).unwrap().unwrap()
    }

    fn title(lines: &[serde_json::Value]) -> Option<String> {
        let lines: Vec<String> = lines.iter().map(ToString::to_string).collect();
        info(&lines.join("\n")).title
    }

    #[test]
    fn a_given_title_wins_over_a_made_up_one_and_the_prompt() {
        let given = json!({"type": "custom-title", "customTitle": "Login", "sessionId": "x"});
        let made_up = json!({"type": "ai-title", "aiTitle": "Fixing the login"});
        let prompt = json!({"type": "last-prompt", "lastPrompt": "fix it"});
        let all = [given, made_up, prompt];
        assert_eq!(title(&all).as_deref(), Some("Login"));
        assert_eq!(title(&all[1..]).as_deref(), Some("Fixing the login"));
        assert_eq!(title(&all[2..]).as_deref(), Some("fix it"));
        assert_eq!(title(&[]), None);
    }

    #[test]
    fn the_last_title_counts_and_an_empty_one_does_not() {
        let named = |name: &str| json!({"type": "custom-title", "customTitle": name});
        assert_eq!(title(&[named("Old"), named("New")]).as_deref(), Some("New"));
        let prompt = json!({"type": "last-prompt", "lastPrompt": "fix it"});
        assert_eq!(title(&[named("  "), prompt]).as_deref(), Some("fix it"));
    }

    #[test]
    fn both_ends_of_a_large_transcript_are_enough() {
        let folder = json!({"type": "user", "cwd": "/work/yee-haw"});
        let title = json!({"type": "custom-title", "customTitle": "Login"});
        // Two-byte letters, so that the cut can fall inside one.
        let middle = "ş".repeat(usize::try_from(END_SIZE).unwrap() * 2);
        for shift in ["", "x"] {
            let info = info(&format!("{folder}\n{middle}{shift}\n{title}\n"));
            assert_eq!(info.title.as_deref(), Some("Login"));
            assert_eq!(info.folder.as_deref(), Some(Path::new("/work/yee-haw")));
        }
    }

    #[test]
    fn a_transcript_of_something_else_has_no_title_or_folder() {
        let info = info("not json\n{\"type\":\"mystery\"}\n[1, 2]\n");
        assert_eq!((info.title, info.folder), (None, None));
    }

    #[test]
    fn a_missing_transcript_is_no_error() {
        let folder = tempfile::tempdir().unwrap();
        let info = TranscriptInfo::read(&folder.path().join("gone.jsonl")).unwrap();
        assert_eq!(info, None);
    }
}

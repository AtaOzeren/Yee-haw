//! Writes a chat from elsewhere as a transcript of Claude Code, which then opens it as its own.

use super::{ChatId, TRANSCRIPT_EXTENSION};
use crate::{Result, fs_util};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};
use uuid::Uuid;

/// How much of a chat is written. Claude has to read all of it before its first answer, and about
/// 100,000 tokens leave room to go on.
const MOST_TEXT: usize = 400_000;
/// How much of that the details of Codex's work may take; older work is only summarized.
const MOST_DETAIL: usize = 200_000;
/// Claude Code's limit for the name of a project folder.
const LONGEST_FOLDER_NAME: usize = 200;
/// A version of Claude Code whose transcripts look like this.
const FORMAT_VERSION: &str = "2.1.278";
const NOTE: &str = "[This chat was started in ChatGPT's Codex and continues here. What Codex did is \
                    told in brackets; use your own tools for new work.]";
const SHORTENED_NOTE: &str = "[Its earlier messages stayed in ChatGPT because the chat is long.]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    User,
    Assistant,
}

/// Something said in a chat, or done by the assistant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub speaker: Speaker,
    pub text: String,
    /// Stands in for the text of work that is too long ago; words have none.
    pub summary: Option<String>,
    pub time: SystemTime,
}

pub(crate) struct NewTranscript<'a> {
    pub title: &'a str,
    /// The folder the chat works in.
    pub folder: &'a Path,
    pub messages: &'a [Message],
}

/// A transcript that is deleted again unless it is kept.
pub(crate) struct Draft {
    pub id: ChatId,
    file: Option<PathBuf>,
}

impl Draft {
    pub fn keep(mut self) {
        self.file = None;
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        if let Some(file) = &self.file {
            // A chat left over is no harm, and the error that led here matters more.
            let _ = fs_util::remove_file_if_present(file);
        }
    }
}

impl NewTranscript<'_> {
    pub fn write(&self, projects_dir: &Path) -> Result<Draft> {
        let id = ChatId(Uuid::new_v4());
        let folder = projects_dir.join(folder_name(self.folder));
        fs_util::create_private_dir(&folder)?;
        let file = folder.join(format!("{id}.{TRANSCRIPT_EXTENSION}"));
        fs_util::write_atomically(&file, self.lines(id).as_bytes())?;
        Ok(Draft {
            id,
            file: Some(file),
        })
    }

    fn lines(&self, id: ChatId) -> String {
        let mut parent = Value::Null;
        let mut lines = Vec::new();
        for turn in turns(self.messages) {
            let line_id = Uuid::new_v4();
            let line = json!({
                "parentUuid": parent,
                "isSidechain": false,
                "userType": "external",
                "entrypoint": "cli",
                "cwd": self.folder,
                "sessionId": id.to_string(),
                "version": FORMAT_VERSION,
                "type": turn.speaker.role(),
                "message": turn.message(line_id),
                "uuid": line_id,
                "timestamp": timestamp(turn.time),
            });
            lines.push(line.to_string());
            parent = json!(line_id);
        }
        // Claude Code and Yee-haw look for the title near the end.
        let title =
            json!({"type": "custom-title", "customTitle": self.title, "sessionId": id.to_string()});
        lines.push(title.to_string());
        lines.join("\n") + "\n"
    }
}

/// Everything one side said before the other spoke again.
struct Turn {
    speaker: Speaker,
    text: String,
    time: SystemTime,
}

impl Speaker {
    fn role(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }
}

impl Turn {
    fn message(&self, id: Uuid) -> Value {
        match self.speaker {
            Speaker::User => json!({"role": "user", "content": self.text}),
            Speaker::Assistant => json!({
                "id": format!("msg_{}", id.simple()),
                "type": "message",
                "role": "assistant",
                // What Claude Code calls messages that no model of Claude wrote.
                "model": "<synthetic>",
                "content": [{"type": "text", "text": self.text}],
                "stop_reason": "end_turn",
                "stop_sequence": null,
                "usage": {"input_tokens": 0, "output_tokens": 0},
            }),
        }
    }
}

/// The user always speaks first, because of the note.
fn turns(messages: &[Message]) -> Vec<Turn> {
    let recent = fitting(messages);
    let mut note = NOTE.to_owned();
    if recent.len() < messages.len() {
        note = format!("{note}\n{SHORTENED_NOTE}");
    }
    let mut turns = vec![Turn {
        speaker: Speaker::User,
        text: note,
        time: messages
            .first()
            .map_or(SystemTime::UNIX_EPOCH, |message| message.time),
    }];
    for (speaker, text, time) in recent {
        match turns.last_mut() {
            Some(turn) if turn.speaker == speaker => {
                turn.text.push_str("\n\n");
                turn.text.push_str(text);
            }
            _ => turns.push(Turn {
                speaker,
                text: text.to_owned(),
                time,
            }),
        }
    }
    turns
}

/// The latest messages that fit, with the details of the latest work.
fn fitting(messages: &[Message]) -> Vec<(Speaker, &str, SystemTime)> {
    let mut room = MOST_TEXT;
    let mut room_for_details = MOST_DETAIL;
    let mut recent = Vec::new();
    for message in messages.iter().rev() {
        let text = match &message.summary {
            Some(summary) if message.text.len() > room_for_details => {
                // From here back everything is summarized, not just what happens to be long.
                room_for_details = 0;
                summary
            }
            Some(_) => {
                room_for_details -= message.text.len();
                &message.text
            }
            None => &message.text,
        };
        if text.len() > room {
            break;
        }
        room -= text.len();
        recent.push((message.speaker, text.as_str(), message.time));
    }
    recent.reverse();
    recent
}

/// Claude Code names the folder after the path. It marks longer names in a way of its own, but
/// finds a chat by its id.
fn folder_name(folder: &Path) -> String {
    folder
        .to_string_lossy()
        .encode_utf16()
        .map(|unit| match char::from_u32(unit.into()) {
            Some(character) if character.is_ascii_alphanumeric() => character,
            _ => '-',
        })
        .take(LONGEST_FOLDER_NAME)
        .collect()
}

/// The time as JavaScript writes it: `2027-01-01T08:00:00.000Z`.
fn timestamp(time: SystemTime) -> String {
    const DAY: u64 = 24 * 60 * 60;

    let since_epoch = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = since_epoch.as_secs() % DAY;
    let (year, month, day) = date(since_epoch.as_secs() / DAY);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        since_epoch.subsec_millis()
    )
}

/// Year, month and day, counted in years that start in March: a leap day is then the last day.
fn date(days_since_1970: u64) -> (u64, u64, u64) {
    const DAYS_BEFORE_1970: u64 = 719_468;
    const DAYS_IN_400_YEARS: u64 = 146_097;

    let days = days_since_1970 + DAYS_BEFORE_1970;
    let day_of_era = days % DAYS_IN_400_YEARS;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = days / DAYS_IN_400_YEARS * 400 + year_of_era + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::transcript::TranscriptInfo;
    use std::{fs, time::Duration};

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn said(speaker: Speaker, text: &str) -> Message {
        Message {
            speaker,
            text: text.to_owned(),
            summary: None,
            time: at(60),
        }
    }

    fn done(text: &str, summary: &str) -> Message {
        Message {
            summary: Some(summary.to_owned()),
            ..said(Speaker::Assistant, text)
        }
    }

    #[test]
    fn a_transcript_reads_like_one_of_claude_code() {
        let projects = tempfile::tempdir().unwrap();
        let draft = NewTranscript {
            title: "Login",
            folder: Path::new("/work/çöl app"),
            messages: &[
                said(Speaker::User, "fix it"),
                done("[ran]", "[r]"),
                said(Speaker::Assistant, "Done."),
                said(Speaker::User, "thanks"),
            ],
        }
        .write(projects.path())
        .unwrap();
        let id = draft.id.to_string();
        let file = projects.path().join(format!("-work---l-app/{id}.jsonl"));
        draft.keep();

        let text = fs::read_to_string(&file).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let types: Vec<_> = lines
            .iter()
            .map(|line| line["type"].as_str().unwrap())
            .collect();
        assert_eq!(types, ["user", "assistant", "user", "custom-title"]);
        assert_eq!(lines[0]["parentUuid"], Value::Null);
        assert_eq!(lines[1]["parentUuid"], lines[0]["uuid"]);
        assert_eq!(lines[2]["parentUuid"], lines[1]["uuid"]);
        assert!(lines.iter().all(|line| line["sessionId"] == id.as_str()));
        assert_eq!(lines[0]["message"]["content"], format!("{NOTE}\n\nfix it"));
        assert_eq!(lines[1]["message"]["content"][0]["text"], "[ran]\n\nDone.");
        assert_eq!(lines[1]["timestamp"], "1970-01-01T00:01:00.000Z");

        let info = TranscriptInfo::read(&file).unwrap().unwrap();
        assert_eq!(info.title.as_deref(), Some("Login"));
        assert_eq!(info.folder.as_deref(), Some(Path::new("/work/çöl app")));
    }

    #[test]
    fn a_draft_nobody_keeps_is_deleted() {
        let projects = tempfile::tempdir().unwrap();
        let chat = NewTranscript {
            title: "Login",
            folder: Path::new("/work"),
            messages: &[],
        };
        let folder = projects.path().join("-work");
        let draft = chat.write(projects.path()).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        drop(draft);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    }

    #[test]
    fn old_work_is_summarized_and_words_are_kept() {
        let half = "x".repeat(MOST_DETAIL / 2);
        let messages = [
            said(Speaker::User, "start"),
            done("short but old", "[old]"),
            done(&half, "[first]"),
            done(&half, "[second]"),
            done("new", "[new]"),
        ];
        let texts: Vec<_> = fitting(&messages)
            .iter()
            .map(|(_, text, _)| *text)
            .collect();
        assert_eq!(texts, ["start", "[old]", "[first]", &half, "new"]);
    }

    #[test]
    fn a_chat_that_is_too_long_loses_its_start_and_says_so() {
        let long = "x".repeat(MOST_TEXT - 3);
        let messages = [
            said(Speaker::User, "start"),
            said(Speaker::Assistant, &long),
            said(Speaker::User, "end"),
        ];
        let turns = turns(&messages);
        assert!(turns[0].text.ends_with(SHORTENED_NOTE));
        let texts: Vec<_> = turns[1..].iter().map(|turn| turn.text.as_str()).collect();
        assert_eq!(texts, [&long, "end"]);
    }

    #[test]
    fn folder_names_are_claude_codes() {
        assert_eq!(folder_name(Path::new("/a/b_c.d 1")), "-a-b-c-d-1");
        assert_eq!(folder_name(Path::new("/🤠")), "---");
        let long = format!("/{}", "a".repeat(300));
        assert_eq!(folder_name(Path::new(&long)).len(), LONGEST_FOLDER_NAME);
    }

    #[test]
    fn dates_are_right_around_leap_days() {
        for (seconds, expected) in [
            (0, "1970-01-01T00:00:00.000Z"),
            (951_782_399, "2000-02-28T23:59:59.000Z"),
            (951_782_400, "2000-02-29T00:00:00.000Z"),
            (951_868_800, "2000-03-01T00:00:00.000Z"),
            (1_798_761_599, "2026-12-31T23:59:59.000Z"),
            (1_798_761_600, "2027-01-01T00:00:00.000Z"),
            (4_107_542_400, "2100-03-01T00:00:00.000Z"),
        ] {
            assert_eq!(timestamp(at(seconds)), expected);
        }
    }
}

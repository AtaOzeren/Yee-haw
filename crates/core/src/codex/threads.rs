//! Lists the chats of Codex and reads what was said in them.

use super::{import::parse, server::Requests};
use crate::{
    Result,
    chats::{ChatId, Message, Speaker},
    platform::CodexThread,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, SystemTime},
};

const PAGE_SIZE: u32 = 100;
/// How much of a command's output, a change or a tool's answer is kept, half of it from each end.
const LONGEST_DETAIL: usize = 2_000;
const LONGEST_SUMMARY: usize = 200;
/// What Codex adds to the end of a chat it imported.
const IMPORT_MARK: &str = "<EXTERNAL SESSION IMPORTED>";

pub(super) fn list(codex: &mut dyn Requests) -> Result<Vec<CodexThread>> {
    let mut threads = Vec::new();
    let mut seen = HashSet::new();
    let mut cursor = Value::Null;
    loop {
        // Without providers named, only the chats of the one in use would come.
        let params = json!({"limit": PAGE_SIZE, "modelProviders": [], "cursor": cursor});
        let page: Page = parse(codex.call("thread/list", &params)?)?;
        for listed in page.data {
            let id: ChatId = listed.id.parse()?;
            // Codex lists a chat once per file it is spread over.
            if seen.insert(id) {
                threads.push(CodexThread {
                    id,
                    title: listed.name.unwrap_or(listed.preview),
                    folder: listed.cwd,
                    last_active: at(listed.recency_at.unwrap_or(listed.updated_at)),
                });
            }
        }
        match page.next_cursor {
            Some(next) => cursor = Value::String(next),
            None => return Ok(threads),
        }
    }
}

pub(super) fn read(codex: &mut dyn Requests, id: ChatId) -> Result<Vec<Message>> {
    let params = json!({"threadId": id.to_string(), "includeTurns": true});
    let answer: ReadAnswer = parse(codex.call("thread/read", &params)?)?;
    let thread = answer.thread;
    let messages = thread.turns.iter().flat_map(|turn| {
        let time = at(turn.started_at.unwrap_or(thread.created_at));
        turn.items
            .iter()
            .filter_map(move |item| message(item, time))
    });
    Ok(messages.collect())
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(seconds))
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

/// `None` for what means nothing outside Codex, such as its encrypted thinking.
fn message(item: &Value, time: SystemTime) -> Option<Message> {
    let text = |key: &str| item[key].as_str().unwrap_or_default();
    let said = |speaker, text: String| Message {
        speaker,
        text,
        summary: None,
        time,
    };
    let used = |text: String, summary: String| Message {
        speaker: Speaker::Assistant,
        text,
        summary: Some(format!("[{}]", first_line(&summary))),
        time,
    };
    let message = match text("type") {
        "userMessage" => said(Speaker::User, user_text(&item["content"])),
        "agentMessage" | "plan" if text("text").trim() != IMPORT_MARK => {
            said(Speaker::Assistant, text("text").to_owned())
        }
        "commandExecution" => {
            let command = text("command");
            let exit = match item["exitCode"].as_i64() {
                None | Some(0) => String::new(),
                Some(code) => format!("\n[exit code {code}]"),
            };
            let output = shortened(text("aggregatedOutput").trim_end());
            used(
                format!("[Codex ran a command]\n$ {command}\n{output}{exit}"),
                format!("Codex ran: {command}"),
            )
        }
        "fileChange" => {
            let changes = item["changes"].as_array()?;
            let part = |change: &Value, key: &str| change[key].as_str().map(str::to_owned);
            let paths: Vec<String> = changes.iter().filter_map(|it| part(it, "path")).collect();
            let details = changes.iter().map(|change| {
                let path = part(change, "path").unwrap_or_default();
                let diff = part(change, "diff").unwrap_or_default();
                format!("{path}\n{}", shortened(&diff))
            });
            used(
                format!(
                    "[Codex changed files]\n{}",
                    details.collect::<Vec<_>>().join("\n")
                ),
                format!("Codex changed: {}", paths.join(", ")),
            )
        }
        "mcpToolCall" | "dynamicToolCall" => {
            let owner = item["server"].as_str().or(item["namespace"].as_str());
            let name = owner.map_or_else(String::new, |owner| format!("{owner}/")) + text("tool");
            let answer = match text("type") {
                "mcpToolCall" => &item["result"]["content"],
                _ => &item["contentItems"],
            };
            used(
                format!(
                    "[Codex used the tool {name}]\n{}\n{}",
                    shortened(&item["arguments"].to_string()),
                    shortened(&texts_in(answer))
                ),
                format!("Codex used the tool {name}"),
            )
        }
        "webSearch" => {
            let search = format!("Codex searched the web: {}", text("query"));
            used(format!("[{search}]"), search)
        }
        _ => return None,
    };
    (!message.text.trim().is_empty()).then_some(message)
}

fn user_text(content: &Value) -> String {
    let parts = content.as_array().into_iter().flatten().map(|part| {
        let text = |key: &str| part[key].as_str().unwrap_or_default();
        match text("type") {
            "text" => text("text").to_owned(),
            "image" => "[an image that stayed in ChatGPT]".to_owned(),
            "localImage" => format!("[image: {}]", text("path")),
            "mention" | "skill" => format!("[{}: {}]", text("name"), text("path")),
            _ => String::new(),
        }
    });
    join_lines(parts)
}

fn texts_in(content: &Value) -> String {
    let parts = content.as_array().into_iter().flatten();
    join_lines(parts.filter_map(|part| part["text"].as_str().map(str::to_owned)))
}

fn join_lines(parts: impl Iterator<Item = String>) -> String {
    parts
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn first_line(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    line.chars().take(LONGEST_SUMMARY).collect()
}

/// Both ends of a long text: errors tend to be at the end.
fn shortened(text: &str) -> String {
    let length = text.chars().count();
    if length <= LONGEST_DETAIL {
        return text.to_owned();
    }
    let half = LONGEST_DETAIL / 2;
    let start: String = text.chars().take(half).collect();
    let end: String = text.chars().skip(length - half).collect();
    format!(
        "{start}\n[… {} characters left out …]\n{end}",
        length - 2 * half
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    data: Vec<Listed>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    name: Option<String>,
    preview: String,
    cwd: PathBuf,
    updated_at: u64,
    recency_at: Option<u64>,
}

#[derive(Deserialize)]
struct ReadAnswer {
    thread: FullThread,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FullThread {
    created_at: u64,
    turns: Vec<Turn>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Turn {
    started_at: Option<u64>,
    items: Vec<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    const FIRST: &str = "01a2d08a-5632-74d3-9072-8512f7699a78";
    const SECOND: &str = "01a2d07d-29fc-7481-8d0c-8bd00e835859";

    /// Gives these answers, one per call.
    struct Answers {
        left: VecDeque<Value>,
        asked: Vec<Value>,
    }

    impl Requests for Answers {
        fn call(&mut self, _method: &str, params: &Value) -> Result<Value> {
            self.asked.push(params.clone());
            Ok(self.left.pop_front().unwrap())
        }

        fn wait_for(&mut self, _notification: &str) -> Result<Value> {
            unreachable!("nothing here waits")
        }
    }

    fn answering<const N: usize>(answers: [Value; N]) -> Answers {
        Answers {
            left: answers.into(),
            asked: Vec::new(),
        }
    }

    fn listed(id: &str, name: Option<&str>, recency: Option<u64>) -> Value {
        json!({"id": id, "name": name, "preview": "first words", "cwd": "/work",
               "updatedAt": 5, "recencyAt": recency})
    }

    fn messages(items: &Value) -> Vec<Message> {
        let turn = json!({"startedAt": 7, "items": items});
        let answer = json!({"thread": {"createdAt": 1, "turns": [turn]}});
        read(&mut answering([answer]), FIRST.parse().unwrap()).unwrap()
    }

    #[test]
    fn every_page_is_read_and_a_chat_in_several_files_is_one() {
        let mut codex = answering([
            json!({"data": [listed(FIRST, Some("Login"), Some(9)), listed(FIRST, Some("Login"), None)],
                   "nextCursor": "more"}),
            json!({"data": [listed(SECOND, None, None)], "nextCursor": null}),
        ]);
        let threads = list(&mut codex).unwrap();
        let titles: Vec<_> = threads.iter().map(|it| it.title.as_str()).collect();
        assert_eq!(titles, ["Login", "first words"]);
        assert_eq!(threads[0].last_active, at(9));
        assert_eq!(threads[1].last_active, at(5));
        assert_eq!(codex.asked[1]["cursor"], "more");
    }

    #[test]
    fn words_are_kept_and_thinking_is_not() {
        let items = json!([
            {"type": "userMessage", "content": [
                {"type": "text", "text": "fix it"}, {"type": "image"},
                {"type": "localImage", "path": "/a.png"}]},
            {"type": "reasoning", "summary": ["hm"]},
            {"type": "agentMessage", "text": "Done."},
            {"type": "agentMessage", "text": " "},
            {"type": "agentMessage", "text": IMPORT_MARK},
            {"type": "contextCompaction"},
            {"type": "something new"},
        ]);
        let messages = messages(&items);
        let said: Vec<_> = messages.iter().map(|it| (it.speaker, &*it.text)).collect();
        assert_eq!(
            said,
            [
                (
                    Speaker::User,
                    "fix it\n[an image that stayed in ChatGPT]\n[image: /a.png]"
                ),
                (Speaker::Assistant, "Done."),
            ]
        );
        assert!(
            messages
                .iter()
                .all(|it| it.summary.is_none() && it.time == at(7))
        );
    }

    #[test]
    fn work_becomes_text_with_a_summary() {
        let items = json!([
            {"type": "commandExecution", "command": "make\ncheck", "aggregatedOutput": "oops\n", "exitCode": 2},
            {"type": "fileChange", "changes": [{"path": "/a.rs", "diff": "+one"}, {"path": "/b.rs", "diff": "-two"}]},
            {"type": "mcpToolCall", "server": "docs", "tool": "find", "arguments": {"q": 1},
             "result": {"content": [{"type": "text", "text": "found"}]}},
            {"type": "mcpToolCall", "server": "docs", "tool": "find", "arguments": {}, "result": null},
            {"type": "webSearch", "query": "rust"},
        ]);
        let messages = messages(&items);
        let texts: Vec<_> = messages.iter().map(|it| it.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "[Codex ran a command]\n$ make\ncheck\noops\n[exit code 2]",
                "[Codex changed files]\n/a.rs\n+one\n/b.rs\n-two",
                "[Codex used the tool docs/find]\n{\"q\":1}\nfound",
                "[Codex used the tool docs/find]\n{}\n",
                "[Codex searched the web: rust]",
            ]
        );
        assert_eq!(messages[0].summary.as_deref(), Some("[Codex ran: make]"));
        assert_eq!(
            messages[1].summary.as_deref(),
            Some("[Codex changed: /a.rs, /b.rs]")
        );
    }

    #[test]
    fn a_long_output_keeps_both_ends() {
        let exact = "ş".repeat(LONGEST_DETAIL);
        assert_eq!(shortened(&exact), exact);
        let short = shortened(&format!("start{exact}end"));
        assert!(short.starts_with("start") && short.ends_with("end"));
        assert!(short.contains("[… 8 characters left out …]"));
    }
}

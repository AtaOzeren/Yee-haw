//! Takes a Claude Code chat over into Codex with Codex's own import. The chat in Claude Code stays
//! as it is.

use super::server::{Requests, Server};
use crate::{
    Error, Result,
    chats::ChatId,
    platform::{ChatImporter, ChatToImport},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    str::FromStr,
};

const COMPLETED: &str = "externalAgentConfig/import/completed";
const ARCHIVE_FOLDER: &str = "archived_sessions";

/// The Codex inside the ChatGPT app, which is always as new as the app that opens the chat.
pub(crate) struct CodexImporter {
    pub program: PathBuf,
    pub codex_home: PathBuf,
}

impl ChatImporter for CodexImporter {
    fn import(&self, chat: &ChatToImport) -> Result<ChatId> {
        import(&mut Server::start(&self.program, &self.codex_home)?, chat)
    }
}

/// Sent again, a chat keeps its thread in Codex, which gets the messages that are new.
fn import(codex: &mut dyn Requests, chat: &ChatToImport) -> Result<ChatId> {
    let id = match imported_now(codex, chat)? {
        Some(id) => id,
        // Codex does not mention a chat that has not changed since the last time.
        None => imported_before(codex, chat.transcript)?
            .ok_or_else(|| Error::ChatNotTaken(chat.title.to_owned()))?,
    };
    let thread = match codex.call("thread/read", &json!({"threadId": id.to_string()})) {
        // Codex remembers chats it deleted, and never imports them again.
        Err(Error::Tool { .. }) => return Err(Error::ChatNotTaken(chat.title.to_owned())),
        answer => parse::<ThreadAnswer>(answer?)?.thread,
    };
    if thread.is_archived() {
        codex.call("thread/unarchive", &json!({"threadId": id.to_string()}))?;
    }
    // A name given in ChatGPT stays.
    if thread.name.is_none() {
        codex.call(
            "thread/name/set",
            &json!({"threadId": id.to_string(), "name": chat.title}),
        )?;
    }
    Ok(id)
}

fn imported_now(codex: &mut dyn Requests, chat: &ChatToImport) -> Result<Option<ChatId>> {
    let session = json!({"path": chat.transcript, "cwd": chat.folder, "title": chat.title});
    let item = json!({
        "itemType": "SESSIONS",
        "description": "A chat sent with Yee-haw",
        "details": {"sessions": [session]},
    });
    let started: Started = parse(codex.call(
        "externalAgentConfig/import",
        &json!({"migrationItems": [item]}),
    )?)?;
    let outcome = loop {
        let completed: Import = parse(codex.wait_for(COMPLETED)?)?;
        if completed.import_id == started.import_id {
            break completed;
        }
    };
    let results = outcome.item_type_results;
    if let Some(failure) = results.iter().flat_map(|result| &result.failures).next() {
        return Err(Error::Tool {
            tool: "Codex".to_owned(),
            message: failure.message.clone(),
        });
    }
    thread_in(results.iter().flat_map(|result| &result.successes))
}

fn imported_before(codex: &mut dyn Requests, transcript: &Path) -> Result<Option<ChatId>> {
    let histories: Histories =
        parse(codex.call("externalAgentConfig/import/readHistories", &json!({}))?)?;
    let same_chat = |success: &&Success| {
        // The name is the chat's id, while the folder can be spelled in several ways.
        let source = success.source.as_deref().and_then(Path::file_name);
        source.is_some() && source == transcript.file_name()
    };
    let mut imports = histories.data;
    imports.sort_by_key(|import| std::cmp::Reverse(import.completed_at_ms));
    thread_in(
        imports
            .iter()
            .flat_map(|import| &import.successes)
            .filter(same_chat),
    )
}

fn thread_in<'s>(mut successes: impl Iterator<Item = &'s Success>) -> Result<Option<ChatId>> {
    successes
        .find_map(|success| success.target.as_deref())
        .map(ChatId::from_str)
        .transpose()
}

fn parse<T: DeserializeOwned>(answer: Value) -> Result<T> {
    serde_json::from_value(answer).map_err(|error| Error::format("an answer of Codex", &error))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Started {
    import_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Import {
    import_id: String,
    item_type_results: Vec<ItemResult>,
}

#[derive(Deserialize)]
struct ItemResult {
    successes: Vec<Success>,
    failures: Vec<Failure>,
}

#[derive(Deserialize)]
struct Success {
    source: Option<PathBuf>,
    target: Option<String>,
}

#[derive(Deserialize)]
struct Failure {
    message: String,
}

#[derive(Deserialize)]
struct Histories {
    data: Vec<PastImport>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PastImport {
    completed_at_ms: i64,
    successes: Vec<Success>,
}

#[derive(Deserialize)]
struct ThreadAnswer {
    thread: Thread,
}

#[derive(Deserialize)]
struct Thread {
    name: Option<String>,
    path: Option<PathBuf>,
}

impl Thread {
    /// Codex moves the files of archived threads into a folder of their own.
    fn is_archived(&self) -> bool {
        self.path
            .as_deref()
            .is_some_and(|path| path.iter().any(|part| part == ARCHIVE_FOLDER))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREAD: &str = "01a2d08a-5632-74d3-9072-8512f7699a78";
    const OLDER_THREAD: &str = "01a2d07d-29fc-7481-8d0c-8bd00e835859";
    const TRANSCRIPT: &str =
        "/home/.claude/projects/-work/5cf255c5-b3e4-4c0f-b9e2-61464d45338c.jsonl";

    /// Answers like Codex and remembers what it was asked.
    struct FakeCodex {
        results: Value,
        histories: Value,
        thread: Option<Value>,
        asked: Vec<(String, Value)>,
    }

    impl FakeCodex {
        fn importing(successes: &Value, failures: &Value) -> Self {
            Self {
                results: json!([{"successes": successes, "failures": failures}]),
                histories: json!([]),
                thread: Some(json!({"name": null, "path": "/codex/sessions/a.jsonl"})),
                asked: Vec::new(),
            }
        }

        fn import(&mut self) -> Result<String> {
            let chat = ChatToImport {
                transcript: Path::new(TRANSCRIPT),
                folder: Path::new("/work"),
                title: "Login",
            };
            import(self, &chat).map(|id| id.to_string())
        }

        fn changes(&self) -> Vec<&str> {
            let changing = ["thread/unarchive", "thread/name/set"];
            let methods = self.asked.iter().map(|(method, _)| method.as_str());
            methods.filter(|method| changing.contains(method)).collect()
        }
    }

    impl Requests for FakeCodex {
        fn call(&mut self, method: &str, params: &Value) -> Result<Value> {
            self.asked.push((method.to_owned(), params.clone()));
            match method {
                "externalAgentConfig/import" => Ok(json!({"importId": "mine"})),
                "externalAgentConfig/import/readHistories" => Ok(json!({"data": self.histories})),
                "thread/read" => match &self.thread {
                    Some(thread) => Ok(json!({"thread": thread})),
                    None => Err(Error::Tool {
                        tool: "Codex".to_owned(),
                        message: "thread not loaded".to_owned(),
                    }),
                },
                _ => Ok(json!({})),
            }
        }

        fn wait_for(&mut self, notification: &str) -> Result<Value> {
            assert_eq!(notification, COMPLETED);
            Ok(json!({"importId": "mine", "itemTypeResults": self.results}))
        }
    }

    fn success(thread: &str) -> Value {
        json!({"source": TRANSCRIPT, "target": thread})
    }

    #[test]
    fn a_new_chat_gets_its_title() {
        let mut codex = FakeCodex::importing(&json!([success(THREAD)]), &json!([]));
        assert_eq!(codex.import().unwrap(), THREAD);
        let session = &codex.asked[0].1["migrationItems"][0]["details"]["sessions"][0];
        assert_eq!(session["path"], TRANSCRIPT);
        assert_eq!(session["cwd"], "/work");
        let (method, params) = codex.asked.last().unwrap();
        assert_eq!(method, "thread/name/set");
        assert_eq!(*params, json!({"threadId": THREAD, "name": "Login"}));
    }

    #[test]
    fn an_unchanged_chat_is_found_among_earlier_imports() {
        let mut codex = FakeCodex::importing(&json!([]), &json!([]));
        let other = json!({"source": "/elsewhere/other.jsonl", "target": OLDER_THREAD});
        codex.histories = json!([
            {"completedAtMs": 1, "successes": [success(OLDER_THREAD)]},
            {"completedAtMs": 3, "successes": [other]},
            {"completedAtMs": 2, "successes": [success(THREAD)]},
        ]);
        assert_eq!(codex.import().unwrap(), THREAD);
    }

    #[test]
    fn a_name_given_in_chatgpt_stays() {
        let mut codex = FakeCodex::importing(&json!([success(THREAD)]), &json!([]));
        codex.thread = Some(json!({"name": "Mine", "path": null}));
        codex.import().unwrap();
        assert_eq!(codex.changes(), [""; 0]);
    }

    #[test]
    fn an_archived_chat_comes_back() {
        let mut codex = FakeCodex::importing(&json!([success(THREAD)]), &json!([]));
        codex.thread = Some(json!({"name": "Mine", "path": "/codex/archived_sessions/a.jsonl"}));
        codex.import().unwrap();
        assert_eq!(codex.changes(), ["thread/unarchive"]);
    }

    #[test]
    fn a_chat_codex_ignores_is_an_error() {
        let mut codex = FakeCodex::importing(&json!([]), &json!([]));
        assert!(matches!(codex.import(), Err(Error::ChatNotTaken(title)) if title == "Login"));
    }

    #[test]
    fn a_chat_deleted_in_chatgpt_is_an_error() {
        let mut codex = FakeCodex::importing(&json!([]), &json!([]));
        codex.histories = json!([{"completedAtMs": 1, "successes": [success(THREAD)]}]);
        codex.thread = None;
        assert!(matches!(codex.import(), Err(Error::ChatNotTaken(_))));
    }

    #[test]
    fn a_failure_is_passed_on() {
        let failures = json!([{"message": "session was not detected"}]);
        let mut codex = FakeCodex::importing(&json!([]), &failures);
        let error = codex.import().unwrap_err();
        assert!(matches!(error, Error::Tool { message, .. } if message.contains("not detected")));
    }

    #[test]
    fn an_id_that_is_none_gets_nowhere() {
        let mut codex = FakeCodex::importing(&json!([success("new?prompt=x")]), &json!([]));
        assert!(codex.import().is_err());
    }
}

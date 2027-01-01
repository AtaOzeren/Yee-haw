//! A conversation with `codex app-server`, the interface Codex offers to other programs: one JSON
//! message per line, in both directions.

use crate::{Error, Result};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

/// How long Codex may stay silent. It imports tens of megabytes in well under a second.
const PATIENCE: Duration = Duration::from_secs(60);
const EXIT_PATIENCE: Duration = Duration::from_secs(5);
const EXIT_POLL: Duration = Duration::from_millis(10);
const TOOL: &str = "Codex";

/// What can be asked of Codex.
pub(super) trait Requests {
    /// A refusal is an [`Error::Tool`].
    fn call(&mut self, method: &str, params: &Value) -> Result<Value>;
    /// The next notification of this kind, also one that came during an earlier call.
    fn wait_for(&mut self, notification: &str) -> Result<Value>;
}

/// A running `codex app-server`, which ends with this value.
pub(super) struct Server {
    process: Child,
    /// `None` only while it ends.
    connection: Option<Connection<ChildStdin>>,
}

impl Server {
    pub fn start(program: &Path, codex_home: &Path) -> Result<Self> {
        let mut process = Command::new(program)
            .arg("app-server")
            .env("CODEX_HOME", codex_home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(Error::io_at("starting", program))?;
        let connection = process
            .stdin
            .take()
            .zip(process.stdout.take())
            .map(|(input, output)| Connection::new(input, output, PATIENCE));
        let mut server = Self {
            process,
            connection,
        };
        server.connection()?.greet()?;
        Ok(server)
    }

    fn connection(&mut self) -> Result<&mut Connection<ChildStdin>> {
        self.connection.as_mut().ok_or_else(stopped)
    }
}

impl Requests for Server {
    fn call(&mut self, method: &str, params: &Value) -> Result<Value> {
        self.connection()?.call(method, params)
    }

    fn wait_for(&mut self, notification: &str) -> Result<Value> {
        self.connection()?.wait_for(notification)
    }
}

impl Drop for Server {
    /// Codex ends by itself once its input is closed, and can finish writing until then.
    fn drop(&mut self) {
        self.connection = None;
        let deadline = Instant::now() + EXIT_PATIENCE;
        while matches!(self.process.try_wait(), Ok(None)) {
            if Instant::now() >= deadline {
                // It may have ended this very moment, which is just as well.
                let _ = self.process.kill();
                let _ = self.process.wait();
                return;
            }
            thread::sleep(EXIT_POLL);
        }
    }
}

struct Connection<W> {
    input: W,
    messages: Receiver<Value>,
    notifications: VecDeque<Value>,
    last_id: u64,
    patience: Duration,
}

impl<W: Write> Connection<W> {
    fn new(input: W, output: impl Read + Send + 'static, patience: Duration) -> Self {
        let (sender, messages) = mpsc::channel();
        // It ends with the program, whose output is closed then.
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(io::Result::ok) {
                let Ok(message) = serde_json::from_str(&line) else {
                    continue;
                };
                if sender.send(message).is_err() {
                    return;
                }
            }
        });
        Self {
            input,
            messages,
            notifications: VecDeque::new(),
            last_id: 0,
            patience,
        }
    }

    fn greet(&mut self) -> Result<()> {
        let client = json!({"name": "yee-haw", "version": env!("CARGO_PKG_VERSION")});
        let capabilities = json!({"experimentalApi": true});
        self.call(
            "initialize",
            &json!({"clientInfo": client, "capabilities": capabilities}),
        )?;
        self.send(&json!({"method": "initialized"}))
    }

    fn send(&mut self, message: &Value) -> Result<()> {
        writeln!(self.input, "{message}")
            .and_then(|()| self.input.flush())
            .map_err(Error::io("writing to Codex"))
    }

    fn receive(&mut self) -> Result<Value> {
        self.messages
            .recv_timeout(self.patience)
            .map_err(|error| match error {
                RecvTimeoutError::Timeout => Error::Inconsistent(format!(
                    "Codex did not answer within {} seconds",
                    self.patience.as_secs()
                )),
                RecvTimeoutError::Disconnected => stopped(),
            })
    }

    fn call(&mut self, method: &str, params: &Value) -> Result<Value> {
        self.last_id += 1;
        let id = self.last_id;
        self.send(&json!({"id": id, "method": method, "params": params}))?;
        loop {
            let mut message = self.receive()?;
            // Codex numbers its own questions too; those have a method.
            if message.get("method").is_some() {
                self.notifications.push_back(message);
            } else if message["id"] == id {
                return match message.get("error") {
                    Some(error) => Err(refusal(error)),
                    None => Ok(message["result"].take()),
                };
            }
        }
    }

    fn wait_for(&mut self, notification: &str) -> Result<Value> {
        loop {
            let mut message = match self.notifications.pop_front() {
                Some(message) => message,
                None => self.receive()?,
            };
            if message["method"] == notification {
                return Ok(message["params"].take());
            }
        }
    }
}

fn refusal(error: &Value) -> Error {
    Error::Tool {
        tool: TOOL.to_owned(),
        message: error["message"]
            .as_str()
            .map_or_else(|| error.to_string(), str::to_owned),
    }
}

fn stopped() -> Error {
    Error::Inconsistent("Codex stopped before it answered".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A connection to a Codex that says all of this at once.
    fn hearing(messages: &[Value]) -> Connection<Vec<u8>> {
        let lines: Vec<String> = messages.iter().map(ToString::to_string).collect();
        let output = Cursor::new(format!("not json\n{}\n", lines.join("\n")));
        Connection::new(Vec::new(), output, Duration::from_secs(5))
    }

    #[test]
    fn a_call_gets_its_own_answer() {
        let mut codex = hearing(&[
            json!({"id": 7, "result": "of another call"}),
            json!({"id": 1, "method": "a question of Codex"}),
            json!({"id": 1, "result": {"ok": true}}),
        ]);
        let answer = codex
            .call("thread/read", &json!({"threadId": "x"}))
            .unwrap();
        assert_eq!(answer, json!({"ok": true}));
        let sent: Value = serde_json::from_slice(&codex.input).unwrap();
        assert_eq!(
            sent,
            json!({"id": 1, "method": "thread/read", "params": {"threadId": "x"}})
        );
    }

    #[test]
    fn a_notification_that_came_early_is_not_lost() {
        let mut codex = hearing(&[
            json!({"method": "progress", "params": 1}),
            json!({"method": "completed", "params": 2}),
            json!({"id": 1, "result": null}),
        ]);
        codex.call("import", &json!({})).unwrap();
        assert_eq!(codex.wait_for("completed").unwrap(), 2);
    }

    #[test]
    fn a_refusal_says_why() {
        let mut codex = hearing(&[json!({"id": 1, "error": {"message": "no such thread"}})]);
        let error = codex.call("thread/read", &json!({})).unwrap_err();
        assert!(matches!(error, Error::Tool { message, .. } if message == "no such thread"));
    }

    #[test]
    fn a_codex_that_ends_is_not_waited_for() {
        let error = hearing(&[]).call("thread/read", &json!({})).unwrap_err();
        assert!(matches!(error, Error::Inconsistent(message) if message.contains("stopped")));
    }
}

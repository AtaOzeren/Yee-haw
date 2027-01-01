use super::{import, server::Server, threads};
use crate::{
    Error, Result,
    chats::{ChatId, Message},
    platform::{ChatToImport, CodexChats, CodexThread},
};
use std::path::PathBuf;

/// The Codex inside the ChatGPT app, which is always as new as the app that shows its chats.
pub(crate) struct CodexApp {
    pub find_program: fn() -> Option<PathBuf>,
    pub codex_home: PathBuf,
}

impl CodexApp {
    fn program(&self) -> Result<PathBuf> {
        (self.find_program)().ok_or(Error::CodexNotFound)
    }

    fn start(&self) -> Result<Server> {
        Server::start(&self.program()?, &self.codex_home)
    }
}

impl CodexChats for CodexApp {
    fn check_found(&self) -> Result<()> {
        self.program().map(drop)
    }

    fn import(&self, chat: &ChatToImport) -> Result<ChatId> {
        import::import(&mut self.start()?, chat)
    }

    fn threads(&self) -> Result<Vec<CodexThread>> {
        threads::list(&mut self.start()?)
    }

    fn messages(&self, thread: ChatId) -> Result<Vec<Message>> {
        threads::read(&mut self.start()?, thread)
    }
}

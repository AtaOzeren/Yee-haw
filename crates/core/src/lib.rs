//! Switching engine shared by the `yeehaw` CLI and the menu bar app.
//!
//! Every rule about accounts and switching lives here; the CLI and the app only
//! translate user input into calls to this crate.

pub mod accounts;
mod binding;
pub mod chats;
mod claude_code;
mod codex;
pub mod commands;
mod desktop;
mod error;
mod fs_util;
mod hex;
pub mod legacy;
mod locations;
mod lock;
mod long_secret;
mod manager;
pub mod platform;
mod service;
mod switcher;
mod target;
#[cfg(test)]
mod test_support;

pub use error::{Error, Result};
pub use locations::{Environment, Locations};
pub use manager::{
    AccountChange, AccountEdit, AccountManager, AccountSummary, ChatDelivery, DesktopStart,
    Destination, DoctorReport, ImportReport, OwnerQuestion, RemovedAccount, RemovedData,
    SessionPolicy, SetupQuestions, SetupState, SwitchOutcome, SwitchRequest,
};
pub use service::Service;

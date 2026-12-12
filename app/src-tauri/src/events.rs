//! Events the Rust side sends to the board windows.

/// Sent to a window when it is shown, so it reloads the accounts and pins the posters up again.
pub const SHOWN: &str = "shown";

/// Sent to every window when `accounts.toml` changes, for example after a switch in the terminal.
pub const ACCOUNTS_CHANGED: &str = "accounts-changed";

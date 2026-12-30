//! Events the Rust side sends to the board window.

/// Sent to the window when it is shown, so it reloads the accounts.
pub const SHOWN: &str = "shown";

/// Sent when a list of accounts changes, for example after a switch in the terminal.
pub const ACCOUNTS_CHANGED: &str = "accounts-changed";

/// Sent with a `RideTrouble` when a switch picked in the menu bar menu needs an answer or went
/// wrong; the window opens to show it.
pub const RIDE_TROUBLE: &str = "ride-trouble";

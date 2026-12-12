//! Events the Rust side sends to the board window.

/// Sent to the window when it is shown, so it reloads the accounts.
pub const SHOWN: &str = "shown";

/// Sent when `accounts.toml` changes, for example after a switch in the terminal.
pub const ACCOUNTS_CHANGED: &str = "accounts-changed";

/// Sent to the window with an account's command name when it is picked in the menu bar menu,
/// so the window asks "Ride as …?" before switching.
pub const RIDE_REQUESTED: &str = "ride-requested";

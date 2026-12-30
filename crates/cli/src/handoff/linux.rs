use std::{path::Path, process::Command};

/// In a session of its own, which a closing terminal does not end.
pub fn detached(executable: &Path) -> Command {
    let mut command = Command::new("setsid");
    command.arg("--fork").arg(executable);
    command
}

/// Nobody watches a detached switch's terminal, so the result becomes a notification. A failure
/// to show it is written to the switch log.
pub fn notify(message: &str) {
    match Command::new("notify-send")
        .args(["--app-name=Yee-haw", "Yee-haw", message])
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("Showing the notification failed ({status})."),
        Err(error) => eprintln!("Showing the notification failed: {error}"),
    }
}

#[cfg(test)]
pub use super::unix_echoing_program as echoing_program;

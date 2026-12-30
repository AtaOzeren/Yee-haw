use std::{os::unix::process::CommandExt, path::Path, process::Command};

/// In a process group of its own, which Ctrl+C in the terminal does not reach.
pub fn detached(executable: &Path) -> Command {
    let mut command = Command::new(executable);
    command.process_group(0);
    command
}

/// Nobody watches a detached switch's terminal, so the result becomes a notification. A failure
/// to show it is written to the switch log.
pub fn notify(message: &str) {
    let script = format!(
        "display notification {} with title \"Yee-haw\"",
        applescript_string(message)
    );
    match Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("Showing the notification failed ({status})."),
        Err(error) => eprintln!("Showing the notification failed: {error}"),
    }
}

fn applescript_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
pub use super::unix_echoing_program as echoing_program;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applescript_strings_escape_quotes_and_backslashes() {
        assert_eq!(applescript_string(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    }
}

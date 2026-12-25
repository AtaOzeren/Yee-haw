use std::{
    os::unix::process::{CommandExt, parent_id},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use yeehaw_core::AccountManager;

const LAUNCHD_PID: u32 = 1;
const DETACH_TIMEOUT: Duration = Duration::from_secs(5);
const DETACH_POLL: Duration = Duration::from_millis(10);

pub fn detach(command: &mut Command) {
    command.process_group(0);
}

/// The process that started this one exits right away; once launchd has adopted this process,
/// Claude Desktop is no longer among its ancestors.
pub fn wait_until_detached(_manager: &AccountManager) {
    let deadline = Instant::now() + DETACH_TIMEOUT;
    while parent_id() != LAUNCHD_PID {
        if Instant::now() >= deadline {
            eprintln!(
                "Still attached to the starting process after {DETACH_TIMEOUT:?}; switching anyway."
            );
            return;
        }
        thread::sleep(DETACH_POLL);
    }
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
mod tests {
    use super::*;

    #[test]
    fn applescript_strings_escape_quotes_and_backslashes() {
        assert_eq!(applescript_string(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    }
}

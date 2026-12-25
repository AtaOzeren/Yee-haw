use std::path::Path;
use yeehaw_core::{AccountSummary, ImportReport, Locations, SwitchOutcome, commands::LinkReport};

pub fn describe(outcome: &SwitchOutcome) -> String {
    match outcome {
        SwitchOutcome::Switched {
            to,
            relaunch_error: None,
            ..
        } => format!("🤠 Ridin' as {} now. Claude Desktop is starting.", to.name),
        SwitchOutcome::Switched {
            to,
            relaunch_error: Some(error),
            ..
        } => format!(
            "🤠 Ridin' as {} now, but Claude Desktop did not start ({error}); open it yourself.",
            to.name
        ),
        SwitchOutcome::AlreadyActive(account) => format!(
            "{} is already in the saddle; opening Claude Desktop.",
            account.name
        ),
    }
}

/// Text for the notification that ends a switch nobody watches in a terminal.
pub fn notification(outcome: &anyhow::Result<SwitchOutcome>) -> String {
    match outcome {
        Ok(outcome) => describe(outcome),
        Err(error) => format!("Switch failed: {error}"),
    }
}

pub fn summaries(summaries: &[AccountSummary]) {
    let name_width = column_width(summaries, |summary| {
        summary.account.name.as_str().chars().count()
    });
    let command_width = column_width(summaries, |summary| {
        "yeehaw-claude-".len() + summary.account.command.as_str().len()
    });
    for summary in summaries {
        let marker = if summary.active { "★" } else { " " };
        let command = format!("yeehaw-claude-{}", summary.account.command);
        let code = summary
            .claude_code_email
            .as_deref()
            .unwrap_or("not logged in");
        let desktop_note = if summary.active || summary.has_desktop_data {
            ""
        } else {
            "  (log in after the first switch)"
        };
        println!(
            "{marker} {:<name_width$}  {command:<command_width$}  Claude Code: {code}{desktop_note}",
            summary.account.name.as_str()
        );
    }
}

fn column_width(summaries: &[AccountSummary], width: impl Fn(&AccountSummary) -> usize) -> usize {
    summaries.iter().map(width).max().unwrap_or(0)
}

pub fn import(report: &ImportReport) {
    let names: Vec<&str> = report
        .accounts
        .iter()
        .map(|account| account.name.as_str())
        .collect();
    println!(
        "Brought in {} from claude-switch; {} is in use.",
        names.join(", "),
        report.active.name
    );
    match &report.claude_code_owner {
        Some(owner) if owner.id != report.active.id => println!(
            "The Claude Code login is saved for {owner}. Claude Code is logged out until you log in as {active} or switch to {owner}.",
            owner = owner.name,
            active = report.active.name
        ),
        _ => {}
    }
    println!("The old claude-switch script must not be used from now on.");
}

pub fn links(locations: &Locations, report: &LinkReport) {
    for name in &report.created {
        println!("Created command {name}");
    }
    for name in &report.removed {
        println!("Removed command {name}");
    }
    for name in &report.blocked {
        println!("Skipped command {name}: a file Yee-haw did not create already has that name");
    }
    if !report.created.is_empty() {
        path_hint(locations);
    }
}

/// Says how to make the account commands work everywhere, if they do not yet.
pub fn path_hint(locations: &Locations) {
    let folder = &locations.bin_dir;
    let path = std::env::var_os("PATH").unwrap_or_default();
    if std::env::split_paths(&path).any(|entry| is_same_folder(&entry, folder)) {
        return;
    }
    println!(
        "Add {} to your PATH to use these commands.",
        folder.display()
    );
    #[cfg(windows)]
    println!(
        "This opens the list of folders; add it to Path and open a new terminal:\n  \
         rundll32 sysdm.cpl,EditEnvironmentVariables"
    );
}

#[cfg(not(windows))]
fn is_same_folder(first: &Path, second: &Path) -> bool {
    first == second
}

/// Windows ignores case, and entries in PATH may end in a backslash.
#[cfg(windows)]
fn is_same_folder(first: &Path, second: &Path) -> bool {
    let spelling = |path: &Path| {
        let parts = path
            .iter()
            .map(|part| part.to_string_lossy().to_lowercase());
        parts.collect::<Vec<_>>()
    };
    spelling(first) == spelling(second)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn folders_in_path_are_recognized_in_any_spelling() {
        let folder = Path::new(r"C:\Users\Işık\.local\bin");
        for entry in [
            r"C:\Users\Işık\.local\bin",
            r"c:\users\iŞık\.LOCAL\bin\\",
            r"C:/Users/Işık/.local/bin",
        ] {
            assert!(is_same_folder(Path::new(entry), folder), "{entry}");
        }
        assert!(!is_same_folder(Path::new(r"C:\Users\Işık\.local"), folder));
    }
}

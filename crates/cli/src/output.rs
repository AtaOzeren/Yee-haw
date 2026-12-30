use std::path::Path;
use yeehaw_core::{
    AccountSummary, DesktopStart, ImportReport, Locations, Service, SwitchOutcome,
    commands::LinkReport,
};

pub fn describe(service: Service, outcome: &SwitchOutcome) -> String {
    let app = service.desktop_app();
    let (greeting, desktop) = match outcome {
        SwitchOutcome::Switched { to, desktop, .. } => {
            (format!("🤠 Ridin' as {} now", to.name), desktop)
        }
        SwitchOutcome::AlreadyActive { account, desktop } => (
            format!("{} is already in the saddle", account.name),
            desktop,
        ),
    };
    match desktop {
        DesktopStart::Started => format!("{greeting}. {app} is starting."),
        DesktopStart::Failed(error) => {
            format!("{greeting}, but {app} did not start ({error}); open it yourself.")
        }
        DesktopStart::NotInstalled => format!("{greeting}."),
    }
}

/// Text for the notification that ends a switch nobody watches in a terminal.
pub fn notification(service: Service, outcome: &anyhow::Result<SwitchOutcome>) -> String {
    match outcome {
        Ok(outcome) => describe(service, outcome),
        Err(error) => format!("Switch failed: {error}"),
    }
}

pub fn summaries(service: Service, summaries: &[AccountSummary]) {
    let prefix = service.command_prefix();
    let name_width = column_width(summaries, |summary| {
        summary.account.name.as_str().chars().count()
    });
    let command_width = column_width(summaries, |summary| {
        prefix.len() + summary.account.command.as_str().len()
    });
    for summary in summaries {
        let marker = if summary.active { "★" } else { " " };
        let command = format!("{prefix}{}", summary.account.command);
        let login = summary.signed_in_as.as_deref().unwrap_or("not logged in");
        let was_used = summary.active || summary.has_desktop_data || summary.signed_in_as.is_some();
        let desktop_note = if was_used {
            ""
        } else {
            "  (log in after the first switch)"
        };
        println!(
            "{marker} {:<name_width$}  {command:<command_width$}  {}: {login}{desktop_note}",
            summary.account.name.as_str(),
            service.cli()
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

#[cfg(test)]
mod tests {
    use super::*;
    use yeehaw_core::accounts::{Account, AccountRequest, DisplayName, Registry};

    fn work() -> Account {
        let request = AccountRequest::named(DisplayName::parse("work").unwrap());
        Registry::new(request).active().clone()
    }

    #[test]
    fn a_switch_names_the_app_of_its_service() {
        let switched = |desktop| SwitchOutcome::Switched {
            from: work(),
            to: work(),
            desktop,
        };
        let describe = |desktop| describe(Service::ChatGpt, &switched(desktop));
        assert_eq!(
            describe(DesktopStart::Started),
            "🤠 Ridin' as work now. ChatGPT is starting."
        );
        assert_eq!(
            describe(DesktopStart::NotInstalled),
            "🤠 Ridin' as work now."
        );
        assert_eq!(
            describe(DesktopStart::Failed("no screen".to_owned())),
            "🤠 Ridin' as work now, but ChatGPT did not start (no screen); open it yourself."
        );
    }

    #[test]
    fn the_account_in_use_is_only_opened() {
        let outcome = SwitchOutcome::AlreadyActive {
            account: work(),
            desktop: DesktopStart::Started,
        };
        assert_eq!(
            describe(Service::Claude, &outcome),
            "work is already in the saddle. Claude Desktop is starting."
        );
    }

    #[cfg(windows)]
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

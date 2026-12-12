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
    if !report.created.is_empty() && !on_path(&locations.bin_dir) {
        println!(
            "Add {} to your PATH to use these commands.",
            locations.bin_dir.display()
        );
    }
}

fn on_path(folder: &std::path::Path) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|entry| entry == folder))
}

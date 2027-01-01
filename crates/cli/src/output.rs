use std::{path::Path, time::SystemTime};
use yeehaw_core::{
    AccountSummary, DesktopStart, ImportReport, Locations, Service, SwitchOutcome, chats::Chat,
    commands::LinkReport,
};

/// How much of a chat's id is shown at least. Codex starts the ids of chats of the same minute alike.
const SHORT_ID: usize = 8;

/// `chat` is the title of the chat the desktop app was asked to open.
pub fn describe(service: Service, outcome: &SwitchOutcome, chat: Option<&str>) -> String {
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
        DesktopStart::Started => match chat {
            None => format!("{greeting}. {app} is starting."),
            Some(title) => format!("{greeting}. {app} is opening “{title}”."),
        },
        DesktopStart::Failed(error) => {
            let remedy = match chat {
                None => "open it yourself",
                Some(_) => "open it yourself and send the chat again",
            };
            format!("{greeting}, but {app} did not start ({error}); {remedy}.")
        }
        DesktopStart::NotInstalled => format!("{greeting}."),
    }
}

/// The first `limit` chats, one per line, with the start of the id that `yeehaw send` takes.
pub fn chats(chats: &[Chat], limit: usize) {
    if chats.is_empty() {
        println!("No chats on this computer yet.");
        return;
    }
    let now = SystemTime::now();
    let id_length = distinct_length(chats);
    let lines: Vec<[String; 4]> = chats
        .iter()
        .take(limit)
        .map(|chat| {
            [
                chat.id.to_string().chars().take(id_length).collect(),
                age(now, chat.last_active),
                listed_by(chat),
                folder_name(chat),
            ]
        })
        .collect();
    let width = |column: usize| {
        let widths = lines.iter().map(|line| line[column].chars().count());
        widths.max().unwrap_or(0)
    };
    let (age_width, accounts_width, folder_width) = (width(1), width(2), width(3));
    for ([id, age, accounts, folder], chat) in lines.iter().zip(chats) {
        println!(
            "{id}  {age:>age_width$}  {accounts:<accounts_width$}  {folder:<folder_width$}  {}",
            chat.title
        );
    }
    let hidden = chats.len().saturating_sub(limit);
    if hidden > 0 {
        println!("{hidden} older chats: yeehaw chats --all");
    }
}

/// How much of the ids it takes to tell all chats apart.
fn distinct_length(chats: &[Chat]) -> usize {
    let mut ids: Vec<String> = chats.iter().map(|chat| chat.id.to_string()).collect();
    ids.sort_unstable();
    let shared = ids.windows(2).map(|pair| {
        let same = pair[0].bytes().zip(pair[1].bytes());
        same.take_while(|(first, second)| first == second).count()
    });
    shared
        .max()
        .map_or(SHORT_ID, |shared| SHORT_ID.max(shared + 1))
}

fn listed_by(chat: &Chat) -> String {
    let names: Vec<&str> = chat
        .listed_by
        .iter()
        .map(|account| account.name.as_str())
        .collect();
    if names.is_empty() {
        "-".to_owned()
    } else {
        names.join(", ")
    }
}

fn folder_name(chat: &Chat) -> String {
    let name = chat.folder.as_deref().and_then(Path::file_name);
    name.map_or_else(
        || "-".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// How long ago, in the largest unit that fits; a clock that was set back counts as now.
fn age(now: SystemTime, then: SystemTime) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;

    let seconds = now.duration_since(then).unwrap_or_default().as_secs();
    match seconds {
        0..MINUTE => "now".to_owned(),
        MINUTE..HOUR => format!("{}m ago", seconds / MINUTE),
        HOUR..DAY => format!("{}h ago", seconds / HOUR),
        _ => format!("{}d ago", seconds / DAY),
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
    use std::time::Duration;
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
        let describe = |desktop| describe(Service::ChatGpt, &switched(desktop), None);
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
            describe(Service::Claude, &outcome, None),
            "work is already in the saddle. Claude Desktop is starting."
        );
    }

    #[test]
    fn ids_are_as_long_as_it_takes_to_tell_them_apart() {
        let chat = |id: &str| Chat {
            id: id.parse().unwrap(),
            home: Service::ChatGpt,
            title: String::new(),
            folder: None,
            last_active: SystemTime::UNIX_EPOCH,
            listed_by: Vec::new(),
        };
        let first = chat("01a05948-71aa-7273-aaab-81f6642e9564");
        let other = chat("b54719f9-672b-4ba0-bfef-07cd823300bb");
        let twin = chat("01a05948-79aa-7273-aaab-81f6642e9564");
        assert_eq!(distinct_length(&[]), 8);
        assert_eq!(distinct_length(&[first.clone(), other.clone()]), 8);
        assert_eq!(distinct_length(&[first, other, twin]), 11);
    }

    #[test]
    fn a_sent_chat_is_named() {
        let describe = |desktop| {
            let outcome = SwitchOutcome::Switched {
                from: work(),
                to: work(),
                desktop,
            };
            describe(Service::Claude, &outcome, Some("Fix the login"))
        };
        assert_eq!(
            describe(DesktopStart::Started),
            "🤠 Ridin' as work now. Claude Desktop is opening “Fix the login”."
        );
        assert!(
            describe(DesktopStart::Failed("no screen".to_owned()))
                .ends_with("(no screen); open it yourself and send the chat again.")
        );
    }

    #[test]
    fn ages_change_units_at_their_boundaries() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        for (seconds, expected) in [
            (0, "now"),
            (59, "now"),
            (60, "1m ago"),
            (3_599, "59m ago"),
            (3_600, "1h ago"),
            (86_399, "23h ago"),
            (86_400, "1d ago"),
        ] {
            assert_eq!(age(now, now - Duration::from_secs(seconds)), expected);
        }
        assert_eq!(age(now, now + Duration::from_secs(90)), "now");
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

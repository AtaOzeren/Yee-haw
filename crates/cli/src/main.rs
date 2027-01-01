mod handoff;
mod output;
mod prompts;

use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use handoff::Handover;
use std::{path::Path, process::ExitCode};
use yeehaw_core::{
    AccountManager, ChatDelivery, Destination, Environment, Error, Locations, RemovedData, Service,
    SessionPolicy, SetupState, SwitchRequest,
    accounts::{AccountRequest, CommandName, DisplayName},
    chats::{self, Chat},
    commands::{self, AccountCommand},
    platform::System,
};

/// The name of the system's trash.
const TRASH: &str = if cfg!(windows) {
    "Recycle Bin"
} else {
    "Trash"
};

/// How many chats `yeehaw chats` shows without `--all`.
const LATEST_CHATS: usize = 20;

/// Switch Claude Desktop and Claude Code, or ChatGPT and Codex, between accounts.
#[derive(Parser)]
#[command(name = "yeehaw", version, about)]
struct Cli {
    /// Whose accounts are meant [default: claude; list and doctor cover both]
    #[arg(long, short, global = true, value_enum, value_name = "SERVICE")]
    service: Option<ServiceName>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum ServiceName {
    Claude,
    /// The ChatGPT desktop app and Codex
    #[value(alias = "codex")]
    Chatgpt,
}

impl From<ServiceName> for Service {
    fn from(name: ServiceName) -> Self {
        match name {
            ServiceName::Claude => Self::Claude,
            ServiceName::Chatgpt => Self::ChatGpt,
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Switch to an account, or back to the previous one when no account is given
    Switch {
        /// Account name or command name
        account: Option<String>,
        #[command(flatten)]
        options: SwitchOptions,
    },
    /// Show all accounts
    List,
    /// Print the name of the active account
    Status,
    /// First-time setup: name the account that is logged in now
    Init {
        name: String,
        #[command(flatten)]
        command: CommandOption,
    },
    /// Bring in a setup made by the claude-switch script
    #[cfg_attr(not(target_os = "macos"), command(hide = true))]
    // The script only ran on macOS.
    Import,
    /// Add an account; you log in to it after the first switch
    Add {
        name: String,
        #[command(flatten)]
        command: CommandOption,
    },
    /// Rename an account and its yeehaw-<service>-<account> command
    Rename {
        /// Current account name or command name
        account: String,
        new_name: String,
        #[command(flatten)]
        command: CommandOption,
    },
    #[cfg_attr(
        windows,
        doc = "Remove an account: its desktop app data goes to the Recycle Bin"
    )]
    #[cfg_attr(
        not(windows),
        doc = "Remove an account: its desktop app data goes to the Trash"
    )]
    Remove {
        account: String,
        /// Do not ask for confirmation
        #[arg(long, short)]
        yes: bool,
    },
    /// Show the Claude Code or Codex chats on this computer, the one used last first
    Chats {
        /// Show every chat instead of the latest ones
        #[arg(long, short)]
        all: bool,
    },
    /// Switch to an account and continue a chat there; between Claude and ChatGPT it is copied
    Send {
        /// The chat's title, or the start of its id as `yeehaw chats` shows it
        chat: String,
        /// Account name or command name
        account: String,
        #[command(flatten)]
        options: SwitchOptions,
    },
    /// Check the setup and repair the yeehaw-<service>-<account> commands
    Doctor,
    /// Used by the uninstaller: removes the yeehaw-<service>-<account> commands
    #[command(hide = true)]
    RemoveCommands,
}

#[derive(Args)]
struct CommandOption {
    /// Command name to use instead of one derived from the name (yeehaw-<service>-<command>)
    // Without an id of its own it would share one with the account's `name`.
    #[arg(id = "command", long = "command", value_name = "COMMAND")]
    name: Option<String>,
}

#[derive(Args, Clone, Copy)]
struct SwitchOptions {
    /// Switch even if Claude Code or Codex sessions are running
    #[arg(long, short)]
    yes: bool,
    /// Set by Yee-haw itself when it continues a switch outside the desktop app
    #[arg(long, hide = true)]
    detached: bool,
}

/// `yeehaw-claude-<account>` or `yeehaw-chatgpt-<account>`: both come from the program name.
#[derive(Parser)]
#[command(about = "Switch the desktop app and the command line tool to this account.")]
struct AccountShortcut {
    #[command(flatten)]
    options: SwitchOptions,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("yeehaw: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let program = std::env::args_os()
        .next()
        .and_then(|path| Path::new(&path).file_name()?.to_str().map(str::to_owned))
        .unwrap_or_default();
    if let Some(AccountCommand { service, account }) = AccountCommand::parse(&program) {
        let shortcut = AccountShortcut::parse();
        return switch(
            &account_manager(service)?,
            &SwitchCommand {
                destination: Destination::Command(account.to_owned()),
                options: shortcut.options,
                chat: None,
            },
        );
    }
    let Cli {
        service: chosen,
        command,
    } = Cli::parse();
    let chosen = chosen.map(Service::from);
    let service = chosen.unwrap_or(Service::Claude);
    match command {
        Command::Switch { account, options } => switch(
            &account_manager(service)?,
            &SwitchCommand {
                destination: account.map_or(Destination::Previous, |account| {
                    destination(account, options)
                }),
                options,
                chat: None,
            },
        ),
        Command::Chats { all } => chats(&account_manager(service)?, all),
        Command::Send {
            chat,
            account,
            options,
        } => send(
            &account_manager(service)?,
            &chat,
            SwitchCommand {
                destination: destination(account, options),
                options,
                chat: None,
            },
        ),
        Command::List => list(chosen),
        Command::Status => status(&account_manager(service)?),
        Command::Init { name, command } => init(
            &account_manager(service)?,
            &account_request(&name, &command)?,
        ),
        Command::Import => import(&account_manager(service)?),
        Command::Add { name, command } => add(
            &account_manager(service)?,
            &account_request(&name, &command)?,
        ),
        Command::Rename {
            account,
            new_name,
            command,
        } => rename(
            &account_manager(service)?,
            &account,
            &account_request(&new_name, &command)?,
        ),
        Command::Remove { account, yes } => {
            if !yes {
                confirm_removal(service, &account)?;
            }
            remove(&account_manager(service)?, &account)
        }
        Command::Doctor => doctor(chosen),
        Command::RemoveCommands => remove_commands(),
    }
}

fn account_manager(service: Service) -> yeehaw_core::Result<AccountManager> {
    let environment = Environment::from_process()?;
    let executable = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(|source| Error::Io {
            context: "finding the yeehaw program".to_owned(),
            source,
        })?;
    let locations = Locations::native(service, &environment, executable)?;
    let system = System::native(&locations);
    Ok(AccountManager::new(locations, system))
}

fn account_request(name: &str, command: &CommandOption) -> Result<AccountRequest> {
    Ok(AccountRequest {
        name: DisplayName::parse(name)?,
        command: command
            .name
            .as_deref()
            .map(CommandName::parse)
            .transpose()?,
    })
}

/// Commands that need accounts bring in a claude-switch setup on first use.
fn ensure_ready(manager: &AccountManager) -> Result<()> {
    match manager.setup_state()? {
        SetupState::Ready => Ok(()),
        SetupState::LegacyFound => {
            println!("Found a claude-switch setup; bringing it in.");
            import(manager)
        }
        SetupState::Fresh => Err(Error::NotInitialized(manager.service()).into()),
    }
}

/// A switch as asked for on the command line.
struct SwitchCommand {
    destination: Destination,
    options: SwitchOptions,
    /// Opened in the desktop app after the switch.
    chat: Option<Chat>,
}

/// A detached switch is always started with the target's command name.
fn destination(account: String, options: SwitchOptions) -> Destination {
    if options.detached {
        Destination::Command(account)
    } else {
        Destination::Account(account)
    }
}

fn send(manager: &AccountManager, chat: &str, command: SwitchCommand) -> Result<()> {
    ensure_ready(manager)?;
    let chat = find_chat(chat, manager.service())?;
    manager.check_can_send(&chat, &command.destination)?;
    if chat.home != manager.service() {
        println!(
            "{} gets a copy: long outputs are cut, and images and {}'s thinking stay behind.",
            manager.service(),
            chat.home.cli()
        );
    }
    switch(
        manager,
        &SwitchCommand {
            chat: Some(chat),
            ..command
        },
    )
}

/// A chat of Claude Code, or else one of Codex: a copy in Codex has the same title, and the
/// original is meant then.
fn find_chat(query: &str, receiver: Service) -> Result<Chat> {
    let claude = account_manager(Service::Claude)?;
    ensure_ready(&claude)?;
    match chats::find(&claude.chats()?, query) {
        Err(Error::UnknownChat(_)) if receiver == Service::Claude => {}
        found => return Ok(found?.clone()),
    }
    let codex_chats = match account_manager(Service::ChatGpt).and_then(|chatgpt| chatgpt.chats()) {
        // Without ChatGPT on this computer there are no more chats to look through.
        Err(Error::NotInitialized(_) | Error::CodexNotFound | Error::DesktopNotInstalled(_)) => {
            Vec::new()
        }
        chats => chats?,
    };
    Ok(chats::find(&codex_chats, query)?.clone())
}

fn chats(manager: &AccountManager, all: bool) -> Result<()> {
    ensure_ready(manager)?;
    let chats = manager.chats()?;
    output::chats(&chats, if all { chats.len() } else { LATEST_CHATS });
    Ok(())
}

fn switch(manager: &AccountManager, command: &SwitchCommand) -> Result<()> {
    if command.options.detached {
        handoff::wait_until_detached(manager);
        let outcome = switch_here(manager, command, SessionPolicy::Allow);
        handoff::notify(
            &outcome
                .as_ref()
                .map_or_else(|error| format!("Switch failed: {error}"), ToOwned::to_owned),
        );
        return outcome.map(|_| ());
    }
    ensure_ready(manager)?;
    let target = manager.resolve(&command.destination)?;
    let leaves_app_running = target.id == manager.active_account()?.id;
    let policy = if command.options.yes {
        SessionPolicy::Allow
    } else if leaves_app_running {
        // No login changes, so there is nothing to ask about.
        SessionPolicy::Refuse
    } else {
        prompts::session_policy(manager)?
    };
    if !leaves_app_running && manager.started_by_desktop()? {
        let chat = command.chat.as_ref().map(|chat| chat.id);
        handoff::spawn(
            manager.locations(),
            &Handover {
                target: &target,
                chat,
            },
        )?;
        println!(
            "{app} will restart as {}. The switch runs outside {app}, so quitting it does not stop the switch; log: {}",
            target.name,
            manager.locations().switch_log().display(),
            app = manager.service().desktop_app()
        );
        return Ok(());
    }
    switch_here(manager, command, policy).map(|_| ())
}

/// Says how it went in the terminal, and returns the same words.
fn switch_here(
    manager: &AccountManager,
    command: &SwitchCommand,
    running_sessions: SessionPolicy,
) -> Result<String> {
    let ride = SwitchRequest {
        destination: command.destination.clone(),
        running_sessions,
    };
    let outcome = match &command.chat {
        None => manager.switch(&ride)?,
        Some(chat) => manager.send_chat(&ChatDelivery {
            chat: chat.clone(),
            ride,
        })?,
    };
    let title = command.chat.as_ref().map(|chat| chat.title.as_str());
    let description = output::describe(manager.service(), &outcome, title);
    println!("{description}");
    Ok(description)
}

/// The accounts of one service, or of every service that has any.
fn list(chosen: Option<Service>) -> Result<()> {
    if let Some(service) = chosen {
        let manager = account_manager(service)?;
        ensure_ready(&manager)?;
        output::summaries(service, &manager.summaries()?);
        return Ok(());
    }
    let in_use = ServicesInUse::find()?;
    let mut troubles = in_use.troubles;
    let has_headings = in_use.managers.len() > 1;
    for manager in &in_use.managers {
        match ensure_ready(manager).and_then(|()| Ok(manager.summaries()?)) {
            Ok(summaries) => {
                if has_headings {
                    println!("{}", manager.service());
                }
                output::summaries(manager.service(), &summaries);
            }
            Err(error) => troubles.push(format!("{}: {error}", manager.service())),
        }
    }
    if troubles.is_empty() {
        Ok(())
    } else {
        bail!(troubles.join("\nyeehaw: "))
    }
}

/// The services with accounts, or with a claude-switch setup to bring in.
struct ServicesInUse {
    managers: Vec<AccountManager>,
    /// What stands in the way of services that have accounts, too. It is no reason to leave the
    /// other service alone.
    troubles: Vec<String>,
}

impl ServicesInUse {
    /// Fails when there is not even one such service.
    fn find() -> Result<Self> {
        let environment = Environment::from_process()?;
        let mut managers = Vec::new();
        let mut troubles = Vec::new();
        let mut reason = None;
        for service in Service::ALL {
            let state =
                account_manager(service).and_then(|manager| Ok((manager.setup_state()?, manager)));
            match state {
                Ok((SetupState::Fresh, _)) => {}
                Ok((_, manager)) => managers.push(manager),
                Err(error) if environment.has_accounts(service) => {
                    troubles.push(format!("{service}: {error}"));
                }
                Err(error) => reason = reason.or(Some(error)),
            }
        }
        if managers.is_empty() && troubles.is_empty() {
            return Err(reason
                .unwrap_or(Error::NotInitialized(Service::Claude))
                .into());
        }
        Ok(Self { managers, troubles })
    }
}

fn status(manager: &AccountManager) -> Result<()> {
    ensure_ready(manager)?;
    println!("{}", manager.active_account()?.name);
    Ok(())
}

fn init(manager: &AccountManager, request: &AccountRequest) -> Result<()> {
    let change = manager.init(request.clone())?;
    println!(
        "Howdy, {}! This is the account that is logged in now.",
        change.account.name
    );
    output::links(manager.locations(), &change.links);
    Ok(())
}

fn import(manager: &AccountManager) -> Result<()> {
    let report = manager.import(&prompts::TerminalQuestions)?;
    output::import(&report);
    output::links(manager.locations(), &report.links);
    Ok(())
}

fn add(manager: &AccountManager, request: &AccountRequest) -> Result<()> {
    ensure_ready(manager)?;
    let change = manager.add(request.clone())?;
    println!(
        "New rider in town: {}. Switch with {}{} and log in once.",
        change.account.name,
        manager.service().command_prefix(),
        change.account.command
    );
    output::links(manager.locations(), &change.links);
    Ok(())
}

fn rename(manager: &AccountManager, account: &str, request: &AccountRequest) -> Result<()> {
    ensure_ready(manager)?;
    let change = manager.rename(account, request.clone())?;
    println!(
        "Renamed to {} ({}{}).",
        change.account.name,
        manager.service().command_prefix(),
        change.account.command
    );
    output::links(manager.locations(), &change.links);
    Ok(())
}

fn confirm_removal(service: Service, account: &str) -> Result<()> {
    let question = format!(
        "Remove the {service} account {account}? Its {} data goes to the {TRASH} and its saved {} login is deleted.",
        service.desktop_app(),
        service.cli()
    );
    if prompts::confirm(&question)? {
        Ok(())
    } else {
        bail!("nothing was removed")
    }
}

fn remove(manager: &AccountManager, account: &str) -> Result<()> {
    ensure_ready(manager)?;
    let removed = manager.remove(account)?;
    println!("Ran {} out of town.", removed.account.name);
    let app = manager.service().desktop_app();
    match &removed.data {
        RemovedData::Nothing => {}
        RemovedData::Trashed(folder) => {
            println!("Its {app} data is in {}.", folder.display());
        }
        RemovedData::Recycled => println!("Its {app} data is in the {TRASH}."),
        RemovedData::Kept { folder, reason } => println!(
            "Its {app} data could not be put in the {TRASH} ({reason}); it is in {}.",
            folder.display()
        ),
    }
    output::links(manager.locations(), &removed.links);
    Ok(())
}

/// Works without the desktop apps, which may be gone already when Yee-haw is uninstalled.
fn remove_commands() -> Result<()> {
    for name in commands::remove_all(&Environment::from_process()?)?.removed {
        println!("Removed command {name}");
    }
    Ok(())
}

/// Checks one service, or every service in use.
fn doctor(chosen: Option<Service>) -> Result<()> {
    let ServicesInUse { managers, troubles } = match chosen {
        Some(service) => ServicesInUse {
            managers: vec![account_manager(service)?],
            troubles: Vec::new(),
        },
        None => ServicesInUse::find()?,
    };
    let mut problems = troubles;
    let mut commands_created = false;
    for manager in &managers {
        let report = manager.doctor()?;
        if let Some(links) = &report.links {
            output::links(manager.locations(), links);
            commands_created |= !links.created.is_empty();
        }
        problems.extend(report.problems);
    }
    if let (false, Some(manager)) = (commands_created, managers.first()) {
        output::path_hint(manager.locations());
    }
    if problems.is_empty() {
        println!("All good.");
        return Ok(());
    }
    for problem in &problems {
        println!("Problem: {problem}");
    }
    bail!("{} problem(s) found", problems.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_command_line_is_consistent() {
        Cli::command().debug_assert();
        AccountShortcut::command().debug_assert();
    }

    #[test]
    fn a_command_name_can_be_chosen_next_to_the_name() {
        let cli = Cli::parse_from(["yeehaw", "add", "Side Project", "--command", "boss"]);
        let Command::Add { name, command } = cli.command else {
            panic!("not the add command");
        };
        assert_eq!(name, "Side Project");
        assert_eq!(command.name.as_deref(), Some("boss"));
    }

    fn service_of(arguments: &[&str]) -> Option<Service> {
        Cli::parse_from(arguments).service.map(Service::from)
    }

    #[test]
    fn the_service_can_stand_before_or_after_the_command() {
        assert_eq!(service_of(&["yeehaw", "list"]), None);
        for arguments in [
            ["yeehaw", "--service", "chatgpt", "status"],
            ["yeehaw", "status", "--service", "chatgpt"],
            ["yeehaw", "status", "-s", "codex"],
        ] {
            assert_eq!(service_of(&arguments), Some(Service::ChatGpt));
        }
    }

    /// The account commands on Windows and the detached switch are written with it.
    #[test]
    fn the_option_core_writes_is_understood() {
        for service in Service::ALL {
            let line = format!("yeehaw switch ata{} --yes", service.cli_option());
            let words: Vec<&str> = line.split(' ').collect();
            assert_eq!(service_of(&words).unwrap_or(Service::Claude), service);
        }
    }

    #[test]
    fn a_chat_is_sent_with_the_options_of_a_switch() {
        let cli = Cli::parse_from(["yeehaw", "send", "Fix the login", "Side Project", "--yes"]);
        let Command::Send {
            chat,
            account,
            options,
        } = cli.command
        else {
            panic!("not the send command");
        };
        assert_eq!(
            (chat.as_str(), account.as_str()),
            ("Fix the login", "Side Project")
        );
        assert!(options.yes && !options.detached);
        assert_eq!(
            destination(account, options),
            Destination::Account("Side Project".to_owned())
        );
    }

    #[test]
    fn a_detached_switch_goes_by_the_command_name() {
        let options = SwitchOptions {
            yes: true,
            detached: true,
        };
        assert_eq!(
            destination("work".to_owned(), options),
            Destination::Command("work".to_owned())
        );
    }
}

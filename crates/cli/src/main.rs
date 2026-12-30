mod handoff;
mod output;
mod prompts;

use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::{path::Path, process::ExitCode};
use yeehaw_core::{
    AccountManager, Destination, Environment, Error, Locations, RemovedData, Service,
    SessionPolicy, SetupState, SwitchOutcome, SwitchRequest,
    accounts::{AccountRequest, CommandName, DisplayName},
    commands::{self, AccountCommand},
    platform::System,
};

/// The name of the system's trash.
const TRASH: &str = if cfg!(windows) {
    "Recycle Bin"
} else {
    "Trash"
};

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
        Command::Switch { account, options } => {
            let destination = match account {
                None => Destination::Previous,
                // A detached switch is always started with the target's command name.
                Some(command) if options.detached => Destination::Command(command),
                Some(query) => Destination::Account(query),
            };
            switch(
                &account_manager(service)?,
                &SwitchCommand {
                    destination,
                    options,
                },
            )
        }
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
}

fn switch(manager: &AccountManager, command: &SwitchCommand) -> Result<()> {
    if command.options.detached {
        handoff::wait_until_detached(manager);
        let outcome = switch_here(
            manager,
            &SwitchRequest {
                destination: command.destination.clone(),
                running_sessions: SessionPolicy::Allow,
            },
        );
        handoff::notify(&output::notification(manager.service(), &outcome));
        return outcome.map(|_| ());
    }
    ensure_ready(manager)?;
    let target = manager.resolve(&command.destination)?;
    let policy = if command.options.yes {
        SessionPolicy::Allow
    } else {
        prompts::session_policy(manager)?
    };
    let leaves_app_running = target.id == manager.active_account()?.id;
    if !leaves_app_running && manager.started_by_desktop()? {
        handoff::spawn_switch(manager.locations(), &target)?;
        println!(
            "{app} will restart as {}. The switch runs outside {app}, so quitting it does not stop the switch; log: {}",
            target.name,
            manager.locations().switch_log().display(),
            app = manager.service().desktop_app()
        );
        return Ok(());
    }
    switch_here(
        manager,
        &SwitchRequest {
            destination: command.destination.clone(),
            running_sessions: policy,
        },
    )
    .map(|_| ())
}

fn switch_here(manager: &AccountManager, request: &SwitchRequest) -> Result<SwitchOutcome> {
    let outcome = manager.switch(request)?;
    println!("{}", output::describe(manager.service(), &outcome));
    Ok(outcome)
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
}

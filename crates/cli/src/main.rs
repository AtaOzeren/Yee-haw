mod handoff;
mod output;
mod prompts;

use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand};
use std::{path::Path, process::ExitCode};
use yeehaw_core::{
    AccountManager, Destination, Environment, Error, Locations, RemovedData, SessionPolicy,
    SetupState, SwitchOutcome, SwitchRequest,
    accounts::{AccountRequest, CommandName, DisplayName},
    commands::{self, account_command},
    platform::System,
};

/// The name of the system's trash.
const TRASH: &str = if cfg!(windows) {
    "Recycle Bin"
} else {
    "Trash"
};

/// Switch Claude Desktop and Claude Code between accounts.
#[derive(Parser)]
#[command(name = "yeehaw", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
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
    #[cfg_attr(windows, command(hide = true))] // The script only ever ran on macOS.
    Import,
    /// Add an account; you log in to it after the first switch
    Add {
        name: String,
        #[command(flatten)]
        command: CommandOption,
    },
    /// Rename an account and its yeehaw-claude-<account> command
    Rename {
        /// Current account name or command name
        account: String,
        new_name: String,
        #[command(flatten)]
        command: CommandOption,
    },
    #[cfg_attr(
        windows,
        doc = "Remove an account: its Claude Desktop data goes to the Recycle Bin"
    )]
    #[cfg_attr(
        not(windows),
        doc = "Remove an account: its Claude Desktop data goes to the Trash"
    )]
    Remove {
        account: String,
        /// Do not ask for confirmation
        #[arg(long, short)]
        yes: bool,
    },
    /// Check the setup and repair yeehaw-claude-<account> commands
    Doctor,
    /// Used by the Windows uninstaller: removes the yeehaw-claude-<account> commands
    #[command(hide = true)]
    RemoveCommands,
}

#[derive(Args)]
struct CommandOption {
    /// Command name to use instead of one derived from the name (yeehaw-claude-<command>)
    // Without an id of its own it would share one with the account's `name`.
    #[arg(id = "command", long = "command", value_name = "COMMAND")]
    name: Option<String>,
}

#[derive(Args, Clone, Copy)]
struct SwitchOptions {
    /// Switch even if Claude Code sessions are running
    #[arg(long, short)]
    yes: bool,
    /// Set by Yee-haw itself when it continues a switch outside Claude Desktop
    #[arg(long, hide = true)]
    detached: bool,
}

/// `yeehaw-claude-<account>`: the account comes from the program name.
#[derive(Parser)]
#[command(about = "Switch Claude Desktop and Claude Code to this account.")]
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
    if let Some(command) = account_command(&program) {
        let shortcut = AccountShortcut::parse();
        return switch(
            &account_manager()?,
            &SwitchCommand {
                destination: Destination::Command(command.to_owned()),
                options: shortcut.options,
            },
        );
    }
    match Cli::parse().command {
        Command::Switch { account, options } => {
            let destination = match account {
                None => Destination::Previous,
                // A detached switch is always started with the target's command name.
                Some(command) if options.detached => Destination::Command(command),
                Some(query) => Destination::Account(query),
            };
            switch(
                &account_manager()?,
                &SwitchCommand {
                    destination,
                    options,
                },
            )
        }
        Command::List => list(&account_manager()?),
        Command::Status => status(&account_manager()?),
        Command::Init { name, command } => {
            init(&account_manager()?, &account_request(&name, &command)?)
        }
        Command::Import => import(&account_manager()?),
        Command::Add { name, command } => {
            add(&account_manager()?, &account_request(&name, &command)?)
        }
        Command::Rename {
            account,
            new_name,
            command,
        } => rename(
            &account_manager()?,
            &account,
            &account_request(&new_name, &command)?,
        ),
        Command::Remove { account, yes } => {
            if !yes {
                confirm_removal(&account)?;
            }
            remove(&account_manager()?, &account)
        }
        Command::Doctor => doctor(&account_manager()?),
        Command::RemoveCommands => remove_commands(),
    }
}

fn account_manager() -> Result<AccountManager> {
    let environment = Environment::from_process()?;
    let executable = std::env::current_exe()?.canonicalize()?;
    let locations = Locations::native(&environment, executable)?;
    let system = System::native(&locations)?;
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
        SetupState::Fresh => Err(Error::NotInitialized.into()),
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
        handoff::notify(&output::notification(&outcome));
        return outcome.map(|_| ());
    }
    ensure_ready(manager)?;
    let target = manager.resolve(&command.destination)?;
    let policy = if command.options.yes {
        SessionPolicy::Allow
    } else {
        prompts::session_policy(manager)?
    };
    let leaves_claude_running = target.id == manager.active_account()?.id;
    if !leaves_claude_running && manager.started_by_desktop()? {
        handoff::spawn_switch(manager.locations(), &target)?;
        println!(
            "Claude Desktop will restart as {}. The switch runs outside Claude so quitting Claude does not stop it; log: {}",
            target.name,
            manager.locations().switch_log().display()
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
    println!("{}", output::describe(&outcome));
    Ok(outcome)
}

fn list(manager: &AccountManager) -> Result<()> {
    ensure_ready(manager)?;
    output::summaries(&manager.summaries()?);
    Ok(())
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
        "New rider in town: {}. Switch with yeehaw-claude-{} and log in once.",
        change.account.name, change.account.command
    );
    output::links(manager.locations(), &change.links);
    Ok(())
}

fn rename(manager: &AccountManager, account: &str, request: &AccountRequest) -> Result<()> {
    ensure_ready(manager)?;
    let change = manager.rename(account, request.clone())?;
    println!(
        "Renamed to {} (yeehaw-claude-{}).",
        change.account.name, change.account.command
    );
    output::links(manager.locations(), &change.links);
    Ok(())
}

fn confirm_removal(account: &str) -> Result<()> {
    let question = format!(
        "Remove {account}? Its Claude Desktop data goes to the {TRASH} and its saved Claude Code login is deleted."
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
    match &removed.data {
        RemovedData::Nothing => {}
        RemovedData::Trashed(folder) => {
            println!("Its Claude Desktop data is in {}.", folder.display());
        }
        RemovedData::Recycled => println!("Its Claude Desktop data is in the {TRASH}."),
        RemovedData::Kept { folder, reason } => println!(
            "Its Claude Desktop data could not be put in the {TRASH} ({reason}); it is in {}.",
            folder.display()
        ),
    }
    output::links(manager.locations(), &removed.links);
    Ok(())
}

/// Works without Claude Desktop, which may be gone already when Yee-haw is uninstalled.
fn remove_commands() -> Result<()> {
    for name in commands::remove_all(&Environment::from_process()?)?.removed {
        println!("Removed command {name}");
    }
    Ok(())
}

fn doctor(manager: &AccountManager) -> Result<()> {
    let report = manager.doctor()?;
    if let Some(links) = &report.links {
        output::links(manager.locations(), links);
        if links.created.is_empty() {
            output::path_hint(manager.locations());
        }
    }
    if report.problems.is_empty() {
        println!("All good.");
        return Ok(());
    }
    for problem in &report.problems {
        println!("Problem: {problem}");
    }
    bail!("{} problem(s) found", report.problems.len())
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
}

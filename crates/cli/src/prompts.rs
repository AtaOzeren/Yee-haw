//! Questions asked in the terminal. Without a terminal to ask in, nothing is guessed except
//! what the user decided as the default.

use anyhow::{Result, bail};
use std::io::{self, BufRead, IsTerminal, Write};
use yeehaw_core::{
    AccountManager, Error, OwnerQuestion, SessionPolicy, SetupQuestions, accounts::AccountId,
};

/// Running sessions of the command line tool keep the old login in memory and may write it back.
pub fn session_policy(manager: &AccountManager) -> Result<SessionPolicy> {
    let sessions = manager.running_sessions()?;
    if sessions.is_empty() {
        return Ok(SessionPolicy::Refuse);
    }
    let question = format!(
        "{} {} session(s) are running. They keep the old login and may save it again when it refreshes. Switch anyway?",
        sessions.len(),
        manager.service().cli()
    );
    if confirm(&question)? {
        Ok(SessionPolicy::Allow)
    } else {
        bail!(
            "nothing was switched; close the {} sessions or pass --yes",
            manager.service().cli()
        )
    }
}

/// Yes/no question; the answer defaults to no.
pub fn confirm(question: &str) -> Result<bool> {
    if !io::stdin().is_terminal() {
        bail!("{question} (no terminal to ask in; pass --yes to confirm)");
    }
    let answer = ask(&format!("{question} [y/N] "))?;
    Ok(matches!(answer.to_lowercase().as_str(), "y" | "yes"))
}

fn ask(prompt: &str) -> io::Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer)?;
    Ok(answer.trim().to_owned())
}

pub struct TerminalQuestions;

impl SetupQuestions for TerminalQuestions {
    fn active_account_name(&self, stored_names: &[String]) -> yeehaw_core::Result<String> {
        if !io::stdin().is_terminal() {
            return Err(Error::Inconsistent(
                "claude-switch did not record which account is logged in; run `yeehaw import` in a terminal".to_owned(),
            ));
        }
        println!(
            "claude-switch did not record which account is logged in now. Its other accounts: {}.",
            stored_names.join(", ")
        );
        loop {
            let name = ask("Name of the account that is logged in now: ").map_err(answer_error)?;
            if !name.is_empty() {
                return Ok(name);
            }
        }
    }

    /// Without a terminal nothing is moved while sessions run.
    fn allow_running_sessions(&self, count: usize) -> yeehaw_core::Result<bool> {
        if !io::stdin().is_terminal() {
            return Ok(false);
        }
        let answer = ask(&format!(
            "{count} Claude Code session(s) are running and may save the login back. Continue? [y/N] "
        ))
        .map_err(answer_error)?;
        Ok(matches!(answer.to_lowercase().as_str(), "y" | "yes"))
    }

    /// Without a terminal the login goes to the account in use in Claude Desktop.
    fn claude_code_owner(&self, question: &OwnerQuestion) -> yeehaw_core::Result<AccountId> {
        if !io::stdin().is_terminal() {
            return Ok(question.active);
        }
        println!(
            "Claude Code is logged in as {}. Which account is that?",
            question.email
        );
        let mut default = 1;
        for (index, account) in question.accounts.iter().enumerate() {
            let number = index + 1;
            if account.id == question.active {
                default = number;
                println!("  {number}) {} (in use in Claude Desktop)", account.name);
            } else {
                println!("  {number}) {}", account.name);
            }
        }
        loop {
            let answer = ask(&format!("Number [{default}]: ")).map_err(answer_error)?;
            let choice = if answer.is_empty() {
                Some(default)
            } else {
                answer.parse::<usize>().ok()
            };
            if let Some(account) = choice
                .and_then(|number| number.checked_sub(1))
                .and_then(|index| question.accounts.get(index))
            {
                return Ok(account.id);
            }
            println!("Pick a number from the list.");
        }
    }
}

fn answer_error(source: io::Error) -> Error {
    Error::Io {
        context: "reading the answer".to_owned(),
        source,
    }
}

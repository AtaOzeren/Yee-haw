//! Keychain access through `/usr/bin/security`, the way Claude Code does it.
//!
//! An unsigned Yee-haw binary changes identity with every build, so Keychain access granted to
//! it would be asked for again after each update; `/usr/bin/security` keeps one identity.

use super::tool_failure;
use crate::{
    Error, Result, hex,
    platform::{SecretItem, SecretStore},
};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

const SECURITY: &str = "/usr/bin/security";
const ITEM_NOT_FOUND: i32 = 44;
/// `security -i` stores garbage for input lines longer than about 4 KB while still reporting
/// failure; Claude Code switches to arguments above the same size.
const MAX_INTERACTIVE_LINE: usize = 4032;

pub(super) struct SecurityCli;

impl SecretStore for SecurityCli {
    fn read(&self, item: &SecretItem) -> Result<Option<String>> {
        let output = run(Command::new(SECURITY).args([
            "find-generic-password",
            "-a",
            &item.account,
            "-s",
            &item.service,
            "-w",
        ]))?;
        match output.status.code() {
            Some(0) => decode_password(&output.stdout).map(Some),
            Some(ITEM_NOT_FOUND) => Ok(None),
            _ => Err(tool_failure("security", &output)),
        }
    }

    /// The secret goes in on stdin, hex-encoded, so other processes cannot read it from the
    /// command line; only values too long for one input line fall back to arguments.
    fn write(&self, item: &SecretItem, value: &str) -> Result<()> {
        check_quotable(item)?;
        let encoded = hex::encode(value.as_bytes());
        let line = format!(
            "add-generic-password -U -a \"{}\" -s \"{}\" -X \"{encoded}\"\n",
            item.account, item.service
        );
        let output = if line.len() <= MAX_INTERACTIVE_LINE {
            run_with_input(Command::new(SECURITY).arg("-i"), &line)?
        } else {
            run(Command::new(SECURITY).args([
                "add-generic-password",
                "-U",
                "-a",
                &item.account,
                "-s",
                &item.service,
                "-X",
                &encoded,
            ]))?
        };
        if output.status.success() {
            Ok(())
        } else {
            Err(tool_failure("security", &output))
        }
    }

    fn delete(&self, item: &SecretItem) -> Result<()> {
        let output = run(Command::new(SECURITY).args([
            "delete-generic-password",
            "-a",
            &item.account,
            "-s",
            &item.service,
        ]))?;
        match output.status.code() {
            Some(0 | ITEM_NOT_FOUND) => Ok(()),
            _ => Err(tool_failure("security", &output)),
        }
    }
}

fn run(command: &mut Command) -> Result<Output> {
    command
        .stdin(Stdio::null())
        .output()
        .map_err(Error::io("running security"))
}

fn run_with_input(command: &mut Command, input: &str) -> Result<Output> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(Error::io("running security"))?;
    child
        .stdin
        .take()
        .expect("stdin was requested as a pipe")
        .write_all(input.as_bytes())
        .map_err(Error::io("sending input to security"))?;
    child
        .wait_with_output()
        .map_err(Error::io("waiting for security"))
}

/// Names are placed inside double quotes on the `security -i` input line.
fn check_quotable(item: &SecretItem) -> Result<()> {
    let unsafe_character = |character: char| character == '"' || character.is_control();
    if item.service.contains(unsafe_character) || item.account.contains(unsafe_character) {
        return Err(Error::Inconsistent(format!(
            "the Keychain item name '{}' contains characters Yee-haw cannot pass on",
            item.service
        )));
    }
    Ok(())
}

/// `security -w` prints the value as hex when it holds non-ASCII bytes. Every value Yee-haw
/// stores is a JSON object starting with `{`, so hex output is never a plain value.
fn decode_password(stdout: &[u8]) -> Result<String> {
    let invalid = || Error::format("a Keychain item", &"its value is not valid UTF-8");
    let text = std::str::from_utf8(stdout).map_err(|_| invalid())?;
    let value = text.strip_suffix('\n').unwrap_or(text);
    match hex::decode(value) {
        Some(bytes) => String::from_utf8(bytes).map_err(|_| invalid()),
        None => Ok(value.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_output_loses_only_the_trailing_newline() {
        assert_eq!(decode_password(b"{\"a\":1}\n").unwrap(), "{\"a\":1}");
    }

    #[test]
    fn hex_output_is_decoded() {
        let value = "{\"note\":\"ünicode\"}";
        let output = format!("{}\n", hex::encode(value.as_bytes()));
        assert_eq!(decode_password(output.as_bytes()).unwrap(), value);
    }

    #[test]
    fn names_with_quotes_are_refused() {
        let item = SecretItem {
            service: "bad\"name".to_owned(),
            account: "ata".to_owned(),
        };
        assert!(check_quotable(&item).is_err());
    }
}

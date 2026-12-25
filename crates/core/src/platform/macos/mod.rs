mod desktop_app;
mod keychain;
mod processes;

use super::System;
use crate::Locations;

pub(super) fn system(locations: &Locations) -> System {
    let claude = processes::ClaudeProcesses::new(locations);
    System {
        secrets: Box::new(keychain::SecurityCli),
        desktop: Box::new(desktop_app::ClaudeDesktop::new(claude.clone())),
        processes: Box::new(claude),
        recycler: None,
    }
}

fn tool_failure(tool: &str, output: &std::process::Output) -> crate::Error {
    let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    crate::Error::Tool {
        tool: tool.to_owned(),
        message: if message.is_empty() {
            format!("exit status {}", output.status)
        } else {
            message
        },
    }
}

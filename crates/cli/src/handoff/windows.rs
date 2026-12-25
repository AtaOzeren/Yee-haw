use std::{
    os::windows::process::CommandExt,
    process::Command,
    thread,
    time::{Duration, Instant},
};
use windows::{
    UI::Notifications::{ToastNotification, ToastNotificationManager, ToastTemplateType},
    core::HSTRING,
};
use yeehaw_core::AccountManager;

/// A console of its own that nobody sees: closing Claude's terminal ends every program that uses
/// that terminal's console.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Ctrl+C in the terminal does not reach the switch.
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
const DETACH_TIMEOUT: Duration = Duration::from_secs(5);
const DETACH_POLL: Duration = Duration::from_millis(25);

/// Windows shows notifications only for apps it knows. The installer makes Yee-haw known under
/// the identifier in `tauri.conf.json`; a `yeehaw` built from source borrows PowerShell's.
const YEEHAW_APP: &str = "dev.yeehaw.switcher";
const POWERSHELL_APP: &str =
    r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";

pub fn detach(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
}

/// The process that started this one exits right away; from then on nothing connects this process
/// to Claude Desktop.
pub fn wait_until_detached(manager: &AccountManager) {
    let deadline = Instant::now() + DETACH_TIMEOUT;
    loop {
        match manager.started_by_desktop() {
            Ok(false) => return,
            Ok(true) if Instant::now() < deadline => thread::sleep(DETACH_POLL),
            Ok(true) => {
                eprintln!("Still attached to Claude after {DETACH_TIMEOUT:?}; switching anyway.");
                return;
            }
            Err(error) => {
                eprintln!("Checking what started this switch failed: {error}; switching anyway.");
                return;
            }
        }
    }
}

/// Nobody watches a detached switch's terminal, so the result becomes a notification. A failure
/// to show it is written to the switch log.
pub fn notify(message: &str) {
    if let Err(error) = show(message) {
        eprintln!("Showing the notification failed: {error}");
    }
}

fn show(message: &str) -> windows::core::Result<()> {
    let content = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
    let lines = content.GetElementsByTagName(&HSTRING::from("text"))?;
    for (index, text) in (0..).zip(["Yee-haw", message]) {
        lines
            .Item(index)?
            .AppendChild(&content.CreateTextNode(&HSTRING::from(text))?)?;
    }
    let own = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(YEEHAW_APP))?;
    // Only an app Windows knows has a setting; showing for any other quietly does nothing.
    let notifier = if own.Setting().is_ok() {
        own
    } else {
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(POWERSHELL_APP))?
    };
    notifier.Show(&ToastNotification::CreateToastNotification(&content)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run it with `cargo test -p yeehaw-cli -- --ignored` and look at the corner of the screen.
    #[test]
    #[ignore = "shows a real notification"]
    fn a_notification_is_accepted() {
        show("Ridin' as <Işık & \"Ata\"> now.").unwrap();
    }
}

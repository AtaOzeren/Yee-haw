mod desktop_app;
mod install;
mod processes;
mod recycle_bin;
mod secrets;

pub use install::DesktopProgram;

use super::{DesktopApp, System, file_login::WithFileLogin};
use crate::{Environment, Locations, Result, Service, locations::Desktop};
use secrets::CredentialManager;

/// The folders come from the registry and Windows' own variables, not from Yee-haw's environment.
pub(crate) fn find_desktop(service: Service, _environment: &Environment) -> Result<Desktop> {
    install::find_desktop(service)
}

pub(super) fn system(locations: &Locations) -> System {
    let processes = processes::ServiceProcesses::new(locations);
    System {
        secrets: Box::new(WithFileLogin::new(CredentialManager, locations)),
        desktop: locations.desktop_program.clone().map(|program| {
            Box::new(desktop_app::WindowsApp::new(program, processes.clone()))
                as Box<dyn DesktopApp>
        }),
        processes: Box::new(processes),
        importer: None,
        recycler: Some(Box::new(recycle_bin::RecycleBin)),
    }
}

/// Whole switches with the real file, folder permissions and Credential Manager. Only Claude
/// Desktop is a fake, and everything else happens in a temporary folder.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AccountManager, Destination, SessionPolicy, SwitchRequest,
        accounts::{Account, AccountRequest, DisplayName},
        platform::SecretStore,
        test_support::{FakeSystem, TestLocations},
    };
    use serde_json::{Value, json};
    use std::{fs, path::Path, process::Command};

    /// A right of the kind that Claude's package has on its folder.
    const PACKAGE_RIGHT: &str = "*S-1-15-3-1:(OI)(CI)F";

    struct Computer {
        test: TestLocations,
        manager: AccountManager,
        accounts: Vec<Account>,
    }

    impl Computer {
        fn new() -> Self {
            let mut test = TestLocations::new();
            let locations = &mut test.locations;
            locations.claude_code_credentials.service = locations
                .claude_code_config_file
                .with_file_name(".credentials.json")
                .display()
                .to_string();
            let system = System {
                secrets: Box::new(WithFileLogin::new(CredentialManager, locations)),
                ..FakeSystem::default().system()
            };
            let manager = AccountManager::new(locations.clone(), system);
            Self {
                test,
                manager,
                accounts: Vec::new(),
            }
        }

        fn log_in(&self, who: &str) {
            let data = &self.test.locations.desktop_data_dir;
            fs::create_dir_all(data).unwrap();
            fs::write(data.join("owner.txt"), who).unwrap();
            let login = json!({"mcpOAuth": "shared", "claudeAiOauth": {"accessToken": who}});
            fs::write(self.login_file(), login.to_string()).unwrap();
        }

        fn login_file(&self) -> &Path {
            Path::new(&self.test.locations.claude_code_credentials.service)
        }

        fn switch_to(&self, name: &str) {
            self.manager
                .switch(&SwitchRequest {
                    destination: Destination::Account(name.to_owned()),
                    running_sessions: SessionPolicy::Refuse,
                })
                .unwrap();
        }

        /// Who is logged in to Claude Desktop and to Claude Code.
        fn logged_in(&self) -> (Option<String>, Option<String>) {
            let data = &self.test.locations.desktop_data_dir;
            let text = fs::read_to_string(self.login_file()).unwrap();
            let login: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(login["mcpOAuth"], "shared");
            (
                fs::read_to_string(data.join("owner.txt")).ok(),
                login["claudeAiOauth"]["accessToken"]
                    .as_str()
                    .map(str::to_owned),
            )
        }
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            for account in &self.accounts {
                let _ =
                    CredentialManager.delete(&self.test.locations.stored_login_item(account.id));
            }
        }
    }

    #[test]
    fn accounts_keep_their_logins_through_real_switches() {
        let mut computer = Computer::new();
        let request = |name| AccountRequest::named(DisplayName::parse(name).unwrap());
        let both = |who: &str| (Some(who.to_owned()), Some(who.to_owned()));
        computer.log_in("ata");
        let granted = Command::new("icacls")
            .arg(&computer.test.locations.desktop_data_dir)
            .args(["/grant", PACKAGE_RIGHT])
            .output()
            .unwrap();
        assert!(granted.status.success());
        let first = computer.manager.init(request("ata")).unwrap().account;
        let second = computer.manager.add(request("Işık")).unwrap().account;
        computer.accounts = vec![first, second];

        computer.switch_to("Işık");
        assert_eq!(computer.logged_in(), (None, None));
        let rights = Command::new("icacls")
            .arg(&computer.test.locations.desktop_data_dir)
            .output()
            .unwrap();
        // icacls names this right in the language of Windows, so only its flags are compared.
        let rights = String::from_utf8_lossy(&rights.stdout).into_owned();
        assert!(
            rights
                .lines()
                .any(|line| line.trim_end().ends_with(":(OI)(CI)(F)"))
        );

        computer.log_in("isik");
        for _ in 0..3 {
            computer.switch_to("ata");
            assert_eq!(computer.logged_in(), both("ata"));
            computer.switch_to("Işık");
            assert_eq!(computer.logged_in(), both("isik"));
        }
    }
}

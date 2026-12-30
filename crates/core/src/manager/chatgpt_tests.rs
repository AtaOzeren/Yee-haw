//! Whole operations on ChatGPT accounts, in a temporary folder with a fake Keychain, desktop app
//! and process list.

use super::*;
use crate::{
    codex::login_of,
    commands::service_command_file,
    long_secret::LongSecret,
    test_support::{FakeSystem, TestLocations},
};
use std::fs;

const OWNER_FILE: &str = "owner.txt";
const SETTINGS: &str = "model = \"gpt-6\"\n";

struct Scenario {
    test: TestLocations,
    fake: FakeSystem,
    manager: AccountManager,
}

impl Scenario {
    fn new() -> Self {
        Self::on(FakeSystem::default())
    }

    fn on(fake: FakeSystem) -> Self {
        let test = TestLocations::of(Service::ChatGpt);
        let manager = AccountManager::new(test.locations.clone(), fake.system());
        Self {
            test,
            fake,
            manager,
        }
    }

    /// `ata` in use and logged in everywhere, and an empty account `work`.
    fn ata_with_work_added() -> Self {
        Self::ata_with_work_added_on(FakeSystem::default())
    }

    fn ata_with_work_added_on(fake: FakeSystem) -> Self {
        let scenario = Self::on(fake);
        scenario.app_used_by("ata");
        scenario.codex_logged_in_as("ata@example.com");
        fs::write(scenario.codex_file("config.toml"), SETTINGS).unwrap();
        scenario.manager.init(request("ata")).unwrap();
        scenario.manager.add(request("work")).unwrap();
        scenario
    }

    fn locations(&self) -> &Locations {
        &self.test.locations
    }

    fn codex_file(&self, name: &str) -> PathBuf {
        self.locations().codex_home.join(name)
    }

    fn app_used_by(&self, who: &str) {
        fs::create_dir_all(&self.locations().desktop_data_dir).unwrap();
        fs::write(self.locations().desktop_data_dir.join(OWNER_FILE), who).unwrap();
    }

    fn app_user(&self) -> Option<String> {
        fs::read_to_string(self.locations().desktop_data_dir.join(OWNER_FILE)).ok()
    }

    fn codex_logged_in_as(&self, email: &str) {
        fs::create_dir_all(&self.locations().codex_home).unwrap();
        fs::write(self.codex_file("auth.json"), login_of(email)).unwrap();
    }

    fn codex_login(&self) -> Option<String> {
        fs::read_to_string(self.codex_file("auth.json")).ok()
    }

    fn switch_to(&self, name: &str) -> Result<SwitchOutcome> {
        self.manager.switch(&SwitchRequest {
            destination: Destination::Account(name.to_owned()),
            running_sessions: SessionPolicy::Refuse,
        })
    }

    fn active_name(&self) -> String {
        self.manager.active_account().unwrap().name.to_string()
    }

    fn command_exists(&self, command: &str) -> bool {
        service_command_file(Service::ChatGpt, &self.locations().bin_dir, command)
            .symlink_metadata()
            .is_ok()
    }
}

/// Puts a folder where the list of accounts is written before it is renamed into place.
fn block_saving_accounts(scenario: &Scenario) {
    let unfinished = format!(
        ".{}.yeehaw-{}",
        Service::ChatGpt.registry_file(),
        std::process::id()
    );
    fs::create_dir(scenario.locations().yeehaw_dir.join(unfinished)).unwrap();
}

fn request(name: &str) -> AccountRequest {
    AccountRequest::named(DisplayName::parse(name).unwrap())
}

#[test]
fn a_new_account_starts_logged_out_with_the_shared_settings() {
    let scenario = Scenario::ata_with_work_added();

    let outcome = scenario.switch_to("work").unwrap();

    assert!(matches!(
        outcome,
        SwitchOutcome::Switched {
            desktop: DesktopStart::Started,
            ..
        }
    ));
    assert_eq!(scenario.active_name(), "work");
    assert_eq!(scenario.app_user(), None);
    assert_eq!(scenario.codex_login(), None);
    assert_eq!(
        fs::read_to_string(scenario.codex_file("config.toml")).unwrap(),
        SETTINGS
    );
    assert_eq!(scenario.fake.desktop.calls(), ["quit", "launch"]);
}

#[test]
fn every_login_comes_back_exactly_as_codex_wrote_it() {
    let scenario = Scenario::ata_with_work_added();
    scenario.switch_to("work").unwrap();
    scenario.app_used_by("work");
    scenario.codex_logged_in_as("work@example.com");

    for _ in 0..3 {
        scenario.switch_to("ata").unwrap();
        assert_eq!(scenario.app_user().as_deref(), Some("ata"));
        assert_eq!(scenario.codex_login(), Some(login_of("ata@example.com")));

        scenario.switch_to("work").unwrap();
        assert_eq!(scenario.app_user().as_deref(), Some("work"));
        assert_eq!(scenario.codex_login(), Some(login_of("work@example.com")));
    }
}

/// Codex replaces the login whenever it refreshes it; the newest one is the one that works.
#[test]
fn a_refreshed_login_replaces_the_stored_one() {
    let scenario = Scenario::ata_with_work_added();
    scenario.switch_to("work").unwrap();
    scenario.switch_to("ata").unwrap();
    let refreshed = login_of("ata@example.com").replace("refresh-", "newer-");
    fs::write(scenario.codex_file("auth.json"), &refreshed).unwrap();

    scenario.switch_to("work").unwrap();
    scenario.switch_to("ata").unwrap();

    assert_eq!(scenario.codex_login(), Some(refreshed));
}

#[test]
fn stored_logins_are_only_in_the_secret_store() {
    let scenario = Scenario::ata_with_work_added();
    scenario.switch_to("work").unwrap();

    let mut folders = vec![scenario.locations().yeehaw_dir.clone()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
                assert!(!text.contains("refresh-"), "{}", path.display());
            }
        }
    }
    let stored = scenario.fake.secrets.values().concat();
    assert!(stored.contains("refresh-ata@example.com"));
}

#[test]
fn summaries_show_whose_each_login_is() {
    let scenario = Scenario::ata_with_work_added();
    scenario.switch_to("work").unwrap();
    scenario.codex_logged_in_as("work@example.com");

    let summaries = scenario.manager.summaries().unwrap();

    let shown: Vec<_> = summaries
        .iter()
        .map(|summary| (summary.signed_in_as.as_deref(), summary.active))
        .collect();
    assert_eq!(
        shown,
        [
            (Some("ata@example.com"), false),
            (Some("work@example.com"), true)
        ]
    );
}

#[test]
fn an_account_logged_out_of_codex_stays_logged_out() {
    let scenario = Scenario::ata_with_work_added();
    scenario.switch_to("work").unwrap();
    scenario.switch_to("ata").unwrap();
    fs::remove_file(scenario.codex_file("auth.json")).unwrap();

    scenario.switch_to("work").unwrap();
    assert_eq!(scenario.manager.summaries().unwrap()[0].signed_in_as, None);
    scenario.switch_to("ata").unwrap();

    assert_eq!(scenario.codex_login(), None);
}

#[test]
fn running_codex_sessions_need_permission() {
    let scenario = Scenario::ata_with_work_added();
    scenario.fake.processes.set_sessions(&[41]);

    let refused = scenario.switch_to("work").unwrap_err();

    assert_eq!(refused.to_string(), "1 Codex session(s) are running");
    assert_eq!(scenario.fake.desktop.calls(), Vec::<&str>::new());
    scenario
        .manager
        .switch(&SwitchRequest {
            destination: Destination::Command("work".to_owned()),
            running_sessions: SessionPolicy::Allow,
        })
        .unwrap();
    assert_eq!(scenario.active_name(), "work");
}

#[test]
fn a_failed_switch_restores_the_app_and_the_login() {
    let scenario = Scenario::ata_with_work_added();
    let ata = scenario.manager.active_account().unwrap();
    let item = scenario.locations().stored_login_item(ata.id).service;
    scenario.fake.secrets.fail_next_write_to(&item);

    let outcome = scenario.switch_to("work");

    assert!(
        matches!(outcome, Err(Error::RolledBack { .. })),
        "{outcome:?}"
    );
    assert_eq!(scenario.active_name(), "ata");
    assert_eq!(scenario.app_user().as_deref(), Some("ata"));
    assert_eq!(scenario.codex_login(), Some(login_of("ata@example.com")));
    assert_eq!(scenario.fake.desktop.calls(), ["quit", "launch"]);
}

/// The list of accounts is saved last, when both the app and the login have already moved.
#[test]
fn a_switch_that_cannot_be_recorded_is_undone() {
    let scenario = Scenario::ata_with_work_added();
    let registry = scenario.locations().registry_file();
    let saved = fs::read(&registry).unwrap();
    block_saving_accounts(&scenario);

    let outcome = scenario.switch_to("work");

    assert!(
        matches!(outcome, Err(Error::RolledBack { .. })),
        "{outcome:?}"
    );
    assert_eq!(fs::read(&registry).unwrap(), saved);
    assert_eq!(scenario.app_user().as_deref(), Some("ata"));
    assert_eq!(scenario.codex_login(), Some(login_of("ata@example.com")));
}

#[test]
fn a_login_in_the_system_keyring_is_refused_before_anything_changes() {
    let scenario = Scenario::ata_with_work_added();
    let settings = "cli_auth_credentials_store = \"keyring\"\n";
    fs::write(scenario.codex_file("config.toml"), settings).unwrap();

    let refused = scenario.switch_to("work").unwrap_err();

    assert!(refused.to_string().contains("keyring"), "{refused}");
    assert_eq!(scenario.fake.desktop.calls(), Vec::<&str>::new());
    let problems = scenario.manager.doctor().unwrap().problems;
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("cli_auth_credentials_store"));

    let fresh = Scenario::new();
    fs::create_dir_all(&fresh.locations().codex_home).unwrap();
    fs::write(fresh.codex_file("config.toml"), settings).unwrap();
    assert!(fresh.manager.init(request("ata")).is_err());
    assert_eq!(fresh.manager.setup_state().unwrap(), SetupState::Fresh);
}

#[test]
fn a_login_of_unknown_format_is_left_alone() {
    let scenario = Scenario::ata_with_work_added();
    fs::write(scenario.codex_file("auth.json"), "not json").unwrap();
    assert!(scenario.switch_to("work").is_err());
    assert_eq!(scenario.fake.desktop.calls(), Vec::<&str>::new());
    assert_eq!(scenario.codex_login().as_deref(), Some("not json"));
}

#[cfg(unix)]
#[test]
fn a_linked_login_file_stays_a_link() {
    let scenario = Scenario::ata_with_work_added();
    let elsewhere = scenario.locations().support_dir.join("dotfiles-auth.json");
    fs::rename(scenario.codex_file("auth.json"), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, scenario.codex_file("auth.json")).unwrap();
    let link = scenario.codex_file("auth.json");

    scenario.switch_to("work").unwrap();
    assert!(link.is_symlink() && !elsewhere.exists());
    assert_eq!(scenario.manager.summaries().unwrap()[1].signed_in_as, None);

    scenario.switch_to("ata").unwrap();
    assert!(link.is_symlink());
    assert_eq!(
        fs::read_to_string(&elsewhere).unwrap(),
        login_of("ata@example.com")
    );

    block_saving_accounts(&scenario);
    let failed = scenario.switch_to("work");
    assert!(
        matches!(failed, Err(Error::RolledBack { .. })),
        "{failed:?}"
    );
    assert_eq!(scenario.codex_login(), Some(login_of("ata@example.com")));
}

#[cfg(unix)]
#[test]
fn the_login_file_is_private() {
    use std::os::unix::fs::PermissionsExt;

    let scenario = Scenario::ata_with_work_added();
    scenario.switch_to("work").unwrap();
    scenario.switch_to("ata").unwrap();
    let mode = fs::metadata(scenario.codex_file("auth.json"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn codex_without_the_desktop_app_switches_too() {
    let scenario = Scenario::on(FakeSystem {
        without_desktop: true,
        ..FakeSystem::default()
    });
    scenario.codex_logged_in_as("ata@example.com");
    scenario.manager.init(request("ata")).unwrap();
    scenario.manager.add(request("work")).unwrap();

    let outcome = scenario.switch_to("work").unwrap();

    assert!(matches!(
        outcome,
        SwitchOutcome::Switched {
            desktop: DesktopStart::NotInstalled,
            ..
        }
    ));
    assert_eq!(scenario.codex_login(), None);
    assert!(!scenario.locations().desktop_data_dir.exists());
    scenario.switch_to("ata").unwrap();
    assert_eq!(scenario.codex_login(), Some(login_of("ata@example.com")));
}

/// Moving the data folder away from a running app would mix up two accounts' data.
#[test]
fn an_app_yeehaw_cannot_quit_stops_the_switch() {
    for without_desktop in [true, false] {
        let scenario = Scenario::ata_with_work_added_on(FakeSystem {
            without_desktop,
            ..FakeSystem::default()
        });
        scenario.fake.processes.run_unknown_copy(true);

        let refused = scenario.switch_to("work").unwrap_err();

        assert!(refused.to_string().contains("quit it"), "{refused}");
        assert_eq!(scenario.fake.desktop.calls(), Vec::<&str>::new());
        assert_eq!(scenario.active_name(), "ata");
        assert_eq!(scenario.app_user().as_deref(), Some("ata"));
        scenario.fake.processes.run_unknown_copy(false);
        scenario.switch_to("work").unwrap();
        assert_eq!(scenario.app_user(), None);
    }
}

/// Windows removes the folder around the data together with the app.
#[test]
fn data_comes_back_even_when_the_folder_around_it_is_gone() {
    let mut test = TestLocations::of(Service::ChatGpt);
    let package = test.locations.support_dir.join("Package");
    test.locations.desktop_data_dir = package.join("Codex");
    let fake = FakeSystem::default();
    let scenario = Scenario {
        manager: AccountManager::new(test.locations.clone(), fake.system()),
        test,
        fake,
    };
    scenario.app_used_by("ata");
    scenario.manager.init(request("ata")).unwrap();
    scenario.manager.add(request("work")).unwrap();
    scenario.switch_to("work").unwrap();
    fs::remove_dir_all(package).unwrap();

    scenario.switch_to("ata").unwrap();

    assert_eq!(scenario.app_user().as_deref(), Some("ata"));
}

/// A keyring that was reset must not pass for an account that is logged out.
#[test]
fn a_login_missing_from_the_secret_store_stops_the_switch() {
    let scenario = Scenario::ata_with_work_added();
    let ata = scenario.manager.active_account().unwrap();
    scenario.switch_to("work").unwrap();
    scenario.codex_logged_in_as("work@example.com");
    let item = scenario.locations().stored_login_item(ata.id);
    LongSecret::new(&scenario.fake.secrets, item)
        .delete()
        .unwrap();

    let refused = scenario.switch_to("ata").unwrap_err();

    assert!(refused.to_string().contains("password store"), "{refused}");
    assert_eq!(scenario.fake.desktop.calls(), ["quit", "launch"]);
    assert_eq!(scenario.codex_login(), Some(login_of("work@example.com")));
}

/// Someone uses only Codex at first and gets the ChatGPT app later.
#[test]
fn an_app_installed_later_belongs_to_the_account_in_use() {
    let scenario = Scenario::new();
    scenario.codex_logged_in_as("ata@example.com");
    scenario.manager.init(request("ata")).unwrap();
    scenario.manager.add(request("work")).unwrap();
    scenario.switch_to("work").unwrap();
    scenario.app_used_by("work");

    scenario.switch_to("ata").unwrap();
    assert_eq!(scenario.app_user(), None);

    scenario.switch_to("work").unwrap();
    assert_eq!(scenario.app_user().as_deref(), Some("work"));
}

#[test]
fn removing_an_account_forgets_every_part_of_its_login() {
    let scenario = Scenario::ata_with_work_added();
    let long = login_of(&format!("{}@example.com", "x".repeat(4000)));
    fs::write(scenario.codex_file("auth.json"), long).unwrap();
    scenario.switch_to("work").unwrap();
    assert!(scenario.fake.secrets.values().len() > 1);

    let removed = scenario.manager.remove("ata").unwrap();

    let RemovedData::Trashed(folder) = removed.data else {
        panic!("{:?}", removed.data);
    };
    assert!(folder.ends_with("Yee-haw ChatGPT ata"));
    assert_eq!(scenario.fake.secrets.values(), Vec::<String>::new());
    assert!(!scenario.command_exists("ata"));
}

#[test]
fn a_different_codex_home_is_refused() {
    let scenario = Scenario::ata_with_work_added();
    let mut elsewhere = scenario.locations().clone();
    elsewhere.codex_home = elsewhere.support_dir.join("other-codex");
    let other_shell = AccountManager::new(elsewhere, scenario.fake.system());
    assert!(matches!(
        other_shell.summaries(),
        Err(Error::Inconsistent(message)) if message.contains("CODEX_HOME")
    ));
}

#[test]
fn presence_is_known_from_the_app_or_from_codex() {
    let mut nothing = TestLocations::of(Service::ChatGpt);
    nothing.locations.desktop_program = None;
    let present = |locations: &Locations| {
        AccountManager::new(locations.clone(), FakeSystem::default().system()).is_service_present()
    };
    assert!(!present(&nothing.locations));
    fs::create_dir_all(&nothing.locations.codex_home).unwrap();
    assert!(present(&nothing.locations));
    assert!(present(&TestLocations::of(Service::ChatGpt).locations));
}

/// Both services on one computer: they share the folder of Yee-haw and nothing else.
#[test]
fn claude_and_chatgpt_accounts_do_not_know_each_other() {
    let scenario = Scenario::ata_with_work_added();
    let claude_locations = Locations {
        service: Service::Claude,
        desktop_data_dir: scenario.locations().support_dir.join("Claude"),
        ..scenario.locations().clone()
    };
    let claude_system = FakeSystem::default();
    let claude = AccountManager::new(claude_locations, claude_system.system());
    assert_eq!(claude.setup_state().unwrap(), SetupState::Fresh);

    claude.init(request("ata")).unwrap();
    claude.add(request("home")).unwrap();
    scenario.switch_to("work").unwrap();

    assert_eq!(claude.active_account().unwrap().name.as_str(), "ata");
    assert_eq!(claude_system.desktop.calls(), Vec::<&str>::new());
    let names = |manager: &AccountManager| -> Vec<String> {
        let summaries = manager.summaries().unwrap();
        summaries
            .iter()
            .map(|summary| summary.account.name.to_string())
            .collect()
    };
    assert_eq!(names(&claude), ["ata", "home"]);
    assert_eq!(names(&scenario.manager), ["ata", "work"]);
    assert!(scenario.command_exists("ata"));
    claude.remove("home").unwrap();
    assert_eq!(names(&scenario.manager), ["ata", "work"]);
    assert!(scenario.command_exists("work"));
}

#[test]
fn claude_switch_folders_are_none_of_chatgpts_business() {
    let scenario = Scenario::new();
    let legacy = scenario.locations().support_dir.join("Claude.account-ata");
    fs::create_dir(&legacy).unwrap();
    assert_eq!(scenario.manager.setup_state().unwrap(), SetupState::Fresh);
    scenario.manager.init(request("ata")).unwrap();
    assert_eq!(
        scenario.manager.doctor().unwrap().problems,
        Vec::<String>::new()
    );
}

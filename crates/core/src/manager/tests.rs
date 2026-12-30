//! Whole operations against a temporary folder and fake Keychain, Claude Desktop and processes.

use super::*;
use crate::{
    accounts::DisplayName,
    commands::command_file,
    test_support::{FakeRecycler, FakeSystem, TestLocations},
};
use serde_json::{Value, json};
use std::{cell::RefCell, fs};

const OWNER_FILE: &str = "owner.txt";
const MCP_CONFIG_FILE: &str = "claude_desktop_config.json";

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
        let test = TestLocations::new();
        let manager = AccountManager::new(test.locations.clone(), fake.system());
        Self {
            test,
            fake,
            manager,
        }
    }

    fn locations(&self) -> &Locations {
        &self.test.locations
    }

    /// Claude Desktop's data folder, marked with whose it is and an MCP list of its own.
    fn desktop_logged_in_as(&self, who: &str) {
        let folder = &self.locations().desktop_data_dir;
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(OWNER_FILE), who).unwrap();
        fs::write(
            folder.join(MCP_CONFIG_FILE),
            format!("{{\"of\":\"{who}\"}}"),
        )
        .unwrap();
    }

    fn desktop_owner(&self) -> Option<String> {
        fs::read_to_string(self.locations().desktop_data_dir.join(OWNER_FILE)).ok()
    }

    fn desktop_mcp_config(&self) -> Option<String> {
        fs::read_to_string(self.locations().desktop_data_dir.join(MCP_CONFIG_FILE)).ok()
    }

    fn code_logged_in_as(&self, email: &str) {
        let credentials = json!({
            "mcpOAuth": {"server": "shared"},
            "claudeAiOauth": {"accessToken": email},
        });
        self.fake.secrets.set(
            &self.locations().claude_code_credentials,
            &credentials.to_string(),
        );
        let settings = json!({"numStartups": 1, "oauthAccount": {"emailAddress": email}});
        fs::write(
            &self.locations().claude_code_config_file,
            settings.to_string(),
        )
        .unwrap();
    }

    fn credentials(&self) -> Value {
        self.fake
            .secrets
            .get(&self.locations().claude_code_credentials)
            .map_or(Value::Null, |text| serde_json::from_str(&text).unwrap())
    }

    fn code_login(&self) -> Option<String> {
        self.credentials()["claudeAiOauth"]["accessToken"]
            .as_str()
            .map(str::to_owned)
    }

    fn code_profile_email(&self) -> Option<String> {
        let text = fs::read_to_string(&self.locations().claude_code_config_file).ok()?;
        let settings: Value = serde_json::from_str(&text).unwrap();
        settings["oauthAccount"]["emailAddress"]
            .as_str()
            .map(str::to_owned)
    }

    fn stored_login(&self, account: &Account) -> Option<String> {
        let item = self.locations().stored_login_item(account.id);
        let text = self.fake.secrets.get(&item)?;
        let login: Value = serde_json::from_str(&text).unwrap();
        login["accessToken"].as_str().map(str::to_owned)
    }

    fn init(&self, name: &str) -> Account {
        self.manager.init(request(name)).unwrap().account
    }

    fn add(&self, name: &str) -> Account {
        self.manager.add(request(name)).unwrap().account
    }

    fn switch_to(&self, name: &str) -> Result<SwitchOutcome> {
        self.switch(Destination::Account(name.to_owned()), SessionPolicy::Refuse)
    }

    fn switch(&self, destination: Destination, policy: SessionPolicy) -> Result<SwitchOutcome> {
        self.manager.switch(&SwitchRequest {
            destination,
            running_sessions: policy,
        })
    }

    fn active_name(&self) -> String {
        Registry::load(&self.locations().registry_file())
            .unwrap()
            .unwrap()
            .active()
            .name
            .to_string()
    }

    fn command_exists(&self, command: &str) -> bool {
        command_file(&self.locations().bin_dir, command)
            .symlink_metadata()
            .is_ok()
    }

    /// The way claude-switch left things: `active` in use, the others in stored folders.
    fn legacy_setup(&self, active: Option<&str>, stored: &[&str]) {
        self.desktop_logged_in_as(active.unwrap_or("unknown"));
        if let Some(active) = active {
            fs::write(
                self.locations()
                    .desktop_data_dir
                    .join(".claude-switch-account"),
                format!("{active}\n"),
            )
            .unwrap();
        }
        for name in stored {
            let folder = self
                .locations()
                .support_dir
                .join(format!("Claude.account-{name}"));
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join(OWNER_FILE), name).unwrap();
        }
    }
}

fn request(name: &str) -> AccountRequest {
    AccountRequest::named(DisplayName::parse(name).unwrap())
}

/// Scripted answers that also record which questions were asked.
#[derive(Default)]
struct Answers {
    active_name: Option<&'static str>,
    owner: Option<&'static str>,
    allow_sessions: bool,
    asked: RefCell<Vec<String>>,
}

impl SetupQuestions for Answers {
    fn active_account_name(&self, stored_names: &[String]) -> Result<String> {
        self.asked
            .borrow_mut()
            .push(format!("active among {}", stored_names.join(",")));
        self.active_name
            .map(str::to_owned)
            .ok_or_else(|| Error::Inconsistent("unexpected question".to_owned()))
    }

    fn claude_code_owner(&self, question: &OwnerQuestion) -> Result<AccountId> {
        self.asked
            .borrow_mut()
            .push(format!("owner of {}", question.email));
        let owner = self
            .owner
            .ok_or_else(|| Error::Inconsistent("unexpected question".to_owned()))?;
        question
            .accounts
            .iter()
            .find(|account| account.name.matches(owner))
            .map(|account| account.id)
            .ok_or_else(|| Error::UnknownAccount(owner.to_owned()))
    }

    fn allow_running_sessions(&self, count: usize) -> Result<bool> {
        self.asked
            .borrow_mut()
            .push(format!("allow {count} sessions"));
        Ok(self.allow_sessions)
    }
}

mod setup {
    use super::*;

    #[test]
    fn init_names_the_current_account_and_creates_its_command() {
        let scenario = Scenario::new();
        scenario.init("ata");
        assert_eq!(scenario.active_name(), "ata");
        assert!(scenario.command_exists("ata"));
        assert_eq!(scenario.manager.setup_state().unwrap(), SetupState::Ready);
    }

    #[test]
    fn init_twice_is_refused() {
        let scenario = Scenario::new();
        scenario.init("ata");
        assert!(matches!(
            scenario.manager.init(request("ahmet")),
            Err(Error::AlreadyInitialized(Service::Claude))
        ));
    }

    #[test]
    fn init_is_refused_while_a_claude_switch_setup_waits() {
        let scenario = Scenario::new();
        scenario.legacy_setup(Some("ata"), &["ahmet"]);
        assert_eq!(
            scenario.manager.setup_state().unwrap(),
            SetupState::LegacyFound
        );
        assert!(matches!(
            scenario.manager.init(request("ata")),
            Err(Error::LegacySetupFound)
        ));
    }

    #[test]
    fn operations_before_setup_say_so() {
        let scenario = Scenario::new();
        assert!(matches!(
            scenario.manager.summaries(),
            Err(Error::NotInitialized(Service::Claude))
        ));
    }
}

mod switching {
    use super::*;

    #[test]
    fn a_login_too_large_to_store_stops_the_switch_before_claude_quits() {
        let scenario = ata_with_ahmet_added();
        scenario.fake.secrets.limit_size(10);

        assert!(scenario.switch_to("ahmet").is_err());

        assert_eq!(scenario.fake.desktop.calls(), Vec::<&str>::new());
        assert_eq!(scenario.active_name(), "ata");
        assert_eq!(scenario.desktop_owner().as_deref(), Some("ata"));
    }

    fn ata_with_ahmet_added() -> Scenario {
        let scenario = Scenario::new();
        scenario.desktop_logged_in_as("ata");
        scenario.code_logged_in_as("ata@example.com");
        scenario.init("ata");
        scenario.add("ahmet");
        scenario
    }

    #[test]
    fn new_account_starts_logged_out_with_a_copy_of_the_mcp_list() {
        let scenario = ata_with_ahmet_added();

        let outcome = scenario.switch_to("ahmet").unwrap();

        assert!(matches!(outcome, SwitchOutcome::Switched { .. }));
        assert_eq!(scenario.active_name(), "ahmet");
        assert_eq!(scenario.desktop_owner(), None);
        assert_eq!(
            scenario.desktop_mcp_config().as_deref(),
            Some("{\"of\":\"ata\"}")
        );
        assert_eq!(scenario.code_login(), None);
        assert_eq!(scenario.code_profile_email(), None);
        assert_eq!(scenario.fake.desktop.calls(), ["quit", "launch"]);
    }

    #[test]
    fn switching_away_saves_the_previous_account() {
        let scenario = ata_with_ahmet_added();
        let ata = scenario
            .manager
            .resolve(&Destination::Account("ata".to_owned()))
            .unwrap();

        scenario.switch_to("ahmet").unwrap();

        let stash = scenario.locations().desktop_stash(ata.id);
        assert_eq!(fs::read_to_string(stash.join(OWNER_FILE)).unwrap(), "ata");
        assert_eq!(
            scenario.stored_login(&ata).as_deref(),
            Some("ata@example.com")
        );
    }

    #[test]
    fn mcp_logins_stay_with_the_machine() {
        let scenario = ata_with_ahmet_added();
        scenario.switch_to("ahmet").unwrap();
        assert_eq!(scenario.credentials()["mcpOAuth"]["server"], "shared");
    }

    #[test]
    fn switching_back_and_forth_restores_each_account() {
        let scenario = ata_with_ahmet_added();
        scenario.switch_to("ahmet").unwrap();
        scenario.desktop_logged_in_as("ahmet");
        scenario.code_logged_in_as("ahmet@example.com");

        scenario.switch_to("ata").unwrap();
        assert_eq!(scenario.desktop_owner().as_deref(), Some("ata"));
        assert_eq!(scenario.code_login().as_deref(), Some("ata@example.com"));
        assert_eq!(
            scenario.code_profile_email().as_deref(),
            Some("ata@example.com")
        );

        scenario
            .switch(Destination::Previous, SessionPolicy::Refuse)
            .unwrap();
        assert_eq!(scenario.desktop_owner().as_deref(), Some("ahmet"));
        assert_eq!(scenario.code_login().as_deref(), Some("ahmet@example.com"));
        assert_eq!(
            scenario.desktop_mcp_config().as_deref(),
            Some("{\"of\":\"ahmet\"}")
        );
    }

    #[test]
    fn command_destination_switches_too() {
        let scenario = ata_with_ahmet_added();
        scenario
            .switch(
                Destination::Command("ahmet".to_owned()),
                SessionPolicy::Refuse,
            )
            .unwrap();
        assert_eq!(scenario.active_name(), "ahmet");
    }

    #[test]
    fn running_claude_code_sessions_need_permission() {
        let scenario = ata_with_ahmet_added();
        scenario.fake.processes.set_sessions(&[41, 42]);

        assert!(matches!(
            scenario.switch_to("ahmet"),
            Err(Error::SessionsRunning { count: 2, .. })
        ));
        assert_eq!(scenario.fake.desktop.calls(), Vec::<&str>::new());

        scenario
            .switch(
                Destination::Account("ahmet".to_owned()),
                SessionPolicy::Allow,
            )
            .unwrap();
        assert_eq!(scenario.active_name(), "ahmet");
    }

    #[test]
    fn switching_to_the_active_account_only_opens_claude() {
        let scenario = ata_with_ahmet_added();
        assert!(matches!(
            scenario.switch_to("ATA").unwrap(),
            SwitchOutcome::AlreadyActive { .. }
        ));
        assert_eq!(scenario.fake.desktop.calls(), ["launch"]);
    }

    #[test]
    fn previous_needs_an_earlier_switch() {
        let scenario = ata_with_ahmet_added();
        assert!(matches!(
            scenario.switch(Destination::Previous, SessionPolicy::Refuse),
            Err(Error::NoPreviousAccount)
        ));
    }

    #[test]
    fn failure_rolls_back_and_reopens_the_old_account() {
        let scenario = ata_with_ahmet_added();
        scenario
            .fake
            .secrets
            .fail_next_write_to("Claude Code-credentials");

        let outcome = scenario.switch_to("ahmet");

        assert!(
            matches!(outcome, Err(Error::RolledBack { .. })),
            "{outcome:?}"
        );
        assert_eq!(scenario.active_name(), "ata");
        assert_eq!(scenario.desktop_owner().as_deref(), Some("ata"));
        assert_eq!(scenario.code_login().as_deref(), Some("ata@example.com"));
        assert_eq!(scenario.fake.desktop.calls(), ["quit", "launch"]);
    }

    #[test]
    fn failed_undo_is_reported_and_the_rest_is_still_restored() {
        let scenario = ata_with_ahmet_added();
        scenario
            .fake
            .secrets
            .fail_writes_to("Claude Code-credentials");

        let outcome = scenario.switch_to("ahmet");

        assert!(
            matches!(outcome, Err(Error::RollbackFailed { .. })),
            "{outcome:?}"
        );
        assert_eq!(scenario.active_name(), "ata");
        assert_eq!(scenario.desktop_owner().as_deref(), Some("ata"));
        // Starting Claude now would create a data folder in the way of fixing things by hand.
        assert_eq!(scenario.fake.desktop.calls(), ["quit"]);
    }

    #[test]
    fn claude_desktop_not_starting_does_not_undo_a_finished_switch() {
        let scenario = ata_with_ahmet_added();
        scenario.fake.desktop.fail_launches();

        let outcome = scenario.switch_to("ahmet").unwrap();

        assert!(matches!(
            outcome,
            SwitchOutcome::Switched {
                desktop: DesktopStart::Failed(_),
                ..
            }
        ));
        assert_eq!(scenario.active_name(), "ahmet");
    }

    #[test]
    fn a_different_claude_code_storage_is_refused() {
        let scenario = ata_with_ahmet_added();
        let mut elsewhere = scenario.locations().clone();
        elsewhere.claude_code_credentials.service = "Claude Code-credentials-03abf0ee".to_owned();
        let other_shell = AccountManager::new(elsewhere, scenario.fake.system());

        let outcome = other_shell.switch(&SwitchRequest {
            destination: Destination::Account("ahmet".to_owned()),
            running_sessions: SessionPolicy::Refuse,
        });

        assert!(
            matches!(outcome, Err(Error::Inconsistent(_))),
            "{outcome:?}"
        );
        assert_eq!(scenario.fake.desktop.calls(), Vec::<&str>::new());
        assert_eq!(scenario.active_name(), "ata");
    }

    #[test]
    fn inconsistent_folders_stop_the_switch_before_claude_quits() {
        let scenario = ata_with_ahmet_added();
        let ata = scenario
            .manager
            .resolve(&Destination::Account("ata".to_owned()))
            .unwrap();
        fs::create_dir_all(scenario.locations().desktop_stash(ata.id)).unwrap();

        assert!(matches!(
            scenario.switch_to("ahmet"),
            Err(Error::Inconsistent(_))
        ));
        assert_eq!(scenario.fake.desktop.calls(), Vec::<&str>::new());
        assert_eq!(scenario.desktop_owner().as_deref(), Some("ata"));
    }

    #[test]
    fn summaries_show_each_accounts_claude_code_email() {
        let scenario = ata_with_ahmet_added();
        scenario.switch_to("ahmet").unwrap();
        scenario.code_logged_in_as("ahmet@example.com");

        let summaries = scenario.manager.summaries().unwrap();

        let ata = &summaries[0];
        assert!(!ata.active);
        assert_eq!(ata.signed_in_as.as_deref(), Some("ata@example.com"));
        assert!(ata.has_desktop_data);
        let ahmet = &summaries[1];
        assert!(ahmet.active);
        assert_eq!(ahmet.signed_in_as.as_deref(), Some("ahmet@example.com"));
    }
}

mod managing_accounts {
    use super::*;

    #[test]
    fn rename_moves_the_command() {
        let scenario = Scenario::new();
        scenario.init("ata");
        scenario.add("Side Project");

        let renamed = scenario
            .manager
            .rename("side project", request("Work"))
            .unwrap();

        assert_eq!(renamed.account.command.as_str(), "work");
        assert!(scenario.command_exists("work"));
        assert!(!scenario.command_exists("side-project"));
    }

    #[test]
    fn remove_trashes_stored_data_and_forgets_the_login() {
        let scenario = Scenario::new();
        scenario.desktop_logged_in_as("ata");
        scenario.code_logged_in_as("ata@example.com");
        let ata = scenario.init("ata");
        scenario.add("ahmet");
        scenario.switch_to("ahmet").unwrap();

        let removed = scenario.manager.remove("ata").unwrap();

        let RemovedData::Trashed(trashed) = removed.data else {
            panic!("{:?}", removed.data);
        };
        assert!(trashed.starts_with(&scenario.locations().trash_dir));
        assert_eq!(
            fs::read_to_string(trashed.join("desktop").join(OWNER_FILE)).unwrap(),
            "ata"
        );
        assert_eq!(scenario.stored_login(&ata), None);
        assert!(!scenario.command_exists("ata"));
    }

    /// Removes an account that has data, on a computer with a Recycle Bin.
    fn remove_with(recycler: FakeRecycler) -> (Scenario, RemovedData) {
        let scenario = Scenario::on(FakeSystem {
            recycler: Some(recycler),
            ..FakeSystem::default()
        });
        scenario.desktop_logged_in_as("ata");
        scenario.init("ata");
        scenario.add("ahmet");
        scenario.switch_to("ahmet").unwrap();
        let removed = scenario.manager.remove("ata").unwrap();
        assert_eq!(scenario.manager.summaries().unwrap().len(), 1);
        (scenario, removed.data)
    }

    #[test]
    fn removed_data_moves_on_to_the_recycle_bin() {
        let (scenario, data) = remove_with(FakeRecycler::Takes);
        assert_eq!(data, RemovedData::Recycled);
        let left = fs::read_dir(&scenario.locations().trash_dir).unwrap();
        assert_eq!(left.count(), 0);
    }

    #[test]
    fn removed_data_is_kept_when_the_recycle_bin_refuses_it() {
        let (_scenario, data) = remove_with(FakeRecycler::Refuses);
        let RemovedData::Kept { folder, reason } = data else {
            panic!("{data:?}");
        };
        assert_eq!(
            fs::read_to_string(folder.join("desktop").join(OWNER_FILE)).unwrap(),
            "ata"
        );
        assert!(reason.contains("full"));
    }

    #[test]
    fn edit_renames_and_changes_the_look_together() {
        let scenario = Scenario::new();
        scenario.init("ata");
        let look = crate::accounts::Avatar::nth(9);

        let change = scenario
            .manager
            .edit(
                "ata",
                AccountEdit {
                    request: request("Ata Bey"),
                    avatar: look,
                },
            )
            .unwrap();

        assert_eq!(change.account.name.as_str(), "Ata Bey");
        assert_eq!(change.account.avatar, look);
        assert!(scenario.command_exists("ata-bey"));
        assert!(!scenario.command_exists("ata"));
    }

    #[test]
    fn editing_only_the_look_keeps_a_chosen_command() {
        let scenario = Scenario::new();
        scenario
            .manager
            .init(AccountRequest {
                name: DisplayName::parse("ata").unwrap(),
                command: Some(crate::accounts::CommandName::parse("boss").unwrap()),
            })
            .unwrap();
        let look = crate::accounts::Avatar::nth(4);

        let change = scenario
            .manager
            .edit(
                "ata",
                AccountEdit {
                    request: request("ata"),
                    avatar: look,
                },
            )
            .unwrap();

        assert_eq!(change.account.command.as_str(), "boss");
        assert_eq!(change.account.avatar, look);
    }

    #[test]
    fn a_failed_edit_changes_nothing() {
        let scenario = Scenario::new();
        scenario.init("ata");
        scenario.add("ahmet");
        let before = scenario.manager.summaries().unwrap()[0].account.clone();

        let outcome = scenario.manager.edit(
            "ata",
            AccountEdit {
                request: request("AHMET"),
                avatar: crate::accounts::Avatar::nth(9),
            },
        );

        assert!(matches!(outcome, Err(Error::DuplicateName(_))));
        assert_eq!(scenario.manager.summaries().unwrap()[0].account, before);
    }

    #[test]
    fn the_active_account_cannot_be_removed() {
        let scenario = Scenario::new();
        scenario.init("ata");
        assert!(matches!(
            scenario.manager.remove("ata"),
            Err(Error::AccountIsActive(_))
        ));
        assert!(scenario.command_exists("ata"));
    }

    #[test]
    fn doctor_recreates_a_deleted_command() {
        let scenario = Scenario::new();
        scenario.init("ata");
        fs::remove_file(command_file(&scenario.locations().bin_dir, "ata")).unwrap();

        let report = scenario.manager.doctor().unwrap();

        assert_eq!(report.problems, Vec::<String>::new());
        assert!(scenario.command_exists("ata"));
    }

    #[test]
    fn doctor_notices_claude_switch_folders_coming_back() {
        let scenario = Scenario::new();
        scenario.init("ata");
        fs::create_dir(scenario.locations().support_dir.join("Claude.account-ata")).unwrap();

        let report = scenario.manager.doctor().unwrap();

        assert_eq!(report.problems.len(), 1);
        assert!(report.problems[0].contains("claude-switch"));
    }
}

mod import {
    use super::*;

    #[test]
    fn takes_over_folders_without_logging_in_again() {
        let scenario = Scenario::new();
        scenario.legacy_setup(Some("ata"), &["ahmet"]);

        let report = scenario.manager.import(&Answers::default()).unwrap();

        assert_eq!(report.active.name.as_str(), "ata");
        let ahmet = &report.accounts[1];
        let stash = scenario.locations().desktop_stash(ahmet.id);
        assert_eq!(fs::read_to_string(stash.join(OWNER_FILE)).unwrap(), "ahmet");
        assert!(
            !scenario
                .locations()
                .support_dir
                .join("Claude.account-ahmet")
                .exists()
        );
        assert!(scenario.command_exists("ata") && scenario.command_exists("ahmet"));

        scenario.switch_to("ahmet").unwrap();
        assert_eq!(scenario.desktop_owner().as_deref(), Some("ahmet"));
    }

    #[test]
    fn asks_who_the_claude_code_login_belongs_to_and_moves_it() {
        let scenario = Scenario::new();
        scenario.legacy_setup(Some("ata"), &["ahmet"]);
        scenario.code_logged_in_as("ahmet@example.com");
        let answers = Answers {
            owner: Some("ahmet"),
            ..Answers::default()
        };

        let report = scenario.manager.import(&answers).unwrap();

        assert_eq!(*answers.asked.borrow(), ["owner of ahmet@example.com"]);
        let ahmet = report.claude_code_owner.unwrap();
        assert_eq!(
            scenario.stored_login(&ahmet).as_deref(),
            Some("ahmet@example.com")
        );
        assert_eq!(scenario.code_login(), None);
        assert_eq!(scenario.credentials()["mcpOAuth"]["server"], "shared");

        scenario.switch_to("ahmet").unwrap();
        assert_eq!(scenario.code_login().as_deref(), Some("ahmet@example.com"));
        assert_eq!(
            scenario.code_profile_email().as_deref(),
            Some("ahmet@example.com")
        );
    }

    #[test]
    fn moving_the_claude_code_login_needs_permission_while_sessions_run() {
        let scenario = Scenario::new();
        scenario.legacy_setup(Some("ata"), &["ahmet"]);
        scenario.code_logged_in_as("ahmet@example.com");
        scenario.fake.processes.set_sessions(&[7]);
        let refusing = Answers {
            owner: Some("ahmet"),
            ..Answers::default()
        };

        assert!(matches!(
            scenario.manager.import(&refusing),
            Err(Error::SessionsRunning { count: 1, .. })
        ));
        assert!(
            scenario
                .locations()
                .support_dir
                .join("Claude.account-ahmet")
                .exists()
        );

        let allowing = Answers {
            owner: Some("ahmet"),
            allow_sessions: true,
            ..Answers::default()
        };
        scenario.manager.import(&allowing).unwrap();
        assert_eq!(scenario.code_login(), None);
    }

    #[test]
    fn claude_code_login_of_the_active_account_stays_put() {
        let scenario = Scenario::new();
        scenario.legacy_setup(Some("ata"), &["ahmet"]);
        scenario.code_logged_in_as("ata@example.com");
        let answers = Answers {
            owner: Some("ata"),
            ..Answers::default()
        };

        scenario.manager.import(&answers).unwrap();

        assert_eq!(scenario.code_login().as_deref(), Some("ata@example.com"));
    }

    #[test]
    fn asks_for_the_active_name_when_the_marker_is_missing() {
        let scenario = Scenario::new();
        scenario.legacy_setup(None, &["ahmet"]);
        let answers = Answers {
            active_name: Some("ata"),
            ..Answers::default()
        };

        let report = scenario.manager.import(&answers).unwrap();

        assert_eq!(*answers.asked.borrow(), ["active among ahmet"]);
        assert_eq!(report.active.name.as_str(), "ata");
    }

    #[test]
    fn marker_naming_a_stored_account_changes_nothing() {
        let scenario = Scenario::new();
        scenario.legacy_setup(Some("ahmet"), &["ahmet"]);

        assert!(matches!(
            scenario.manager.import(&Answers::default()),
            Err(Error::Inconsistent(_))
        ));
        assert!(
            scenario
                .locations()
                .support_dir
                .join("Claude.account-ahmet")
                .exists()
        );
        assert_eq!(
            scenario.manager.setup_state().unwrap(),
            SetupState::LegacyFound
        );
    }

    #[test]
    fn failed_import_puts_the_folders_back() {
        let scenario = Scenario::new();
        scenario.legacy_setup(Some("ata"), &["ahmet"]);
        scenario.code_logged_in_as("ahmet@example.com");
        scenario
            .fake
            .secrets
            .fail_writes_to("Claude Code-credentials");
        let answers = Answers {
            owner: Some("ahmet"),
            ..Answers::default()
        };

        assert!(scenario.manager.import(&answers).is_err());
        assert!(
            scenario
                .locations()
                .support_dir
                .join("Claude.account-ahmet")
                .exists()
        );
        assert_eq!(
            scenario.manager.setup_state().unwrap(),
            SetupState::LegacyFound
        );
    }

    #[test]
    fn import_runs_only_once() {
        let scenario = Scenario::new();
        scenario.legacy_setup(Some("ata"), &["ahmet"]);
        scenario.manager.import(&Answers::default()).unwrap();
        assert!(matches!(
            scenario.manager.import(&Answers::default()),
            Err(Error::AlreadyInitialized(Service::Claude))
        ));
    }
}

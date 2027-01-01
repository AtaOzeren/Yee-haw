//! Listing chats and sending them to another account, in a temporary folder with fakes.

use super::*;
use crate::{
    accounts::DisplayName,
    chats::{Message, Speaker},
    platform::CodexThread,
    test_support::{FakeCodex, FakeSystem, TestLocations},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

const CHAT: &str = "5cf255c5-b3e4-4c0f-b9e2-61464d45338c";
const OTHER_CHAT: &str = "b54719f9-672b-4ba0-bfef-07cd823300bb";
const ATA: Profile = Profile {
    account: "3d391eaa-a9fa-462b-b679-130bd7d6edab",
    organization: "3ae281ca-3329-4aab-9179-e7098cf9b581",
};
const AHMET: Profile = Profile {
    account: "60ed1ad4-6366-4d74-a704-8ae7860e2ceb",
    organization: "4bd2b93f-994c-48a9-a05e-e2993053d015",
};

/// Who is logged in to Claude Desktop.
#[derive(Clone, Copy)]
struct Profile {
    account: &'static str,
    organization: &'static str,
}

/// Ata is in use, Ahmet is not; both have logged in to Claude Desktop.
struct Town {
    test: TestLocations,
    fake: FakeSystem,
    manager: AccountManager,
    ahmet: Account,
}

impl Town {
    fn new() -> Self {
        Self::with(FakeSystem::default())
    }

    fn with(fake: FakeSystem) -> Self {
        let test = TestLocations::new();
        let manager = AccountManager::new(test.locations.clone(), fake.system());
        manager.init(request("Ata")).unwrap();
        let ahmet = manager.add(request("Ahmet")).unwrap().account;
        let town = Self {
            test,
            fake,
            manager,
            ahmet,
        };
        town.sign_in(&town.atas_desktop(), ATA);
        town.sign_in(&town.ahmets_desktop(), AHMET);
        town
    }

    fn atas_desktop(&self) -> PathBuf {
        self.test.locations.desktop_data_dir.clone()
    }

    fn ahmets_desktop(&self) -> PathBuf {
        self.test.locations.desktop_stash(self.ahmet.id)
    }

    #[allow(clippy::unused_self)] // Reads better next to the other steps.
    fn sign_in(&self, desktop: &Path, profile: Profile) {
        let settings = json!({
            "lastKnownAccountUuid": profile.account,
            "lastActiveOrgUuid": profile.organization,
        });
        write(&desktop.join("config.json"), &settings.to_string());
    }

    fn write_transcript(&self, id: &str, lines: &[Value]) -> PathBuf {
        let folder = self.test.locations.claude_code_projects_dir.join("-work");
        let file = folder.join(format!("{id}.jsonl"));
        let lines: Vec<String> = lines.iter().map(ToString::to_string).collect();
        write(&file, &lines.join("\n"));
        file
    }

    fn chats(&self) -> Vec<Chat> {
        self.manager.chats().unwrap()
    }

    fn titles(&self) -> Vec<String> {
        self.chats().into_iter().map(|chat| chat.title).collect()
    }

    fn send(&self, chat: &str, to: &str) -> Result<SwitchOutcome> {
        self.manager.send_chat(&ChatDelivery {
            chat: chat_of(chat),
            ride: SwitchRequest {
                destination: Destination::Account(to.to_owned()),
                running_sessions: SessionPolicy::Refuse,
            },
        })
    }

    /// Nothing was quit, started or switched.
    fn assert_untouched(&self) {
        assert_eq!(self.fake.desktop.calls(), [""; 0]);
        assert_eq!(self.manager.active_account().unwrap().name.as_str(), "Ata");
    }
}

fn chat_of(id: &str) -> Chat {
    Chat {
        id: id.parse().unwrap(),
        home: Service::Claude,
        title: "Login".to_owned(),
        folder: Some(PathBuf::from("/work")),
        last_active: SystemTime::UNIX_EPOCH,
        listed_by: Vec::new(),
    }
}

fn request(name: &str) -> AccountRequest {
    AccountRequest::named(DisplayName::parse(name).unwrap())
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn list_folder(desktop: &Path, profile: Profile) -> PathBuf {
    desktop
        .join("claude-code-sessions")
        .join(profile.account)
        .join(profile.organization)
}

/// A chat as Claude Desktop records it; the record's own name differs from the chat's id.
fn record(id: &str, title: &str, minute: u64) -> Value {
    json!({
        "sessionId": "local_fba01ecd-1d0c-4ded-a1fd-65297383030d",
        "cliSessionId": id,
        "title": title,
        "cwd": "/work/yee-haw",
        "lastActivityAt": minute * 60_000,
        "isArchived": false,
    })
}

fn add_record(folder: &Path, record: &Value) {
    let id = record["cliSessionId"].as_str().unwrap_or("odd");
    write(
        &folder.join(format!("local_{id}.json")),
        &record.to_string(),
    );
}

fn names(chat: &Chat) -> Vec<&str> {
    chat.listed_by
        .iter()
        .map(|account| account.name.as_str())
        .collect()
}

#[test]
fn chats_of_every_account_are_listed_newest_first() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    town.write_transcript(OTHER_CHAT, &[]);
    add_record(
        &list_folder(&town.atas_desktop(), ATA),
        &record(CHAT, "Login", 1),
    );
    add_record(
        &list_folder(&town.ahmets_desktop(), AHMET),
        &record(OTHER_CHAT, "Tray", 2),
    );

    let chats = town.chats();
    let listed: Vec<_> = chats
        .iter()
        .map(|chat| (chat.title.as_str(), names(chat)))
        .collect();
    assert_eq!(listed, [("Tray", vec!["Ahmet"]), ("Login", vec!["Ata"])]);
    assert_eq!(chats[0].folder.as_deref(), Some(Path::new("/work/yee-haw")));
}

#[test]
fn a_chat_both_accounts_have_is_one_chat_as_it_was_used_last() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    add_record(
        &list_folder(&town.atas_desktop(), ATA),
        &record(CHAT, "Old name", 1),
    );
    add_record(
        &list_folder(&town.ahmets_desktop(), AHMET),
        &record(CHAT, "New name", 2),
    );

    let chats = town.chats();
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].title, "New name");
    assert_eq!(names(&chats[0]), ["Ata", "Ahmet"]);
}

#[test]
fn a_chat_of_the_terminal_is_listed_by_nobody() {
    let town = Town::new();
    town.write_transcript(
        CHAT,
        &[
            json!({"type": "user", "cwd": "/work/app"}),
            json!({"type": "last-prompt", "lastPrompt": "fix the login"}),
        ],
    );
    town.write_transcript(OTHER_CHAT, &[]);

    let chats = town.chats();
    let chat = chats.iter().find(|chat| chat.id.to_string() == CHAT);
    let chat = chat.unwrap();
    assert_eq!(chat.title, "fix the login");
    assert_eq!(chat.folder.as_deref(), Some(Path::new("/work/app")));
    assert_eq!(names(chat), [""; 0]);
    assert!(chat.last_active > SystemTime::UNIX_EPOCH);
    assert!(chats.iter().any(|chat| chat.title == "Untitled chat"));
}

#[test]
fn a_record_without_a_transcript_is_no_chat() {
    let town = Town::new();
    add_record(
        &list_folder(&town.atas_desktop(), ATA),
        &record(CHAT, "Gone", 1),
    );
    assert_eq!(town.titles(), [""; 0]);
}

#[test]
fn other_files_next_to_transcripts_are_left_alone() {
    let town = Town::new();
    let transcript = town.write_transcript(CHAT, &[]);
    let folder = transcript.parent().unwrap();
    write(&folder.join("notes.jsonl"), "{}");
    write(&folder.join(format!("{OTHER_CHAT}.txt")), "");
    write(&folder.join(OTHER_CHAT).join("subagents/agent.jsonl"), "{}");
    write(&folder.parent().unwrap().join("stray.jsonl"), "{}");
    assert_eq!(town.chats().len(), 1);
}

#[test]
fn a_deleted_chat_is_gone_even_while_its_transcript_is_not() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    let atas_list = list_folder(&town.atas_desktop(), ATA);
    write(&atas_list.join(format!("deleted_{CHAT}")), "1790839643000");
    assert_eq!(town.titles(), [""; 0]);

    // An old copy of a list, which the account in that folder no longer shows, revives nothing.
    let old_list = list_folder(&town.ahmets_desktop(), ATA);
    add_record(&old_list, &record(CHAT, "Login", 1));
    assert_eq!(town.titles(), [""; 0]);

    // Another account that still has the chat does.
    let ahmets_list = list_folder(&town.ahmets_desktop(), AHMET);
    add_record(&ahmets_list, &record(CHAT, "Login", 1));
    assert_eq!(names(&town.chats()[0]), ["Ahmet"]);
}

#[test]
fn earlier_versions_of_a_chat_are_left_out() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    town.write_transcript(OTHER_CHAT, &[]);
    let mut rewound = record(CHAT, "Login", 1);
    rewound["priorCliSessionIds"] = json!([OTHER_CHAT]);
    add_record(&list_folder(&town.atas_desktop(), ATA), &rewound);
    assert_eq!(town.titles(), ["Login"]);
}

#[test]
fn an_odd_record_hides_neither_its_chat_nor_the_others() {
    let town = Town::new();
    let named = json!({"type": "custom-title", "customTitle": "From the transcript"});
    town.write_transcript(CHAT, &[named]);
    town.write_transcript(OTHER_CHAT, &[]);
    let list = list_folder(&town.atas_desktop(), ATA);
    write(&list.join(format!("local_{CHAT}.json")), "{\"cliSess");
    add_record(&list, &record(OTHER_CHAT, "Tray", 1));
    assert_eq!(town.titles(), ["From the transcript", "Tray"]);
}

#[test]
fn a_sent_chat_opens_with_the_other_account() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);

    let outcome = town.send(CHAT, "ahmet").unwrap();

    assert!(matches!(
        outcome,
        SwitchOutcome::Switched { to, desktop: DesktopStart::Started, .. } if to.id == town.ahmet.id
    ));
    assert_eq!(town.fake.desktop.calls(), ["quit", "open link"]);
    assert_eq!(
        town.fake.desktop.links(),
        [format!("claude://resume?session={CHAT}")]
    );
    assert_eq!(town.manager.active_account().unwrap(), town.ahmet);
}

#[test]
fn sending_to_the_account_in_use_only_opens_the_chat() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    town.fake.processes.set_sessions(&[7]);

    let outcome = town.send(CHAT, "ata").unwrap();

    assert!(matches!(outcome, SwitchOutcome::AlreadyActive { .. }));
    assert_eq!(town.fake.desktop.calls(), ["open link"]);
}

#[test]
fn sending_changes_neither_transcripts_nor_lists() {
    let town = Town::new();
    let transcript = town.write_transcript(CHAT, &[json!({"type": "user"})]);
    let list = list_folder(&town.atas_desktop(), ATA);
    add_record(&list, &record(CHAT, "Login", 1));
    let before = fs::read(&transcript).unwrap();

    town.send(CHAT, "ahmet").unwrap();

    assert_eq!(fs::read(&transcript).unwrap(), before);
    assert_eq!(names(&town.chats()[0]), ["Ata"]);
}

#[test]
fn a_chat_that_is_not_there_changes_nothing() {
    let town = Town::new();
    let error = town.send(CHAT, "ahmet").unwrap_err();
    assert!(matches!(error, Error::UnknownChat(id) if id == CHAT));
    town.assert_untouched();
}

#[test]
fn an_account_that_never_logged_in_gets_no_chat() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    town.manager.add(request("New")).unwrap();
    let error = town.send(CHAT, "new").unwrap_err();
    assert!(matches!(error, Error::NotSignedIn { account, .. } if account == "New"));
    town.assert_untouched();
}

#[test]
fn an_unknown_account_gets_no_chat() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    let error = town.send(CHAT, "nobody").unwrap_err();
    assert!(matches!(error, Error::UnknownAccount(_)));
    town.assert_untouched();
}

#[test]
fn running_sessions_stop_a_delivery_like_a_switch() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    town.fake.processes.set_sessions(&[7, 8]);
    let error = town.send(CHAT, "ahmet").unwrap_err();
    assert!(matches!(error, Error::SessionsRunning { count: 2, .. }));
    town.assert_untouched();
}

#[test]
fn a_system_without_links_is_told_before_anything_changes() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    town.fake.desktop.refuse_links();
    let error = town.send(CHAT, "ahmet").unwrap_err();
    assert!(matches!(error, Error::ChatLinksNotSupported));
    town.assert_untouched();
}

#[test]
fn without_claude_desktop_there_is_nowhere_to_open_a_chat() {
    let test = TestLocations::new();
    let fake = FakeSystem {
        without_desktop: true,
        ..FakeSystem::default()
    };
    let manager = AccountManager::new(test.locations.clone(), fake.system());
    manager.init(request("Ata")).unwrap();
    let error = manager
        .send_chat(&ChatDelivery {
            chat: chat_of(CHAT),
            ride: SwitchRequest {
                destination: Destination::Account("Ata".to_owned()),
                running_sessions: SessionPolicy::Refuse,
            },
        })
        .unwrap_err();
    assert!(matches!(error, Error::DesktopNotInstalled(Service::Claude)));
}

/// The switch itself went well, so it stays; the chat can be opened by sending it again.
#[test]
fn a_link_that_does_not_open_is_reported_after_the_switch() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    town.fake.desktop.fail_launches();
    let outcome = town.send(CHAT, "ahmet").unwrap();
    assert!(matches!(
        outcome,
        SwitchOutcome::Switched {
            desktop: DesktopStart::Failed(_),
            ..
        }
    ));
    assert_eq!(town.manager.active_account().unwrap(), town.ahmet);
}

/// The account that stays in use opens as it was: the chat was meant for the other one.
#[test]
fn a_switch_that_was_rolled_back_opens_no_chat() {
    let town = Town::new();
    town.write_transcript(CHAT, &[]);
    let item = town.test.locations.claude_code_credentials.clone();
    let login = |owner: &str| json!({"claudeAiOauth": {"accessToken": owner}}).to_string();
    town.fake.secrets.set(&item, &login("ata"));
    town.fake.secrets.set(
        &town.test.locations.stored_login_item(town.ahmet.id),
        &json!({"accessToken": "ahmet"}).to_string(),
    );
    town.fake.secrets.fail_next_write_to(&item.service);

    let error = town.send(CHAT, "ahmet").unwrap_err();

    assert!(matches!(error, Error::RolledBack { .. }));
    assert_eq!(town.fake.desktop.calls(), ["quit", "launch"]);
    assert_eq!(town.manager.active_account().unwrap().name.as_str(), "Ata");
}

/// Deliveries of Claude Code chats to ChatGPT accounts: Ata is in use, Ahmet is not.
mod to_chatgpt {
    use super::*;
    use crate::codex::login_of;

    const THREAD: &str = "01a2d08a-5632-74d3-9072-8512f7699a78";

    struct Saloon {
        test: TestLocations,
        fake: FakeSystem,
        codex: FakeCodex,
        manager: AccountManager,
        transcript: PathBuf,
    }

    impl Saloon {
        fn new() -> Self {
            Self::with(FakeCodex::taking_chats_as(THREAD.parse().unwrap()))
        }

        fn with(codex: FakeCodex) -> Self {
            let test = TestLocations::of(Service::ChatGpt);
            let fake = FakeSystem {
                codex: Some(codex.clone()),
                ..FakeSystem::default()
            };
            let manager = AccountManager::new(test.locations.clone(), fake.system());
            let transcript = test
                .locations
                .claude_code_projects_dir
                .join(format!("-work/{CHAT}.jsonl"));
            write(&transcript, "{}");
            let saloon = Self {
                test,
                fake,
                codex,
                manager,
                transcript,
            };
            saloon.log_in("ahmet@example.com");
            saloon.manager.init(request("Ahmet")).unwrap();
            saloon.manager.add(request("Ata")).unwrap();
            saloon.switch_to("Ata");
            saloon.log_in("ata@example.com");
            saloon
        }

        fn log_in(&self, email: &str) {
            let file = self.test.locations.codex_home.join("auth.json");
            write(&file, &login_of(email));
        }

        fn ride(name: &str) -> SwitchRequest {
            SwitchRequest {
                destination: Destination::Account(name.to_owned()),
                running_sessions: SessionPolicy::Refuse,
            }
        }

        fn switch_to(&self, name: &str) {
            self.manager.switch(&Self::ride(name)).unwrap();
        }

        fn send(&self, chat: Chat, to: &str) -> Result<SwitchOutcome> {
            self.manager.send_chat(&ChatDelivery {
                chat,
                ride: Self::ride(to),
            })
        }

        /// What the desktop app was asked since the accounts were set up.
        fn new_calls(&self) -> Vec<&'static str> {
            const SET_UP: usize = 2;
            self.fake.desktop.calls().split_off(SET_UP)
        }

        fn assert_untouched(&self) {
            assert_eq!(self.new_calls(), [""; 0]);
            assert_eq!(self.manager.active_account().unwrap().name.as_str(), "Ata");
        }
    }

    #[test]
    fn a_chat_is_imported_and_its_thread_opened() {
        let saloon = Saloon::new();
        saloon.send(chat_of(CHAT), "ahmet").unwrap();
        assert_eq!(
            saloon.codex.imported(),
            [(
                saloon.transcript.clone(),
                PathBuf::from("/work"),
                "Login".to_owned()
            )]
        );
        assert_eq!(saloon.new_calls(), ["quit", "open link"]);
        assert_eq!(
            saloon.fake.desktop.links(),
            [format!("codex://threads/{THREAD}")]
        );
        assert_eq!(
            saloon.manager.active_account().unwrap().name.as_str(),
            "Ahmet"
        );
    }

    #[test]
    fn the_account_in_use_gets_the_chat_without_a_restart() {
        let saloon = Saloon::new();
        saloon.send(chat_of(CHAT), "ata").unwrap();
        assert_eq!(saloon.codex.imported().len(), 1);
        assert_eq!(saloon.new_calls(), ["open link"]);
    }

    #[test]
    fn a_chat_codex_does_not_take_switches_nothing() {
        for to in ["ahmet", "ata"] {
            let saloon = Saloon::with(FakeCodex::default());
            let error = saloon.send(chat_of(CHAT), to).unwrap_err();
            assert!(matches!(error, Error::ChatNotTaken(_)));
            saloon.assert_untouched();
        }
    }

    #[test]
    fn nothing_is_imported_while_sessions_stop_the_switch() {
        let saloon = Saloon::new();
        saloon.fake.processes.set_sessions(&[7]);
        let error = saloon.send(chat_of(CHAT), "ahmet").unwrap_err();
        assert!(matches!(error, Error::SessionsRunning { count: 1, .. }));
        assert_eq!(saloon.codex.imported(), []);
        saloon.assert_untouched();
    }

    #[test]
    fn an_account_without_a_login_gets_no_chat() {
        let saloon = Saloon::new();
        saloon.manager.add(request("New")).unwrap();
        let error = saloon.send(chat_of(CHAT), "new").unwrap_err();
        assert!(error.to_string().contains("not logged in to ChatGPT"));
        assert_eq!(saloon.codex.imported(), []);
        saloon.assert_untouched();
    }

    #[test]
    fn a_chat_needs_a_folder_and_a_transcript() {
        let saloon = Saloon::new();
        let mut homeless = chat_of(CHAT);
        homeless.folder = None;
        let error = saloon.send(homeless, "ahmet").unwrap_err();
        assert!(matches!(error, Error::ChatWithoutFolder(_)));
        let error = saloon.send(chat_of(OTHER_CHAT), "ahmet").unwrap_err();
        assert!(matches!(error, Error::UnknownChat(_)));
        saloon.assert_untouched();
    }

    #[test]
    fn without_codex_in_the_app_nothing_is_sent() {
        let saloon = Saloon::new();
        let fake = FakeSystem::default();
        let manager = AccountManager::new(saloon.test.locations.clone(), fake.system());
        let to = Destination::Account("ahmet".to_owned());
        let error = manager.check_can_send(&chat_of(CHAT), &to).unwrap_err();
        assert!(matches!(error, Error::CodexNotFound));
    }

    #[test]
    fn chats_of_codex_are_listed_for_every_account() {
        let thread = |id: &str, title: &str, second| CodexThread {
            id: id.parse().unwrap(),
            title: title.to_owned(),
            folder: PathBuf::from("/work"),
            last_active: SystemTime::UNIX_EPOCH + Duration::from_secs(second),
        };
        let saloon = Saloon::with(FakeCodex::listing(vec![
            thread(CHAT, " ", 1),
            thread(THREAD, "two\nlines", 2),
        ]));
        let chats = saloon.manager.chats().unwrap();
        let titles: Vec<_> = chats.iter().map(|chat| chat.title.as_str()).collect();
        assert_eq!(titles, ["two lines", "Untitled chat"]);
        assert!(chats.iter().all(|chat| chat.home == Service::ChatGpt));
        assert_eq!(names(&chats[0]), ["Ahmet", "Ata"]);
    }

    fn codex_chat() -> Chat {
        Chat {
            home: Service::ChatGpt,
            folder: None,
            ..chat_of(THREAD)
        }
    }

    #[test]
    fn a_chat_of_codex_only_opens_with_the_other_account() {
        let saloon = Saloon::with(FakeCodex::listing(vec![CodexThread {
            id: THREAD.parse().unwrap(),
            title: "Login".to_owned(),
            folder: PathBuf::from("/work"),
            last_active: SystemTime::UNIX_EPOCH,
        }]));
        saloon.send(codex_chat(), "ahmet").unwrap();
        assert_eq!(saloon.codex.imported(), []);
        assert_eq!(saloon.new_calls(), ["quit", "open link"]);
        assert_eq!(
            saloon.fake.desktop.links(),
            [format!("codex://threads/{THREAD}")]
        );
        assert_eq!(
            saloon.manager.active_account().unwrap().name.as_str(),
            "Ahmet"
        );
    }

    #[test]
    fn a_chat_codex_no_longer_has_switches_nothing() {
        let saloon = Saloon::new();
        let error = saloon.send(codex_chat(), "ahmet").unwrap_err();
        assert!(matches!(error, Error::UnknownChat(_)));
        saloon.assert_untouched();
    }
}

/// Deliveries of Codex chats to Claude accounts: Ata is in use, Ahmet is not.
mod from_codex {
    use super::*;

    fn town_hearing(words: &[&str]) -> Town {
        let messages = words.iter().map(|text| Message {
            speaker: Speaker::User,
            text: (*text).to_owned(),
            summary: None,
            time: SystemTime::UNIX_EPOCH,
        });
        Town::with(FakeSystem {
            codex: Some(FakeCodex::saying(messages.collect())),
            ..FakeSystem::default()
        })
    }

    fn send(town: &Town, folder: &Path, to: &str) -> Result<SwitchOutcome> {
        town.manager.send_chat(&ChatDelivery {
            chat: Chat {
                home: Service::ChatGpt,
                folder: Some(folder.to_owned()),
                ..chat_of(CHAT)
            },
            ride: SwitchRequest {
                destination: Destination::Account(to.to_owned()),
                running_sessions: SessionPolicy::Refuse,
            },
        })
    }

    #[test]
    fn a_chat_becomes_a_new_chat_of_claude_code() {
        let town = town_hearing(&["fix the login"]);
        let folder = tempfile::tempdir().unwrap();
        send(&town, folder.path(), "ahmet").unwrap();

        let chats = town.chats();
        assert_eq!(town.titles(), ["Login"]);
        assert_eq!(chats[0].folder.as_deref(), Some(folder.path()));
        assert_ne!(chats[0].id.to_string(), CHAT);
        assert_eq!(town.fake.desktop.calls(), ["quit", "open link"]);
        assert_eq!(
            town.fake.desktop.links(),
            [format!("claude://resume?session={}", chats[0].id)]
        );
    }

    #[test]
    fn a_switch_that_was_rolled_back_leaves_no_copy() {
        let town = town_hearing(&["fix the login"]);
        let item = town.test.locations.claude_code_credentials.clone();
        let login = json!({"claudeAiOauth": {"accessToken": "ata"}});
        town.fake.secrets.set(&item, &login.to_string());
        town.fake.secrets.fail_next_write_to(&item.service);
        town.fake.secrets.set(
            &town.test.locations.stored_login_item(town.ahmet.id),
            &json!({"accessToken": "ahmet"}).to_string(),
        );
        let folder = tempfile::tempdir().unwrap();
        let error = send(&town, folder.path(), "ahmet").unwrap_err();
        assert!(matches!(error, Error::RolledBack { .. }));
        assert_eq!(town.titles(), [""; 0]);
    }

    #[test]
    fn nothing_is_sent_of_an_empty_chat_or_to_a_folder_that_is_gone() {
        let folder = tempfile::tempdir().unwrap();
        let town = town_hearing(&[]);
        let error = send(&town, folder.path(), "ahmet").unwrap_err();
        assert!(matches!(error, Error::EmptyChat(_)));
        town.assert_untouched();

        let town = town_hearing(&["fix the login"]);
        let error = send(&town, &folder.path().join("gone"), "ahmet").unwrap_err();
        assert!(matches!(error, Error::ChatFolderGone(_)));
        town.assert_untouched();
        assert_eq!(town.titles(), [""; 0]);
    }
}

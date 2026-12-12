use super::{
    avatar::Avatar,
    name::{CommandName, DisplayName},
};
use crate::{Error, Result, fs_util};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt, path::Path};
use uuid::Uuid;

/// Stable identity of an account; folders and Keychain items are named after it, never after
/// the display name, so renaming an account touches nothing on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountId(Uuid);

impl AccountId {
    pub fn generate() -> Self {
        Self(Uuid::new_v4())
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.hyphenated().fmt(formatter)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: AccountId,
    pub name: DisplayName,
    pub command: CommandName,
    pub avatar: Avatar,
}

/// A name for a new or renamed account; without a command name one is derived from the name.
#[derive(Debug, Clone)]
pub struct AccountRequest {
    pub name: DisplayName,
    pub command: Option<CommandName>,
}

impl AccountRequest {
    pub fn named(name: DisplayName) -> Self {
        Self {
            name,
            command: None,
        }
    }
}

/// All accounts and which one is active. There is always at least one account, and the active
/// account is always one of them.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "RegistryFile", into = "RegistryFile")]
pub struct Registry {
    active: AccountId,
    previous: Option<AccountId>,
    accounts: Vec<Account>,
}

impl Registry {
    pub fn new(first: AccountRequest) -> Self {
        let command = first
            .command
            .unwrap_or_else(|| CommandName::derive_from(&first.name));
        let account = Account {
            id: AccountId::generate(),
            name: first.name,
            command,
            avatar: Avatar::nth(0),
        };
        Self {
            active: account.id,
            previous: None,
            accounts: vec![account],
        }
    }

    pub fn load(path: &Path) -> Result<Option<Self>> {
        let Some(text) = fs_util::read_optional(path)? else {
            return Ok(None);
        };
        toml::from_str(&text)
            .map(Some)
            .map_err(|error| Error::format(path.display().to_string(), &error))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = toml::to_string(self)
            .map_err(|error| Error::format(path.display().to_string(), &error))?;
        fs_util::write_atomically(path, text.as_bytes())
    }

    pub fn accounts(&self) -> &[Account] {
        &self.accounts
    }

    /// # Panics
    /// Never: every way of building or changing a registry keeps the active account in it.
    pub fn active(&self) -> &Account {
        self.get(self.active)
            .expect("the active account is always registered")
    }

    pub fn previous(&self) -> Option<&Account> {
        self.previous.and_then(|id| self.get(id))
    }

    pub fn get(&self, id: AccountId) -> Option<&Account> {
        self.accounts.iter().find(|account| account.id == id)
    }

    /// Matches a display name (case ignored) first, then a command name.
    pub fn find(&self, query: &str) -> Result<&Account> {
        self.accounts
            .iter()
            .find(|account| account.name.matches(query))
            .map_or_else(|| self.find_by_command(query.trim()), Ok)
            .map_err(|_| Error::UnknownAccount(query.to_owned()))
    }

    pub fn find_by_command(&self, command: &str) -> Result<&Account> {
        self.accounts
            .iter()
            .find(|account| account.command.as_str() == command)
            .ok_or_else(|| Error::UnknownAccount(command.to_owned()))
    }

    pub fn add(&mut self, request: AccountRequest) -> Result<Account> {
        let id = AccountId::generate();
        let (name, command) = self.validate(id, request)?;
        let account = Account {
            id,
            name,
            command,
            avatar: Avatar::first_unused(&self.avatars()),
        };
        self.accounts.push(account.clone());
        Ok(account)
    }

    /// Changes the name and command; the account keeps its identity and avatar.
    pub fn rename(&mut self, id: AccountId, request: AccountRequest) -> Result<Account> {
        let position = self.position(id)?;
        let (name, command) = self.validate(id, request)?;
        let account = &mut self.accounts[position];
        account.name = name;
        account.command = command;
        Ok(account.clone())
    }

    pub fn set_avatar(&mut self, id: AccountId, avatar: Avatar) -> Result<Account> {
        let position = self.position(id)?;
        self.accounts[position].avatar = avatar;
        Ok(self.accounts[position].clone())
    }

    fn avatars(&self) -> Vec<Avatar> {
        self.accounts.iter().map(|account| account.avatar).collect()
    }

    pub fn remove(&mut self, id: AccountId) -> Result<Account> {
        let position = self.position(id)?;
        if id == self.active {
            return Err(Error::AccountIsActive(
                self.accounts[position].name.to_string(),
            ));
        }
        if self.previous == Some(id) {
            self.previous = None;
        }
        Ok(self.accounts.remove(position))
    }

    pub fn mark_active(&mut self, id: AccountId) -> Result<()> {
        self.position(id)?;
        if id != self.active {
            self.previous = Some(self.active);
            self.active = id;
        }
        Ok(())
    }

    fn position(&self, id: AccountId) -> Result<usize> {
        self.accounts
            .iter()
            .position(|account| account.id == id)
            .ok_or_else(|| Error::UnknownAccount(id.to_string()))
    }

    /// Checks the request against every other account (an account may keep its own names) and
    /// settles the command name.
    fn validate(
        &self,
        id: AccountId,
        request: AccountRequest,
    ) -> Result<(DisplayName, CommandName)> {
        if self.claimed_by_another(id, request.name.as_str()) {
            return Err(Error::DuplicateName(request.name.to_string()));
        }
        let command = match request.command {
            Some(explicit) if self.claimed_by_another(id, explicit.as_str()) => {
                return Err(Error::DuplicateCommand(explicit.to_string()));
            }
            Some(explicit) => explicit,
            None => self.free_command(id, CommandName::derive_from(&request.name)),
        };
        Ok((request.name, command))
    }

    fn claimed_by_another(&self, id: AccountId, word: &str) -> bool {
        self.accounts
            .iter()
            .any(|account| account.id != id && account.claims(word))
    }

    /// `ahmet` is taken: try `ahmet-2`, `ahmet-3`, …
    fn free_command(&self, id: AccountId, base: CommandName) -> CommandName {
        let taken = |command: &CommandName| self.claimed_by_another(id, command.as_str());
        if !taken(&base) {
            return base;
        }
        // Each other account claims at most two words (its name and its command), so twice as
        // many suffixes as accounts, plus one, always contain a free one.
        (2..)
            .take(2 * self.accounts.len() + 1)
            .map(|suffix| base.with_suffix(suffix))
            .find(|command| !taken(command))
            .expect("more suffixes than claimed words leave one free")
    }
}

impl Account {
    /// Whether `word` would select this account, as a display name (case ignored) or as a
    /// command name. No word may select two accounts.
    fn claims(&self, word: &str) -> bool {
        self.name.matches(word) || self.command.as_str() == word.trim().to_lowercase()
    }
}

#[derive(Serialize, Deserialize)]
struct RegistryFile {
    active: AccountId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous: Option<AccountId>,
    accounts: Vec<AccountRecord>,
}

/// An account as stored; files written before avatars existed have none.
#[derive(Serialize, Deserialize)]
struct AccountRecord {
    id: AccountId,
    name: DisplayName,
    command: CommandName,
    #[serde(default)]
    avatar: Option<Avatar>,
}

impl TryFrom<RegistryFile> for Registry {
    type Error = String;

    fn try_from(file: RegistryFile) -> std::result::Result<Self, String> {
        let mut ids = HashSet::new();
        let mut accounts: Vec<Account> = Vec::with_capacity(file.accounts.len());
        for record in file.accounts {
            let worn: Vec<Avatar> = accounts.iter().map(|account| account.avatar).collect();
            let account = Account {
                id: record.id,
                name: record.name,
                command: record.command,
                avatar: record.avatar.unwrap_or_else(|| Avatar::first_unused(&worn)),
            };
            let clashes = accounts.iter().any(|earlier| {
                earlier.claims(account.name.as_str()) || earlier.claims(account.command.as_str())
            });
            if !ids.insert(account.id) || clashes {
                return Err(format!(
                    "account '{}' clashes with another account's id, name or command",
                    account.name
                ));
            }
            accounts.push(account);
        }
        if !ids.contains(&file.active) {
            return Err("the active account is not in the list".to_owned());
        }
        Ok(Self {
            active: file.active,
            previous: file.previous.filter(|id| ids.contains(id)),
            accounts,
        })
    }
}

impl From<Registry> for RegistryFile {
    fn from(registry: Registry) -> Self {
        Self {
            active: registry.active,
            previous: registry.previous,
            accounts: registry
                .accounts
                .into_iter()
                .map(|account| AccountRecord {
                    id: account.id,
                    name: account.name,
                    command: account.command,
                    avatar: Some(account.avatar),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(name: &str) -> AccountRequest {
        AccountRequest::named(DisplayName::parse(name).unwrap())
    }

    fn request_with_command(name: &str, command: &str) -> AccountRequest {
        AccountRequest {
            name: DisplayName::parse(name).unwrap(),
            command: Some(CommandName::parse(command).unwrap()),
        }
    }

    fn registry_with(names: &[&str]) -> Registry {
        let mut registry = Registry::new(request(names[0]));
        for name in &names[1..] {
            registry.add(request(name)).unwrap();
        }
        registry
    }

    #[test]
    fn first_account_is_active() {
        let registry = registry_with(&["ata"]);
        assert_eq!(registry.active().name.as_str(), "ata");
        assert_eq!(registry.active().command.as_str(), "ata");
        assert!(registry.previous().is_none());
    }

    #[test]
    fn names_are_free_form_and_commands_derived() {
        let registry = registry_with(&["a", "Side Project", "Ahmet Öz"]);
        let commands: Vec<&str> = registry
            .accounts()
            .iter()
            .map(|account| account.command.as_str())
            .collect();
        assert_eq!(commands, ["a", "side-project", "ahmet-oz"]);
    }

    #[test]
    fn duplicate_names_are_rejected_regardless_of_case() {
        let mut registry = registry_with(&["Work"]);
        assert!(matches!(
            registry.add(request("work")),
            Err(Error::DuplicateName(_))
        ));
    }

    #[test]
    fn clashing_derived_command_gets_a_suffix() {
        let mut registry = registry_with(&["ahmet"]);
        let second = registry.add(request("Ahmet!")).unwrap();
        assert_eq!(second.command.as_str(), "ahmet-2");
        let third = registry.add(request("ahmet?")).unwrap();
        assert_eq!(third.command.as_str(), "ahmet-3");
    }

    #[test]
    fn a_name_may_not_be_another_accounts_command() {
        let mut registry = registry_with(&["Ahmet Öz"]);
        assert!(matches!(
            registry.add(request("ahmet-oz")),
            Err(Error::DuplicateName(_))
        ));
    }

    #[test]
    fn a_command_may_not_be_another_accounts_name() {
        let mut registry = Registry::new(request_with_command("x1", "custom"));
        let derived = registry.add(request("X1!")).unwrap();
        assert_eq!(derived.command.as_str(), "x1-2");
        assert!(matches!(
            registry.add(request_with_command("Other", "x1")),
            Err(Error::DuplicateCommand(_))
        ));
    }

    #[test]
    fn every_word_selects_at_most_one_account() {
        let registry = registry_with(&["Ahmet Öz", "ahmet", "Side Project"]);
        for account in registry.accounts() {
            assert_eq!(registry.find(account.name.as_str()).unwrap().id, account.id);
            assert_eq!(
                registry.find(account.command.as_str()).unwrap().id,
                account.id
            );
        }
    }

    #[test]
    fn clashing_explicit_command_is_rejected() {
        let mut registry = registry_with(&["ata"]);
        assert!(matches!(
            registry.add(request_with_command("Ata Work", "ata")),
            Err(Error::DuplicateCommand(_))
        ));
    }

    #[test]
    fn rename_keeps_identity_and_rederives_command() {
        let mut registry = registry_with(&["ata", "ahmet"]);
        let id = registry.find("ata").unwrap().id;

        let renamed = registry.rename(id, request("a")).unwrap();

        assert_eq!(renamed.id, id);
        assert_eq!(renamed.command.as_str(), "a");
        assert!(registry.find("ata").is_err());
        assert_eq!(registry.find("a").unwrap().id, id);
    }

    #[test]
    fn rename_may_change_only_the_case_of_its_own_name() {
        let mut registry = registry_with(&["work"]);
        let id = registry.active().id;
        assert_eq!(
            registry.rename(id, request("Work")).unwrap().name.as_str(),
            "Work"
        );
    }

    #[test]
    fn rename_to_another_accounts_name_is_rejected() {
        let mut registry = registry_with(&["ata", "ahmet"]);
        let id = registry.find("ata").unwrap().id;
        assert!(matches!(
            registry.rename(id, request("AHMET")),
            Err(Error::DuplicateName(_))
        ));
    }

    #[test]
    fn find_matches_display_name_then_command() {
        let registry = registry_with(&["Side Project"]);
        let id = registry.active().id;
        assert_eq!(registry.find("side project").unwrap().id, id);
        assert_eq!(registry.find("side-project").unwrap().id, id);
        assert!(matches!(
            registry.find("other"),
            Err(Error::UnknownAccount(_))
        ));
    }

    #[test]
    fn active_account_cannot_be_removed() {
        let mut registry = registry_with(&["ata", "ahmet"]);
        let active = registry.active().id;
        assert!(matches!(
            registry.remove(active),
            Err(Error::AccountIsActive(_))
        ));
    }

    #[test]
    fn switching_remembers_previous_account() {
        let mut registry = registry_with(&["ata", "ahmet"]);
        let ata = registry.find("ata").unwrap().id;
        let ahmet = registry.find("ahmet").unwrap().id;

        registry.mark_active(ahmet).unwrap();

        assert_eq!(registry.active().id, ahmet);
        assert_eq!(registry.previous().unwrap().id, ata);
    }

    #[test]
    fn marking_the_active_account_again_keeps_previous() {
        let mut registry = registry_with(&["ata", "ahmet"]);
        let ahmet = registry.find("ahmet").unwrap().id;
        registry.mark_active(ahmet).unwrap();
        registry.mark_active(ahmet).unwrap();
        assert_eq!(registry.previous().unwrap().name.as_str(), "ata");
    }

    #[test]
    fn removing_previous_account_clears_it() {
        let mut registry = registry_with(&["ata", "ahmet"]);
        let ata = registry.find("ata").unwrap().id;
        let ahmet = registry.find("ahmet").unwrap().id;
        registry.mark_active(ahmet).unwrap();

        registry.remove(ata).unwrap();

        assert!(registry.previous().is_none());
    }

    #[test]
    fn registry_survives_a_save_and_load() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("accounts.toml");
        let mut registry = registry_with(&["ata", "Side Project"]);
        let second = registry.accounts()[1].id;
        registry.mark_active(second).unwrap();

        registry.save(&path).unwrap();
        let loaded = Registry::load(&path).unwrap().unwrap();

        assert_eq!(loaded.accounts(), registry.accounts());
        assert_eq!(loaded.active().id, second);
        assert_eq!(loaded.previous().unwrap().name.as_str(), "ata");
    }

    #[test]
    fn missing_registry_loads_as_none() {
        let folder = tempfile::tempdir().unwrap();
        assert!(
            Registry::load(&folder.path().join("accounts.toml"))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn new_accounts_get_different_avatars() {
        let registry = registry_with(&["ata", "ahmet", "Side Project"]);
        let avatars: Vec<Avatar> = registry.accounts().iter().map(|a| a.avatar).collect();
        assert_eq!(avatars, [Avatar::nth(0), Avatar::nth(1), Avatar::nth(2)]);
    }

    #[test]
    fn rename_keeps_the_avatar_and_set_avatar_changes_it() {
        let mut registry = registry_with(&["ata", "ahmet"]);
        let id = registry.find("ahmet").unwrap().id;
        let chosen = Avatar::nth(7);

        registry.set_avatar(id, chosen).unwrap();
        let renamed = registry.rename(id, request("Ahmet Bey")).unwrap();

        assert_eq!(renamed.avatar, chosen);
    }

    #[test]
    fn files_from_before_avatars_get_default_avatars() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("accounts.toml");
        std::fs::write(
            &path,
            "active = \"00000000-0000-0000-0000-000000000001\"\n\n\
             [[accounts]]\nid = \"00000000-0000-0000-0000-000000000001\"\nname = \"ata\"\ncommand = \"ata\"\n\n\
             [[accounts]]\nid = \"00000000-0000-0000-0000-000000000002\"\nname = \"ahmet\"\ncommand = \"ahmet\"\n",
        )
        .unwrap();

        let registry = Registry::load(&path).unwrap().unwrap();

        assert_eq!(registry.accounts()[0].avatar, Avatar::nth(0));
        assert_eq!(registry.accounts()[1].avatar, Avatar::nth(1));
    }

    #[test]
    fn registry_whose_active_account_is_missing_is_rejected() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("accounts.toml");
        std::fs::write(
            &path,
            "active = \"00000000-0000-0000-0000-000000000001\"\n\n\
             [[accounts]]\nid = \"00000000-0000-0000-0000-000000000002\"\nname = \"ata\"\ncommand = \"ata\"\n",
        )
        .unwrap();
        assert!(matches!(Registry::load(&path), Err(Error::Format { .. })));
    }
}

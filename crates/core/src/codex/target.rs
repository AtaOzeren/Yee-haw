use super::{lock::LoginLock, login::LoginDocument, settings};
use crate::{
    Error, Locations, Result,
    accounts::{Account, AccountId},
    fs_util,
    long_secret::LongSecret,
    platform::SecretStore,
    target::{LoginTarget, Stash, SwitchPlan, SwitchTarget},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const LOGIN_FILE: &str = "auth.json";

/// Who a stored login belongs to, kept outside the secret store so that listing the accounts
/// does not need to open it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredProfile {
    signed_in_as: String,
}

/// Switches the login that the ChatGPT desktop app, the `codex` command and the editor
/// extensions share. Settings, skills and threads next to it stay with the machine.
pub(crate) struct CodexTarget<'a> {
    secrets: &'a dyn SecretStore,
    locations: &'a Locations,
}

impl<'a> CodexTarget<'a> {
    pub fn new(secrets: &'a dyn SecretStore, locations: &'a Locations) -> Self {
        Self { secrets, locations }
    }

    fn login_file(&self) -> Result<PathBuf> {
        fs_util::link_target(&self.locations.codex_home.join(LOGIN_FILE))
    }

    fn read_login(&self) -> Result<Option<LoginDocument>> {
        fs_util::read_optional(&self.login_file()?)?
            .map(LoginDocument::parse)
            .transpose()
    }

    fn lock(&self) -> Result<LoginLock> {
        LoginLock::acquire(&self.locations.codex_home, &self.login_file()?)
    }

    fn stored_login(&self, id: AccountId) -> LongSecret<'_> {
        LongSecret::new(self.secrets, self.locations.stored_login_item(id))
    }

    fn store_profile(&self, id: AccountId, login: Option<&LoginDocument>) -> Result<()> {
        let path = self.locations.codex_profile_file(id);
        let Some(signed_in_as) = login.and_then(LoginDocument::signed_in_as) else {
            return fs_util::remove_file_if_present(&path);
        };
        fs_util::create_private_dir(&self.locations.account_dir(id))?;
        let text = serde_json::to_string_pretty(&StoredProfile { signed_in_as })
            .map_err(|error| Error::format(path.display().to_string(), &error))?;
        fs_util::write_atomically(&path, text.as_bytes())
    }
}

impl SwitchTarget for CodexTarget<'_> {
    fn label(&self) -> &'static str {
        "Codex"
    }

    /// Also makes sure that the target's login is there: taking a missing one for "logged out"
    /// would delete the one in use and, a switch later, store that.
    fn check(&self, plan: &SwitchPlan) -> Result<()> {
        self.check_storage()?;
        self.read_login()?;
        let was_signed_in = self.stored_signed_in_as(plan.to.id)?.is_some();
        if was_signed_in && self.stored_login(plan.to.id).read()?.is_none() {
            return Err(Error::Inconsistent(format!(
                "the saved ChatGPT login of '{}' is gone from the system's password store; if the \
                 store was reset, remove the account and add it again",
                plan.to.name
            )));
        }
        Ok(())
    }

    /// Always counts as a move: an account logged out of Codex is stored as logged out.
    fn stash(&self, account: &Account) -> Result<Stash> {
        let _lock = self.lock()?;
        let login = self.read_login()?;
        let stored = self.stored_login(account.id);
        match &login {
            Some(login) => stored.write(login.text())?,
            None => stored.delete()?,
        }
        self.store_profile(account.id, login.as_ref())?;
        Ok(Stash::Moved)
    }

    fn activate(&self, plan: &SwitchPlan) -> Result<()> {
        let login = self
            .stored_login(plan.to.id)
            .read()?
            .map(LoginDocument::parse)
            .transpose()?;
        let _lock = self.lock()?;
        let file = self.login_file()?;
        match login {
            Some(login) => fs_util::write_atomically(&file, login.text().as_bytes()),
            None => fs_util::remove_file_if_present(&file),
        }
    }
}

impl LoginTarget for CodexTarget<'_> {
    fn check_storage(&self) -> Result<()> {
        settings::check_login_is_a_file(&self.locations.codex_home)
    }

    fn signed_in_as(&self) -> Result<Option<String>> {
        Ok(self
            .read_login()?
            .as_ref()
            .and_then(LoginDocument::signed_in_as))
    }

    fn stored_signed_in_as(&self, id: AccountId) -> Result<Option<String>> {
        let path = self.locations.codex_profile_file(id);
        let Some(text) = fs_util::read_optional(&path)? else {
            return Ok(None);
        };
        serde_json::from_str(&text)
            .map(|profile: StoredProfile| Some(profile.signed_in_as))
            .map_err(|error| Error::format(path.display().to_string(), &error))
    }

    fn forget(&self, id: AccountId) -> Result<()> {
        self.stored_login(id).delete()
    }
}

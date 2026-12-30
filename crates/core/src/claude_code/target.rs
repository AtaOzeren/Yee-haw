use super::{ConfigFile, credential::CredentialDocument, email};
use crate::{
    Error, Locations, Result,
    accounts::{Account, AccountId},
    fs_util,
    platform::SecretStore,
    target::{LoginTarget, Stash, SwitchPlan, SwitchTarget},
};
use serde_json::Value;

/// Switches the terminal `claude`: the Claude login Claude Code saved and the
/// matching `oauthAccount` profile in its settings file.
pub(crate) struct ClaudeCodeTarget<'a> {
    secrets: &'a dyn SecretStore,
    locations: &'a Locations,
    config: ConfigFile,
}

impl<'a> ClaudeCodeTarget<'a> {
    pub fn new(secrets: &'a dyn SecretStore, locations: &'a Locations) -> Self {
        Self {
            secrets,
            locations,
            config: ConfigFile::new(&locations.claude_code_config_file),
        }
    }

    fn read_credentials(&self) -> Result<(Option<String>, CredentialDocument)> {
        let raw = self.secrets.read(&self.locations.claude_code_credentials)?;
        let document = CredentialDocument::parse(raw.as_deref())?;
        Ok((raw, document))
    }

    fn write_credentials(&self, document: &CredentialDocument) -> Result<()> {
        let item = &self.locations.claude_code_credentials;
        if document.is_empty() {
            self.secrets.delete(item)
        } else {
            self.secrets.write(item, &document.to_json())
        }
    }

    fn restore_credentials(&self, original: Option<&str>) -> Result<()> {
        let item = &self.locations.claude_code_credentials;
        match original {
            Some(text) => self.secrets.write(item, text),
            None => self.secrets.delete(item),
        }
    }

    fn stored_login(&self, id: AccountId) -> Result<Option<Value>> {
        let Some(text) = self.secrets.read(&self.locations.stored_login_item(id))? else {
            return Ok(None);
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|_| Error::format("a saved Claude Code login", &"it is not valid JSON"))
    }

    /// Profile of the Claude account Claude Code is logged into now.
    pub fn active_profile(&self) -> Result<Option<Value>> {
        self.config.read_account()
    }

    fn stored_profile(&self, id: AccountId) -> Result<Option<Value>> {
        let path = self.locations.claude_code_profile_file(id);
        let Some(text) = fs_util::read_optional(&path)? else {
            return Ok(None);
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| Error::format(path.display().to_string(), &error))
    }

    fn store_login(&self, id: AccountId, login: Option<&Value>) -> Result<()> {
        let item = self.locations.stored_login_item(id);
        match login {
            Some(login) => self.secrets.write(&item, &login.to_string()),
            None => self.secrets.delete(&item),
        }
    }

    fn store_profile(&self, id: AccountId, profile: Option<&Value>) -> Result<()> {
        let path = self.locations.claude_code_profile_file(id);
        let Some(profile) = profile else {
            return fs_util::remove_file_if_present(&path);
        };
        fs_util::create_private_dir(&self.locations.account_dir(id))?;
        let text = serde_json::to_string_pretty(profile)
            .map_err(|error| Error::format(path.display().to_string(), &error))?;
        fs_util::write_atomically(&path, text.as_bytes())
    }
}

impl SwitchTarget for ClaudeCodeTarget<'_> {
    fn label(&self) -> &'static str {
        "Claude Code"
    }

    fn check(&self, plan: &SwitchPlan) -> Result<()> {
        let (_, document) = self.read_credentials()?;
        if let Some(login) = document.login() {
            let item = self.locations.stored_login_item(plan.from.id);
            self.secrets.check_fits(&item, &login.to_string())?;
        }
        self.config.read_account()?;
        Ok(())
    }

    /// Always counts as a move: an account logged out of Claude Code is stored as logged out.
    fn stash(&self, account: &Account) -> Result<Stash> {
        let (_, document) = self.read_credentials()?;
        self.store_login(account.id, document.login())?;
        self.store_profile(account.id, self.config.read_account()?.as_ref())?;
        Ok(Stash::Moved)
    }

    /// Changes two places; if the second fails the first is put back, so a failed activation
    /// leaves nothing half done for rollback to trip over.
    fn activate(&self, plan: &SwitchPlan) -> Result<()> {
        let login = self.stored_login(plan.to.id)?;
        let profile = self.stored_profile(plan.to.id)?;
        let (original, mut document) = self.read_credentials()?;

        document.replace_login(login);
        self.write_credentials(&document)?;
        if let Err(cause) = self.config.write_account(profile.as_ref()) {
            return Err(match self.restore_credentials(original.as_deref()) {
                Ok(()) => cause,
                Err(undo) => Error::RollbackFailed {
                    cause: Box::new(cause),
                    undo: Box::new(undo),
                },
            });
        }
        Ok(())
    }
}

impl LoginTarget for ClaudeCodeTarget<'_> {
    fn signed_in_as(&self) -> Result<Option<String>> {
        Ok(self
            .active_profile()?
            .as_ref()
            .and_then(email)
            .map(str::to_owned))
    }

    fn stored_signed_in_as(&self, id: AccountId) -> Result<Option<String>> {
        Ok(self
            .stored_profile(id)?
            .as_ref()
            .and_then(email)
            .map(str::to_owned))
    }

    fn forget(&self, id: AccountId) -> Result<()> {
        self.secrets.delete(&self.locations.stored_login_item(id))
    }
}

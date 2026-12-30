use crate::{
    Result,
    accounts::{Account, AccountId},
};

/// One switch: the account in use now and the one to switch to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SwitchPlan<'a> {
    pub from: &'a Account,
    pub to: &'a Account,
}

impl SwitchPlan<'_> {
    pub fn reversed(&self) -> Self {
        Self {
            from: self.to,
            to: self.from,
        }
    }
}

/// What a stash did; a stash that moved nothing must not be undone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stash {
    Moved,
    NothingInUse,
}

/// Something that holds one account at a time, such as a desktop app's data folder.
///
/// `stash` and `activate` undo each other, which is what rollback relies on: an activation is
/// undone by stashing the account again, a stash that moved something by activating it again.
pub(crate) trait SwitchTarget {
    fn label(&self) -> &'static str;
    /// Read-only consistency checks, run before anything changes or the desktop app is quit.
    fn check(&self, plan: &SwitchPlan) -> Result<()>;
    /// Moves what is in use into the account's storage.
    fn stash(&self, account: &Account) -> Result<Stash>;
    /// Puts the target account's storage into use; an account with nothing stored starts empty.
    fn activate(&self, plan: &SwitchPlan) -> Result<()>;
}

/// The login of a service's command line tool, which also tells whose an account is.
pub(crate) trait LoginTarget: SwitchTarget {
    /// Fails when the login is kept somewhere Yee-haw cannot switch it.
    fn check_storage(&self) -> Result<()> {
        Ok(())
    }
    /// The email, or another short description, of the login in use.
    fn signed_in_as(&self) -> Result<Option<String>>;
    /// The same for an account that is not in use.
    fn stored_signed_in_as(&self, id: AccountId) -> Result<Option<String>>;
    /// Deletes the stored login of a removed account; logging in again is the only way back.
    fn forget(&self, id: AccountId) -> Result<()>;
}

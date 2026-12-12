use crate::{Result, accounts::Account};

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

/// Something that holds one account at a time, such as Claude Desktop's data folder.
///
/// `stash` and `activate` undo each other, which is what rollback relies on: an activation is
/// undone by stashing the account again, a stash that moved something by activating it again.
pub(crate) trait SwitchTarget {
    fn label(&self) -> &'static str;
    /// Read-only consistency checks, run before anything changes or Claude is quit.
    fn check(&self, plan: &SwitchPlan) -> Result<()>;
    /// Moves what is in use into the account's storage.
    fn stash(&self, account: &Account) -> Result<Stash>;
    /// Puts the target account's storage into use; an account with nothing stored starts empty.
    fn activate(&self, plan: &SwitchPlan) -> Result<()>;
}

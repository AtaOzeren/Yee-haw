use crate::{
    Error, Locations, Result, Service,
    accounts::Account,
    fs_util,
    target::{Stash, SwitchPlan, SwitchTarget},
};
use std::fs;

/// MCP servers the user set up in Claude Desktop; each account keeps its own list, and a new
/// account starts with a copy of the list of the account it was switched from. ChatGPT reads its
/// list from Codex's settings, which all accounts share.
const MCP_CONFIG_FILE: &str = "claude_desktop_config.json";

/// Switches a desktop app by renaming its data folder. A rename inside one volume is instant
/// no matter how large the folder is; nothing is ever copied or deleted.
pub(crate) struct DesktopTarget<'a> {
    locations: &'a Locations,
}

impl<'a> DesktopTarget<'a> {
    pub fn new(locations: &'a Locations) -> Self {
        Self { locations }
    }

    fn prepare_empty_stash(&self, plan: &SwitchPlan) -> Result<()> {
        let stash = self.locations.desktop_stash(plan.to.id);
        fs_util::create_private_dir(&stash)?;
        let previous = self.locations.desktop_stash(plan.from.id);
        // An app package has rights of its own on its folder, which a new folder lacks.
        #[cfg(windows)]
        if previous.is_dir() {
            yeehaw_win32::copy_permissions(&previous, &stash)
                .map_err(Error::io_at("setting the permissions of", &stash))?;
        }
        let source = previous.join(MCP_CONFIG_FILE);
        if self.locations.service == Service::Claude && source.is_file() {
            let destination = stash.join(MCP_CONFIG_FILE);
            fs::copy(&source, &destination).map_err(Error::io_at("copying", &source))?;
        }
        Ok(())
    }

    /// The Yee-haw folder may not exist yet; the folder it will be created in decides the disk.
    fn check_same_volume(&self) -> Result<()> {
        let data_dir = &self.locations.desktop_data_dir;
        if !data_dir.exists() {
            return Ok(());
        }
        let stash_root = self
            .locations
            .yeehaw_dir
            .ancestors()
            .find(|folder| folder.exists())
            .unwrap_or(&self.locations.yeehaw_dir);
        if fs_util::same_volume(data_dir, stash_root)? {
            Ok(())
        } else {
            Err(Error::Inconsistent(format!(
                "{} and {} are on different disks, so the data folder cannot be switched instantly",
                data_dir.display(),
                self.locations.yeehaw_dir.display()
            )))
        }
    }
}

impl SwitchTarget for DesktopTarget<'_> {
    fn label(&self) -> &'static str {
        self.locations.service.desktop_app()
    }

    fn check(&self, plan: &SwitchPlan) -> Result<()> {
        let stash = self.locations.desktop_stash(plan.from.id);
        if fs_util::exists(&stash) {
            return Err(Error::Inconsistent(format!(
                "'{}' is in use, yet its {} data is also stored in {}; check the folders before switching",
                plan.from.name,
                self.label(),
                stash.display()
            )));
        }
        self.check_same_volume()
    }

    fn stash(&self, account: &Account) -> Result<Stash> {
        let data_dir = &self.locations.desktop_data_dir;
        if !fs_util::exists(data_dir) {
            return Ok(Stash::NothingInUse);
        }
        fs_util::create_private_dir(&self.locations.account_dir(account.id))?;
        fs_util::rename(data_dir, &self.locations.desktop_stash(account.id))?;
        Ok(Stash::Moved)
    }

    fn activate(&self, plan: &SwitchPlan) -> Result<()> {
        let data_dir = &self.locations.desktop_data_dir;
        if fs_util::exists(data_dir) {
            return Err(Error::Inconsistent(format!(
                "{} came back while switching; {} may have been started again",
                data_dir.display(),
                self.label()
            )));
        }
        let stash = self.locations.desktop_stash(plan.to.id);
        if !fs_util::exists(&stash) {
            if !fs_util::exists(&self.locations.desktop_stash(plan.from.id)) {
                // Neither account has used the app; it makes its folder itself.
                return Ok(());
            }
            self.prepare_empty_stash(plan)?;
        }
        // On Windows it goes away with the app and comes back when the app is first opened.
        if let Some(parent) = data_dir.parent() {
            fs_util::create_private_dir(parent)?;
        }
        fs_util::rename(&stash, data_dir)
    }
}

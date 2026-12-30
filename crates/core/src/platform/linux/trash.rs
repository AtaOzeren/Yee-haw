use super::system_command::system_command;
use crate::{Error, Result, platform::Recycler};
use std::path::Path;

/// The trash of the desktop. `gio` comes with GLib, and knows the rules for other disks too.
pub(super) struct DesktopTrash;

impl Recycler for DesktopTrash {
    fn recycle(&self, folder: &Path) -> Result<()> {
        let output = system_command("gio")
            .arg("trash")
            .arg(folder)
            .output()
            .map_err(Error::io_at("moving to the Trash", folder))?;
        if output.status.success() {
            return Ok(());
        }
        Err(Error::Tool {
            tool: "gio".to_owned(),
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        })
    }
}

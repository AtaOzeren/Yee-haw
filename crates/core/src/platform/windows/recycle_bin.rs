use crate::{Error, Result, platform::Recycler};
use std::path::Path;

pub(super) struct RecycleBin;

impl Recycler for RecycleBin {
    fn recycle(&self, folder: &Path) -> Result<()> {
        yeehaw_win32::move_to_recycle_bin(folder)
            .map_err(Error::io_at("moving to the Recycle Bin", folder))
    }
}

//! The few Windows calls Yee-haw needs that have no safe Rust interface. This is the only crate
//! that may use `unsafe`; everything it exports is safe to call. On other systems it is empty.

#![cfg(windows)]

mod permissions;
mod quit;
mod recycle;

pub use permissions::copy_permissions;
pub use quit::ask_to_quit;
pub use recycle::move_to_recycle_bin;

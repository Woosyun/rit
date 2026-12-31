//! # File-Write-Locking
//! Refer git/lockfile.h
//!
//! Even when process finish before LockFile is renamed,
//! cleaning up should be garanteed.
//!
//! But drop trait could be problem,
//! considering drop trait returns (),
//! cannot handle errors, including disk error?
//!
//!
//! ## Compare to OS file locking
//! ### OS File-Locking
//! pros: Kernel level locking, automatic releasing
//! cons: Behaviour depends on OS ( flock on Unix, LockFileEx on Windows)
//!
//! ### File existence locking
//! pros: True cross platform safety
//! cons: Fragile

mod lockfile;

use std::{fs, path};

pub struct LockFile {
    /// Temporary path, "*.lock".
    path: path::PathBuf,

    /// Target file path.
    target_path: path::PathBuf,
    file: Option<fs::File>,
}

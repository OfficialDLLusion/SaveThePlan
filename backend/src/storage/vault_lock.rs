// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Exclusive lock on a Local Vault while one SaveThePlan process uses it.
//!
//! instance_lock.json keeps a second start in the same Windows account from running beside the
//! first one, but reading and rewriting that file leaves a short gap, and it lives in the app
//! data folder of one account: two accounts, or two app data folders, that name the same vault
//! folder (on a shared drive, say) are not kept apart by it. This lock file inside the vault is
//! opened with no sharing at all, so Windows itself refuses every second open, also across
//! accounts, and frees it when the process ends in any way, a crash or power cut included.

use crate::error::AppError;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

pub const VAULT_LOCK_FILE_NAME: &str = "savetheplan.vault.lock";

/* ERROR_SHARING_VIOLATION: another handle holds the file without sharing */
const ERROR_SHARING_VIOLATION: i32 = 32;

/// Held for as long as the vault is in use; dropping it releases the vault.
#[derive(Debug)]
pub struct VaultLock {
    _file: File,
    path: PathBuf,
}

impl VaultLock {
    /// Takes the lock below `<vault>\index`, the folder that also holds the index it guards.
    pub fn acquire(index_dir: &Path) -> Result<Self, AppError> {
        let path = index_dir.join(VAULT_LOCK_FILE_NAME);
        match open_unshared(&path) {
            Ok(file) => Ok(Self { _file: file, path }),
            Err(err) if is_sharing_violation(&err) => Err(AppError::Validation(format!(
                "This Local Vault is already open in another SaveThePlan window, possibly in another Windows account. Close SaveThePlan there and try again. (Lock file: {})",
                path.display()
            ))),
            Err(err) => Err(AppError::Storage(format!(
                "The Local Vault lock file {} could not be opened: {err}",
                path.display()
            ))),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(windows)]
fn open_unshared(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(path)
}

#[cfg(not(windows))]
fn open_unshared(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

fn is_sharing_violation(err: &io::Error) -> bool {
    err.raw_os_error() == Some(ERROR_SHARING_VIOLATION)
}

#[cfg(all(test, windows))]
mod tests {
    use super::VaultLock;
    use crate::error::AppError;
    use std::fs;

    #[test]
    fn refuses_a_second_holder_until_the_first_one_is_dropped() {
        let dir = std::env::temp_dir().join(format!("stp_vl_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();

        let first = VaultLock::acquire(&dir).unwrap();
        match VaultLock::acquire(&dir) {
            Err(AppError::Validation(msg)) => assert!(msg.contains("already open"), "{msg}"),
            other => panic!("expected the vault to be refused, got {other:?}"),
        }
        drop(first);
        let again = VaultLock::acquire(&dir).unwrap();
        assert!(again.path().is_file());
        drop(again);

        let _ = fs::remove_dir_all(&dir);
    }
}

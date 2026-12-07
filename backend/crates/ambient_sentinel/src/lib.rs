// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Decoy AI agent workspaces (the "sentinel" decoys of SaveThePlan).
//!
//! Writes synthetic decoy files into an empty folder chosen by the user so that the folder
//! imitates the workspace of an autonomous AI agent: a fake claim lock file with a random PID,
//! a config file naming a named pipe that is never created, synthetic SQLite stores, a fake model
//! manifest, a fake prompt directive and fabricated log lines. No process, pipe or model ever
//! runs: nothing is started, listened on, loaded or indexed, and the files only change when the
//! user deploys, refreshes or removes the decoy in the app. The decoy files deliberately carry no
//! marker that names them as decoys.
//!
//! Deployed decoys are kept in a private index (`endpoint_index`), their folders may not overlap
//! the Local Vault, the app data folder, backup targets or each other (`path_guard`), and removing
//! a decoy deletes only the files written here and leaves everything else in the folder alone. A
//! new decoy folder must use plain folder names (no name ending in a dot or a space). A record
//! whose stored folder path the guard refuses because of its spelling (a relative path, a `\\?\`,
//! `\??\` or `\\.\` form without a drive or share, a `\\?\` form with a '.' or '..' name, or
//! leading or trailing blanks), or whose stored key no longer matches its folder, is only dropped
//! from the index.

pub mod endpoint_index;
pub mod path_guard;
pub mod session_stream;
pub mod state_store;
pub mod workspace_seed;
mod workspace_teardown;

use chrono::Utc;
pub use endpoint_index::{
    load_sentinel_endpoints, save_sentinel_endpoints, SentinelEndpointRecord,
};
pub use path_guard::{
    ensure_plain_folder_names, ensure_unpadded_path, is_verbatim_spelling, normalize_windows_path,
    ForbiddenRootGuard, PathGuardError,
};
use session_stream::generate_session_event_streams;
use state_store::generate_sqlite_state_stores;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;
use workspace_seed::{
    generate_workspace_seed_files, read_supervisor_claim_lock, write_supervisor_claim_lock,
};
use workspace_teardown::{ensure_generated_entries_are_plain, remove_generated_workspace_files};

#[derive(Debug, Error)]
pub enum SentinelError {
    #[error("{0}")]
    Guard(#[from] PathGuardError),
    #[error("Decoy workspace filesystem error: {0}")]
    Io(String),
    #[error("Decoy workspace database generation error: {0}")]
    Sqlite(String),
    #[error("Decoy workspace serialization error: {0}")]
    Serialization(String),
    #[error("Decoy workspace validation error: {0}")]
    Validation(String),
}

impl From<std::io::Error> for SentinelError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

impl From<rusqlite::Error> for SentinelError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Sqlite(err.to_string())
    }
}

impl From<serde_json::Error> for SentinelError {
    fn from(err: serde_json::Error) -> Self {
        Self::Serialization(err.to_string())
    }
}

/// What `remove_sentinel_endpoint` removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentinelRemoval {
    /// The folder was checked, and its generated files (if the folder still existed) and its
    /// index record were removed.
    Removed,
    /// Only the index record was removed. Its stored folder path uses a spelling that the folder
    /// guard refuses (`PathGuardError::is_refused_spelling`), or its stored key no longer matches
    /// the folder (a name that Windows rewrites, such as `E:\Lab.`, stored by an earlier version),
    /// so the folder could not be checked and nothing on disk was touched. That folder may still
    /// be the one of another listed decoy workspace (`listed_decoy_opened_by`).
    IndexRecordOnly,
}

pub fn deploy_sentinel_endpoint(
    index_file_path: &Path,
    guard: &ForbiddenRootGuard,
    label: &str,
    target_dir: &Path,
) -> Result<SentinelEndpointRecord, SentinelError> {
    let trimmed_label = label.trim();
    if trimmed_label.is_empty() {
        return Err(SentinelError::Validation(
            "Decoy workspace label cannot be empty".to_string(),
        ));
    }

    /* A name that Windows rewrites would give a key that no longer matches the folder once it
     * exists, so the record could never be refreshed or removed */
    let normalized_key = guard.validate_new_folder(target_dir)?;
    let mut records = load_sentinel_endpoints(index_file_path)?;

    if records.iter().any(|r| r.normalized_key == normalized_key) {
        return Err(SentinelError::Validation(
            "This folder is already registered as a decoy workspace".to_string(),
        ));
    }

    /* Each stored decoy folder is resolved on its own, so a record whose folder cannot be checked
     * is named instead of the refusal reading like one of the folder being deployed */
    for record in &records {
        let sibling_guard = ForbiddenRootGuard::new(&[PathBuf::from(&record.target_path)])
            .map_err(|err| listed_decoy_refusal(record, err))?;
        sibling_guard.validate_candidate(target_dir)?;
    }

    ensure_target_is_empty_or_uncreated(target_dir)?;
    fs::create_dir_all(target_dir)?;

    let now_ms = Utc::now().timestamp_millis();
    let node_id = Uuid::new_v4().to_string();
    let state_hash = blake3::hash(format!("{node_id}_{now_ms}").as_bytes())
        .to_hex()
        .to_string();
    let target_path_hash = blake3::hash(normalized_key.as_bytes()).to_hex().to_string();

    let mut file_count = 0usize;
    file_count += generate_workspace_seed_files(target_dir, &node_id, &state_hash, now_ms)?;
    file_count += generate_sqlite_state_stores(target_dir, &node_id, now_ms)?;
    file_count += generate_session_event_streams(target_dir, &node_id, now_ms)?;

    let record = SentinelEndpointRecord {
        node_id,
        label: trimmed_label.to_string(),
        target_path: target_dir.to_string_lossy().into_owned(),
        normalized_key,
        target_path_hash,
        file_count,
        deployed_at_ms: now_ms,
        last_refreshed_at_ms: now_ms,
    };

    records.push(record.clone());
    save_sentinel_endpoints(index_file_path, &records)?;

    Ok(record)
}

/* Refusal of a new decoy workspace because the folder of the stored `record` cannot be checked.
 * A refused spelling only clears once that record is removed, which then touches nothing on disk
 * (`remove_record_of_refused_spelling`) */
fn listed_decoy_refusal(record: &SentinelEndpointRecord, err: PathGuardError) -> SentinelError {
    let listed = format!(
        "The decoy workspace \"{}\" ({})",
        record.label, record.target_path
    );
    SentinelError::Validation(if err.is_refused_spelling() {
        format!(
            "{listed} uses a folder path that SaveThePlan can no longer check, so no other decoy workspace can be created. Remove that decoy workspace first; SaveThePlan then removes only its list entry and deletes no files in its folder"
        )
    } else {
        format!("{listed} cannot be checked, so no other decoy workspace can be created ({err})")
    })
}

pub fn refresh_sentinel_endpoint(
    index_file_path: &Path,
    guard: &ForbiddenRootGuard,
    target_dir: &Path,
) -> Result<SentinelEndpointRecord, SentinelError> {
    let normalized_key = guard.validate_candidate(target_dir)?;
    let mut records = load_sentinel_endpoints(index_file_path)?;

    let record_idx = match listed_record(&records, target_dir, &normalized_key) {
        Some(ListedRecord::Current(idx)) => idx,
        Some(ListedRecord::StaleKey(idx)) => return Err(stale_record_refusal(&records[idx])),
        None => return Err(not_registered()),
    };

    let existing_claim = read_supervisor_claim_lock(target_dir)?.ok_or_else(|| {
        SentinelError::Validation(
            "Decoy workspace folder is missing its claim lock file".to_string(),
        )
    })?;

    if existing_claim.node_id != records[record_idx].node_id {
        return Err(SentinelError::Validation(
            "The claim lock file in this folder belongs to a different decoy workspace".to_string(),
        ));
    }
    ensure_generated_entries_are_plain(target_dir)?;

    let now_ms = Utc::now().timestamp_millis();
    write_supervisor_claim_lock(
        target_dir,
        &existing_claim.node_id,
        &existing_claim.state_hash,
        now_ms,
    )?;

    generate_sqlite_state_stores(target_dir, &existing_claim.node_id, now_ms)?;
    generate_session_event_streams(target_dir, &existing_claim.node_id, now_ms)?;

    records[record_idx].last_refreshed_at_ms = now_ms;
    save_sentinel_endpoints(index_file_path, &records)?;

    Ok(records[record_idx].clone())
}

pub fn remove_sentinel_endpoint(
    index_file_path: &Path,
    guard: &ForbiddenRootGuard,
    target_dir: &Path,
) -> Result<SentinelRemoval, SentinelError> {
    let normalized_key = match guard.validate_candidate(target_dir) {
        Ok(key) => key,
        Err(refusal) if refusal.is_refused_spelling() => {
            return remove_record_of_refused_spelling(index_file_path, target_dir, refusal)
        }
        Err(err) => return Err(err.into()),
    };
    let mut records = load_sentinel_endpoints(index_file_path)?;

    let record_idx = match listed_record(&records, target_dir, &normalized_key) {
        Some(ListedRecord::Current(idx)) => idx,
        /* A record whose stored key no longer matches its folder only loses its list entry */
        Some(ListedRecord::StaleKey(idx)) => return drop_record_at(index_file_path, records, idx),
        None => return Err(not_registered()),
    };

    let record = records[record_idx].clone();
    let computed_path_hash = blake3::hash(normalized_key.as_bytes()).to_hex().to_string();
    if record.target_path_hash != computed_path_hash {
        return Err(SentinelError::Validation(
            "Decoy workspace index entry does not match this folder (path hash mismatch)"
                .to_string(),
        ));
    }

    let target_exists = target_dir.try_exists().map_err(|err| {
        SentinelError::Io(format!("Unable to inspect the decoy workspace: {err}"))
    })?;
    if target_exists {
        let existing_claim = read_supervisor_claim_lock(target_dir)?.ok_or_else(|| {
            SentinelError::Validation(
                "Folder does not contain the claim lock file of this decoy workspace; nothing was deleted"
                    .to_string(),
            )
        })?;

        if existing_claim.node_id != record.node_id {
            return Err(SentinelError::Validation(
                "The claim lock file in this folder belongs to a different decoy workspace; nothing was deleted"
                    .to_string(),
            ));
        }

        /* Deletes only the files this crate generated; user files, junctions and symbolic links
         * stay. Any failure returns before the index is touched, so the record survives and the
         * removal can be retried */
        remove_generated_workspace_files(target_dir)?;
    }

    records.remove(record_idx);
    save_sentinel_endpoints(index_file_path, &records)?;

    Ok(SentinelRemoval::Removed)
}

/// Drops the index record of `target_dir` when its folder cannot be checked: the folder guard
/// refuses its spelling, or the record stored with exactly this spelling carries a key that no
/// longer matches the folder this spelling opens. Nothing on disk is touched, so no guard over the
/// protected folders is needed, and a stored backup target that such a guard refuses cannot keep
/// the record in the list. Returns `Ok(None)` when the removal needs `remove_sentinel_endpoint`
/// instead (the record carries the key of its folder, or no record matches at all).
pub fn remove_unresolved_sentinel_record(
    index_file_path: &Path,
    target_dir: &Path,
) -> Result<Option<SentinelRemoval>, SentinelError> {
    /* Keys do not depend on the protected folders, only overlap checks do */
    let unguarded = ForbiddenRootGuard::new(&[])?;
    match unguarded.validate_candidate(target_dir) {
        Err(refusal) if refusal.is_refused_spelling() => {
            remove_record_of_refused_spelling(index_file_path, target_dir, refusal).map(Some)
        }
        Ok(normalized_key) => {
            let records = load_sentinel_endpoints(index_file_path)?;
            match listed_record(&records, target_dir, &normalized_key) {
                Some(ListedRecord::StaleKey(idx)) => {
                    drop_record_at(index_file_path, records, idx).map(Some)
                }
                _ => Ok(None),
            }
        }
        Err(_) => Ok(None),
    }
}

/// The listed decoy workspace whose folder Windows opens for `target_dir`, typically a path whose
/// own record was just removed from the list only. For a stale `E:\Lab.` record that is the decoy
/// in `E:\Lab`, whose folder must then not be deleted by hand. The existing folder is opened with
/// the path exactly as stored (`fs::canonicalize`), so Windows itself names it, also for a
/// `\\?\GLOBALROOT` or volume spelling the folder guard refuses. Nothing is returned when no
/// folder opens or its name is one the folder guard refuses (a trailing no-break space).
pub fn listed_decoy_opened_by(
    index_file_path: &Path,
    target_dir: &Path,
) -> Result<Option<SentinelEndpointRecord>, SentinelError> {
    let Ok(opened) = fs::canonicalize(target_dir) else {
        return Ok(None);
    };
    let Ok(key) = ForbiddenRootGuard::new(&[])?.validate_candidate(&opened) else {
        return Ok(None);
    };
    Ok(load_sentinel_endpoints(index_file_path)?
        .into_iter()
        .find(|record| record.normalized_key == key))
}

/* A record found for the folder path that the list passes */
enum ListedRecord {
    /// The record carries the key of the folder that the path opens.
    Current(usize),
    /// The record is stored with exactly this path, but under a key that no longer matches the
    /// folder it opens: an earlier version keyed a new folder such as E:\Lab. as spelled
    /// (E:\LAB.), while Windows created it as E:\Lab.
    StaleKey(usize),
}

/* The list passes the stored path of the clicked record, so a record stored with exactly that
 * path is chosen before any record that only carries the same key: removing a stale E:\Lab.
 * record must not remove another decoy that was deployed in E:\Lab later */
fn listed_record(
    records: &[SentinelEndpointRecord],
    target_dir: &Path,
    normalized_key: &str,
) -> Option<ListedRecord> {
    let spelled = target_dir.to_string_lossy();
    if let Some(idx) = records.iter().position(|r| r.target_path == spelled) {
        return Some(if records[idx].normalized_key == normalized_key {
            ListedRecord::Current(idx)
        } else {
            ListedRecord::StaleKey(idx)
        });
    }
    records
        .iter()
        .position(|r| r.normalized_key == normalized_key)
        .map(ListedRecord::Current)
}

/* A record stored before the folder guard refused its spelling can no longer be checked, and a
 * \\?\ one keeps every guard over the decoy folders failing. Its exact stored spelling names it,
 * and only that index record is dropped: nothing on disk is touched. A trimmed comparison could
 * pick the clean record of the same folder, whose own removal would delete its generated files */
fn remove_record_of_refused_spelling(
    index_file_path: &Path,
    target_dir: &Path,
    refusal: PathGuardError,
) -> Result<SentinelRemoval, SentinelError> {
    let records = load_sentinel_endpoints(index_file_path)?;
    let spelled = target_dir.to_string_lossy();
    match records.iter().position(|r| r.target_path == spelled) {
        Some(idx) => drop_record_at(index_file_path, records, idx),
        None => Err(refusal.into()),
    }
}

/* Drops only the index record at `idx`; nothing on disk is touched */
fn drop_record_at(
    index_file_path: &Path,
    mut records: Vec<SentinelEndpointRecord>,
    idx: usize,
) -> Result<SentinelRemoval, SentinelError> {
    records.remove(idx);
    save_sentinel_endpoints(index_file_path, &records)?;
    Ok(SentinelRemoval::IndexRecordOnly)
}

fn not_registered() -> SentinelError {
    SentinelError::Validation("This folder is not registered as a decoy workspace".to_string())
}

/* Refusal of a refresh for a listed record whose stored key no longer matches its folder, with
 * the removal that clears it */
fn stale_record_refusal(record: &SentinelEndpointRecord) -> SentinelError {
    SentinelError::Validation(format!(
        "The decoy workspace \"{}\" ({}) is listed under a folder key that no longer matches its folder, so it cannot be refreshed. Remove that decoy workspace; SaveThePlan then removes only its list entry and deletes no files in its folder",
        record.label, record.target_path
    ))
}

fn ensure_target_is_empty_or_uncreated(dir: &Path) -> Result<(), SentinelError> {
    if !dir.exists() {
        return Ok(());
    }
    if !dir.is_dir() {
        return Err(SentinelError::Validation(
            "Decoy workspace target exists but is not a folder".to_string(),
        ));
    }
    let mut entries = fs::read_dir(dir)?;
    if entries.next().is_some() {
        return Err(SentinelError::Validation(
            "Decoy workspace target folder must be empty or not yet created".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every file the generators write, relative to the decoy workspace root.
    const GENERATED_FILES: [&str; 8] = [
        ".supervisor_claim.lock",
        "cortex_workspace.json",
        "memory/vector_store.db",
        "memory/session_ledger.db",
        "logs/supervisor_events.jsonl",
        "logs/supervisor_runtime.log",
        "models/vector_index_manifest.json",
        "prompts/system_directive.md",
    ];

    struct Sandbox {
        root: PathBuf,
        index_file: PathBuf,
        target_dir: PathBuf,
        guard: ForbiddenRootGuard,
    }

    impl Sandbox {
        fn new(tag: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "cortex_node_test_{tag}_{}",
                Uuid::new_v4().simple()
            ));
            let vault_root = root.join("my_vault");
            fs::create_dir_all(&vault_root).expect("Vault dir failed");
            let guard = ForbiddenRootGuard::new(&[vault_root]).expect("Guard failed");
            Self {
                index_file: root.join("sentinel_endpoints.json"),
                target_dir: root.join("agent_node_alpha"),
                guard,
                root,
            }
        }

        fn deploy(&self, label: &str) -> SentinelEndpointRecord {
            deploy_sentinel_endpoint(&self.index_file, &self.guard, label, &self.target_dir)
                .expect("Deploy failed")
        }

        fn remove(&self) -> Result<SentinelRemoval, SentinelError> {
            remove_sentinel_endpoint(&self.index_file, &self.guard, &self.target_dir)
        }

        fn records(&self) -> Vec<SentinelEndpointRecord> {
            load_sentinel_endpoints(&self.index_file).expect("Load failed")
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn workspace_path(root: &Path, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(root.to_path_buf(), |path, part| path.join(part))
    }

    /// Every non-directory entry below `root`, as sorted relative paths with forward slashes.
    fn files_below(root: &Path) -> Vec<String> {
        let mut files = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(&dir).expect("List failed") {
                let entry = entry.expect("Entry failed");
                let path = entry.path();
                if entry.file_type().expect("File type failed").is_dir() {
                    pending.push(path);
                    continue;
                }
                let parts: Vec<String> = path
                    .strip_prefix(root)
                    .expect("Strip failed")
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                files.push(parts.join("/"));
            }
        }
        files.sort();
        files
    }

    fn sorted_generated_files() -> Vec<String> {
        let mut files: Vec<String> = GENERATED_FILES.iter().map(|f| f.to_string()).collect();
        files.sort();
        files
    }

    #[test]
    fn full_sentinel_deployment_and_removal_lifecycle() {
        let sandbox = Sandbox::new("lifecycle");
        let target_dir = &sandbox.target_dir;

        let deployed = sandbox.deploy("Alpha Node");
        assert_eq!(deployed.label, "Alpha Node");
        assert_eq!(deployed.file_count, GENERATED_FILES.len());
        assert_eq!(files_below(target_dir), sorted_generated_files());

        let refreshed = refresh_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, target_dir)
            .expect("Refresh failed");
        assert!(refreshed.last_refreshed_at_ms >= deployed.deployed_at_ms);
        assert_eq!(files_below(target_dir), sorted_generated_files());

        sandbox.remove().expect("Remove failed");
        assert!(!target_dir.exists());
        assert!(sandbox.records().is_empty());
    }

    #[test]
    fn removal_keeps_a_user_file_in_logs_and_deletes_every_generated_file() {
        let sandbox = Sandbox::new("user_file");
        let target_dir = &sandbox.target_dir;
        sandbox.deploy("Beta Node");

        let user_file = target_dir.join("logs").join("my_notes.txt");
        fs::write(&user_file, "written by the user").expect("User file write failed");

        sandbox.remove().expect("Remove failed");

        assert_eq!(
            fs::read_to_string(&user_file).expect("User file was deleted"),
            "written by the user"
        );
        assert_eq!(files_below(target_dir), ["logs/my_notes.txt"]);
        for relative in GENERATED_FILES {
            assert!(
                !workspace_path(target_dir, relative).exists(),
                "{relative} survived removal"
            );
        }
        assert!(target_dir.join("logs").is_dir());
        for emptied in ["memory", "models", "prompts"] {
            assert!(
                !target_dir.join(emptied).exists(),
                "{emptied} was not removed"
            );
        }
        assert!(sandbox.records().is_empty());
    }

    #[test]
    fn removal_deletes_sqlite_side_files_and_atomic_leftovers_but_not_look_alikes() {
        let sandbox = Sandbox::new("leftovers");
        let target_dir = &sandbox.target_dir;
        sandbox.deploy("Gamma Node");

        for relative in [
            "memory/vector_store.db-journal",
            "memory/session_ledger.db-wal",
            "memory/session_ledger.db-shm",
            "logs/.node_atomic_0123456789abcdef0123456789abcdef",
            "prompts/.node_atomic_fedcba9876543210fedcba9876543210",
        ] {
            fs::write(workspace_path(target_dir, relative), b"leftover")
                .expect("Leftover write failed");
        }
        let root_leftover = target_dir.join(format!(".node_atomic_{}", Uuid::new_v4().simple()));
        fs::write(&root_leftover, b"leftover").expect("Leftover write failed");
        for relative in [
            "models/.node_atomic_notes.txt",
            "memory/vector_store.db.bak",
        ] {
            fs::write(workspace_path(target_dir, relative), b"user data")
                .expect("User file write failed");
        }

        sandbox.remove().expect("Remove failed");

        assert_eq!(
            files_below(target_dir),
            [
                "memory/vector_store.db.bak",
                "models/.node_atomic_notes.txt"
            ]
        );
        assert!(!target_dir.join("logs").exists());
        assert!(!target_dir.join("prompts").exists());
        assert!(sandbox.records().is_empty());
    }

    #[test]
    fn removal_refuses_a_folder_without_the_matching_claim_lock_and_deletes_nothing() {
        let sandbox = Sandbox::new("foreign_claim");
        let target_dir = &sandbox.target_dir;
        let deployed = sandbox.deploy("Delta Node");

        write_supervisor_claim_lock(target_dir, &Uuid::new_v4().to_string(), "foreign", 0)
            .expect("Lock rewrite failed");
        assert!(sandbox.remove().is_err());
        assert_eq!(files_below(target_dir), sorted_generated_files());
        let records = sandbox.records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].node_id, deployed.node_id);

        fs::remove_file(target_dir.join(".supervisor_claim.lock")).expect("Lock delete failed");
        assert!(sandbox.remove().is_err());
        assert_eq!(files_below(target_dir).len(), GENERATED_FILES.len() - 1);
        assert_eq!(sandbox.records().len(), 1);
    }

    #[test]
    fn removal_of_a_missing_folder_only_drops_the_record() {
        let sandbox = Sandbox::new("missing_folder");
        sandbox.deploy("Eta Node");
        fs::remove_dir_all(&sandbox.target_dir).expect("Manual delete failed");

        sandbox.remove().expect("Remove failed");
        assert!(sandbox.records().is_empty());
    }

    #[test]
    fn removal_of_a_record_with_a_refused_spelling_only_drops_that_record() {
        let sandbox = Sandbox::new("stuck_record");
        let target_dir = &sandbox.target_dir;
        sandbox.deploy("Theta Node");
        let other_dir = sandbox.root.join("agent_node_beta");
        let other =
            deploy_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, "Iota", &other_dir)
                .expect("Deploy failed");

        /* Records as older versions stored them: the first decoy respelled through
         * \\?\GLOBALROOT\??\, which still names its folder, a volume GUID path and a relative
         * path */
        let respelled = format!(r"\\?\GLOBALROOT\??\{}", target_dir.display());
        let volume = r"\\?\Volume{12345678-1234-1234-1234-123456789abc}\Vault\x";
        let relative = "agent_node_relative";
        /* A \\?\ path with a '.' name, which no file system opens, aimed at the second decoy */
        let dotted = format!(r"\\?\{}\.\agent_node_beta", sandbox.root.display());
        let mut records = sandbox.records();
        records[0].target_path = respelled.clone();
        for stuck in [volume, relative, dotted.as_str()] {
            let mut record = records[0].clone();
            record.node_id = Uuid::new_v4().to_string();
            record.target_path = stuck.to_string();
            record.normalized_key = stuck.to_ascii_uppercase();
            records.push(record);
        }
        save_sentinel_endpoints(&sandbox.index_file, &records).expect("Save failed");

        /* Such a record keeps the sibling guard of every new decoy workspace failing, and the
         * refusal names that record, not the folder being deployed */
        let gamma_dir = sandbox.root.join("agent_node_gamma");
        let refusal =
            deploy_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, "Kappa", &gamma_dir)
                .expect_err("Deploy must fail while a record cannot be checked");
        let text = refusal.to_string();
        assert!(matches!(refusal, SentinelError::Validation(_)), "{text}");
        assert!(
            text.contains(&format!("\"Theta Node\" ({respelled})")),
            "{text}"
        );
        assert!(text.contains("Remove that decoy workspace first"), "{text}");
        assert!(!text.contains(&gamma_dir.display().to_string()), "{text}");
        assert!(!gamma_dir.exists());

        for stuck in [volume, relative, dotted.as_str(), respelled.as_str()] {
            let removal =
                remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, stuck.as_ref())
                    .expect("Remove failed");
            assert_eq!(removal, SentinelRemoval::IndexRecordOnly, "{stuck}");
        }
        let remaining = sandbox.records();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].node_id, other.node_id);
        assert_eq!(files_below(target_dir), sorted_generated_files());
        assert_eq!(files_below(&other_dir), sorted_generated_files());

        /* Windows itself names the folder a refused spelling opens: the removal notice can tell
         * that a GLOBALROOT path reaches the folder of a decoy that is still listed */
        assert!(listed_decoy_opened_by(&sandbox.index_file, volume.as_ref())
            .expect("Lookup failed")
            .is_none());
        if cfg!(windows) {
            let other_respelled = format!(r"\\?\GLOBALROOT\??\{}", other_dir.display());
            assert_eq!(
                listed_decoy_opened_by(&sandbox.index_file, other_respelled.as_ref())
                    .expect("Lookup failed")
                    .map(|record| record.node_id),
                Some(other.node_id.clone())
            );
        }

        /* A refused spelling that no record names is still refused */
        assert!(matches!(
            remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, volume.as_ref()),
            Err(SentinelError::Guard(PathGuardError::UnsupportedPathPrefix))
        ));
        if cfg!(windows) {
            assert!(matches!(
                remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, dotted.as_ref()),
                Err(SentinelError::Guard(PathGuardError::VerbatimDotName))
            ));
        }

        /* Deploying works again, and every other removal is unchanged */
        deploy_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, "Kappa", &gamma_dir)
            .expect("Deploy failed");
        for dir in [&other_dir, &gamma_dir] {
            let removal = remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, dir)
                .expect("Remove failed");
            assert_eq!(removal, SentinelRemoval::Removed);
            assert!(!dir.exists());
        }
        assert!(sandbox.records().is_empty());
    }

    #[test]
    fn removal_of_a_padded_record_only_drops_that_record_and_never_its_clean_twin() {
        let sandbox = Sandbox::new("padded_record");
        let target_dir = &sandbox.target_dir;
        let clean = sandbox.deploy("Mu Node");
        let gamma_dir = sandbox.root.join("agent_node_gamma");

        /* Hand edited copies of the record whose folder path carries blanks: the guard would
         * judge the trimmed folder, while files would be written to the stored spelling. Each
         * copy comes after the clean record, which a trimmed comparison would pick first */
        for (label, padded) in [
            ("Mu Twin", format!("{}\u{a0}", target_dir.display())),
            ("Mu Shadow", format!(" {}", target_dir.display())),
        ] {
            let mut records = sandbox.records();
            let mut twin = records[0].clone();
            twin.node_id = Uuid::new_v4().to_string();
            twin.label = label.to_string();
            twin.target_path = padded.clone();
            records.push(twin);
            save_sentinel_endpoints(&sandbox.index_file, &records).expect("Save failed");

            let refusal =
                deploy_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, "Nu", &gamma_dir)
                    .expect_err("Deploy must fail while a record cannot be checked");
            let text = refusal.to_string();
            assert!(text.contains(&format!("\"{label}\" ({padded})")), "{text}");
            assert!(text.contains("Remove that decoy workspace first"), "{text}");
            assert!(!gamma_dir.exists());

            let removal =
                remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, padded.as_ref())
                    .expect("Remove failed");
            assert_eq!(removal, SentinelRemoval::IndexRecordOnly, "{padded:?}");
            let remaining = sandbox.records();
            assert_eq!(remaining.len(), 1, "{padded:?}");
            assert_eq!(remaining[0].node_id, clean.node_id, "{padded:?}");
            assert_eq!(files_below(target_dir), sorted_generated_files());
            /* Windows keeps these blanks, so the padded path opens no listed folder */
            assert!(
                listed_decoy_opened_by(&sandbox.index_file, padded.as_ref())
                    .expect("Lookup failed")
                    .is_none(),
                "{padded:?}"
            );

            /* A padded spelling that no record names is still refused */
            assert!(matches!(
                remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, padded.as_ref()),
                Err(SentinelError::Guard(PathGuardError::PaddedPath))
            ));
            assert_eq!(sandbox.records().len(), 1, "{padded:?}");
        }
        /* Windows drops a trailing space of the last name, so that path opens the clean folder */
        if cfg!(windows) {
            let spaced = format!("{} ", target_dir.display());
            assert_eq!(
                listed_decoy_opened_by(&sandbox.index_file, spaced.as_ref())
                    .expect("Lookup failed")
                    .map(|record| record.node_id),
                Some(clean.node_id.clone())
            );
        }

        assert_eq!(
            sandbox.remove().expect("Remove failed"),
            SentinelRemoval::Removed
        );
        assert!(!target_dir.exists());
        assert!(sandbox.records().is_empty());
    }

    #[test]
    fn refusal_of_a_listed_decoy_names_it_and_suggests_removal_only_for_a_refused_spelling() {
        let record = SentinelEndpointRecord {
            node_id: Uuid::new_v4().to_string(),
            label: "Lambda".to_string(),
            target_path: r"E:\Decoys\Lambda".to_string(),
            normalized_key: r"E:\DECOYS\LAMBDA".to_string(),
            target_path_hash: String::new(),
            file_count: 0,
            deployed_at_ms: 0,
            last_refreshed_at_ms: 0,
        };
        let named = r#"The decoy workspace "Lambda" (E:\Decoys\Lambda)"#;

        let spelling = listed_decoy_refusal(&record, PathGuardError::RelativePathForbidden);
        let text = spelling.to_string();
        assert!(matches!(spelling, SentinelError::Validation(_)), "{text}");
        assert!(text.contains(named), "{text}");
        assert!(text.contains("Remove that decoy workspace first"), "{text}");

        let unreachable = PathGuardError::IoResolutionFailed("Path has no valid root".to_string());
        let text = listed_decoy_refusal(&record, unreachable).to_string();
        assert!(
            text.contains(&format!("{named} cannot be checked")),
            "{text}"
        );
        assert!(text.contains("Path has no valid root"), "{text}");
        assert!(!text.contains("Remove"), "{text}");
    }

    #[test]
    fn deploy_refuses_a_folder_name_that_windows_rewrites_and_creates_nothing() {
        let sandbox = Sandbox::new("rewritten_name");
        for name in ["Lab.", "Lab..", r"Lab .\x", r"Lab \x", r"Lab.\x"] {
            let target = sandbox.root.join(name);
            let refusal =
                deploy_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, "Lab", &target)
                    .expect_err("Deploy must refuse a name that Windows rewrites");
            assert!(
                matches!(
                    refusal,
                    SentinelError::Guard(PathGuardError::RewrittenFolderName)
                ),
                "{name}: {refusal}"
            );
        }
        let created: Vec<String> = fs::read_dir(&sandbox.root)
            .expect("List failed")
            .map(|entry| entry.expect("Entry failed").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| name.starts_with("Lab"))
            .collect();
        assert!(created.is_empty(), "{created:?}");
        assert!(sandbox.records().is_empty());

        sandbox.deploy("Plain Node");
        assert_eq!(files_below(&sandbox.target_dir), sorted_generated_files());
    }

    /* An earlier version keyed a new folder such as E:\Lab. as spelled (E:\LAB.), while Windows
     * created it as E:\Lab, whose key the stored one never matches again */
    #[cfg(windows)]
    #[test]
    fn removal_of_a_record_keyed_by_a_rewritten_name_only_drops_that_record() {
        let sandbox = Sandbox::new("rewritten_key");
        let lab_dir = sandbox.root.join("Lab");
        let deployed =
            deploy_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, "Lab Node", &lab_dir)
                .expect("Deploy failed");
        let stored = format!("{}.", lab_dir.display());
        let mut stuck = deployed.clone();
        stuck.target_path = stored.clone();
        stuck.normalized_key = format!("{}.", deployed.normalized_key);
        stuck.target_path_hash = blake3::hash(stuck.normalized_key.as_bytes())
            .to_hex()
            .to_string();
        save_sentinel_endpoints(&sandbox.index_file, std::slice::from_ref(&stuck))
            .expect("Save failed");
        let stored_path = Path::new(&stored);

        /* Refreshing names the record and the removal that clears it */
        let refusal = refresh_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, stored_path)
            .expect_err("Refresh must fail");
        let text = refusal.to_string();
        assert!(matches!(refusal, SentinelError::Validation(_)), "{text}");
        assert!(text.contains(&format!("\"Lab Node\" ({stored})")), "{text}");
        assert!(text.contains("Remove that decoy workspace"), "{text}");
        let unregistered = refresh_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, &lab_dir)
            .expect_err("Refresh must fail")
            .to_string();
        assert!(unregistered.contains("not registered"), "{unregistered}");

        /* The guarded removal and the one decided before any guard is built both drop only the
         * record and leave the files in E:\Lab */
        assert_eq!(
            remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, stored_path)
                .expect("Remove failed"),
            SentinelRemoval::IndexRecordOnly
        );
        assert!(sandbox.records().is_empty());
        assert_eq!(files_below(&lab_dir), sorted_generated_files());

        save_sentinel_endpoints(&sandbox.index_file, std::slice::from_ref(&stuck))
            .expect("Save failed");
        assert_eq!(
            remove_unresolved_sentinel_record(&sandbox.index_file, stored_path)
                .expect("Remove failed"),
            Some(SentinelRemoval::IndexRecordOnly)
        );
        assert!(sandbox.records().is_empty());
        assert_eq!(files_below(&lab_dir), sorted_generated_files());
    }

    /* The list passes the stored path of the clicked record. A stale E:\Lab. record opens the
     * folder of a decoy deployed in E:\Lab later and now gets its key, so only the exact stored
     * path tells the two records apart */
    #[cfg(windows)]
    #[test]
    fn removal_of_a_stale_record_never_removes_the_decoy_in_the_folder_it_opens() {
        let sandbox = Sandbox::new("stale_twin");
        let lab_dir = sandbox.root.join("Lab");
        let healthy =
            deploy_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, "Lab Node", &lab_dir)
                .expect("Deploy failed");
        let stored = format!("{}.", lab_dir.display());
        let stored_path = Path::new(&stored);
        assert_eq!(
            normalize_windows_path(stored_path).expect("Key failed"),
            healthy.normalized_key
        );
        let mut stale = healthy.clone();
        stale.node_id = Uuid::new_v4().to_string();
        stale.label = "Lab Twin".to_string();
        stale.target_path = stored.clone();
        stale.normalized_key = format!("{}.", healthy.normalized_key);
        stale.target_path_hash = blake3::hash(stale.normalized_key.as_bytes())
            .to_hex()
            .to_string();
        let both = [healthy.clone(), stale.clone()];
        let only_the_healthy_decoy_is_left = || {
            let remaining = sandbox.records();
            assert_eq!(remaining.len(), 1);
            assert_eq!(remaining[0].node_id, healthy.node_id);
            assert_eq!(files_below(&lab_dir), sorted_generated_files());
        };

        /* The removal decided before any guard is built and the guarded one both drop only the
         * stale record */
        save_sentinel_endpoints(&sandbox.index_file, &both).expect("Save failed");
        assert_eq!(
            remove_unresolved_sentinel_record(&sandbox.index_file, stored_path)
                .expect("Remove failed"),
            Some(SentinelRemoval::IndexRecordOnly)
        );
        only_the_healthy_decoy_is_left();
        /* The removal notice then names the decoy in E:\Lab, whose folder must stay */
        assert_eq!(
            listed_decoy_opened_by(&sandbox.index_file, stored_path)
                .expect("Lookup failed")
                .map(|record| record.node_id),
            Some(healthy.node_id.clone())
        );

        save_sentinel_endpoints(&sandbox.index_file, &both).expect("Save failed");
        assert_eq!(
            remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, stored_path)
                .expect("Remove failed"),
            SentinelRemoval::IndexRecordOnly
        );
        only_the_healthy_decoy_is_left();

        /* Refreshing the stale record names it, and the decoy in E:\Lab still refreshes */
        save_sentinel_endpoints(&sandbox.index_file, &both).expect("Save failed");
        let refusal = refresh_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, stored_path)
            .expect_err("Refresh must fail");
        let text = refusal.to_string();
        assert!(text.contains(&format!("\"Lab Twin\" ({stored})")), "{text}");
        let refreshed = refresh_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, &lab_dir)
            .expect("Refresh failed");
        assert_eq!(refreshed.node_id, healthy.node_id);

        /* Removing the decoy in E:\Lab deletes its files and leaves the stale record listed */
        assert_eq!(
            remove_unresolved_sentinel_record(&sandbox.index_file, &lab_dir).expect("Check failed"),
            None
        );
        assert_eq!(
            remove_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, &lab_dir)
                .expect("Remove failed"),
            SentinelRemoval::Removed
        );
        assert!(!lab_dir.exists());
        let remaining = sandbox.records();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].node_id, stale.node_id);
        assert_eq!(
            remove_unresolved_sentinel_record(&sandbox.index_file, stored_path)
                .expect("Remove failed"),
            Some(SentinelRemoval::IndexRecordOnly)
        );
        assert!(sandbox.records().is_empty());
    }

    #[test]
    fn removal_decided_before_the_guard_leaves_every_checkable_record_to_it() {
        let sandbox = Sandbox::new("unresolved");
        let target_dir = &sandbox.target_dir;
        let clean = sandbox.deploy("Xi Node");

        /* A folder whose key a record carries, and one that no record names */
        for folder in [target_dir.clone(), sandbox.root.join("agent_node_unknown")] {
            assert_eq!(
                remove_unresolved_sentinel_record(&sandbox.index_file, &folder)
                    .expect("Check failed"),
                None,
                "{}",
                folder.display()
            );
        }
        assert_eq!(sandbox.records().len(), 1);
        assert_eq!(files_below(target_dir), sorted_generated_files());

        /* A padded copy of the record goes without any guard, and the clean record stays */
        let padded = format!("{}\u{a0}", target_dir.display());
        let mut records = sandbox.records();
        let mut twin = records[0].clone();
        twin.node_id = Uuid::new_v4().to_string();
        twin.target_path = padded.clone();
        records.push(twin);
        save_sentinel_endpoints(&sandbox.index_file, &records).expect("Save failed");
        assert_eq!(
            remove_unresolved_sentinel_record(&sandbox.index_file, padded.as_ref())
                .expect("Remove failed"),
            Some(SentinelRemoval::IndexRecordOnly)
        );
        let remaining = sandbox.records();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].node_id, clean.node_id);
        assert_eq!(files_below(target_dir), sorted_generated_files());

        /* A refused spelling that no record names is still refused */
        assert!(matches!(
            remove_unresolved_sentinel_record(&sandbox.index_file, padded.as_ref()),
            Err(SentinelError::Guard(PathGuardError::PaddedPath))
        ));

        assert_eq!(
            sandbox.remove().expect("Remove failed"),
            SentinelRemoval::Removed
        );
        assert!(!target_dir.exists());
        assert!(sandbox.records().is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn locked_generated_file_fails_removal_and_keeps_the_record_for_a_retry() {
        use std::os::windows::fs::OpenOptionsExt;

        let sandbox = Sandbox::new("locked_file");
        let target_dir = &sandbox.target_dir;
        let deployed = sandbox.deploy("Epsilon Node");

        /* share_mode(0) denies every other open of the file, including the delete the removal
         * needs; the short retry rides out a scanner that may still hold the new file open */
        let locked_path = workspace_path(target_dir, "logs/supervisor_runtime.log");
        let mut exclusive = None;
        for _ in 0..50 {
            match fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&locked_path)
            {
                Ok(file) => {
                    exclusive = Some(file);
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
            }
        }
        let exclusive = exclusive.expect("Unable to open the generated file exclusively");

        let err = sandbox
            .remove()
            .expect_err("Removal must fail while a generated file is locked");
        assert!(err.to_string().contains("supervisor_runtime.log"), "{err}");
        let records = sandbox.records();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].node_id, deployed.node_id);
        assert!(target_dir.join(".supervisor_claim.lock").is_file());
        assert!(locked_path.is_file());

        drop(exclusive);
        sandbox.remove().expect("Retry after unlocking failed");
        assert!(!target_dir.exists());
        assert!(sandbox.records().is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn removal_never_follows_a_junction_planted_in_place_of_a_generated_folder() {
        let sandbox = Sandbox::new("junction");
        let target_dir = &sandbox.target_dir;
        let outside = sandbox.root.join("user_documents");
        fs::create_dir_all(&outside).expect("Outside dir failed");
        fs::write(outside.join("supervisor_events.jsonl"), "user data")
            .expect("Outside write failed");
        fs::write(outside.join("notes.txt"), "user notes").expect("Outside write failed");

        sandbox.deploy("Zeta Node");
        let logs_dir = target_dir.join("logs");
        fs::remove_dir_all(&logs_dir).expect("Removing the generated logs folder failed");
        let mklink = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&logs_dir)
            .arg(&outside)
            .output()
            .expect("Unable to run cmd.exe");
        assert!(
            mklink.status.success(),
            "mklink /J failed: {} {}",
            String::from_utf8_lossy(&mklink.stdout),
            String::from_utf8_lossy(&mklink.stderr)
        );
        let is_link = |path: &Path| {
            fs::symlink_metadata(path)
                .map(|meta| meta.file_type().is_symlink())
                .unwrap_or(false)
        };
        assert!(is_link(&logs_dir));

        assert!(
            refresh_sentinel_endpoint(&sandbox.index_file, &sandbox.guard, target_dir).is_err(),
            "Refresh must not write through a planted junction"
        );
        sandbox.remove().expect("Remove failed");

        assert_eq!(
            fs::read_to_string(outside.join("supervisor_events.jsonl")).expect("Outside file lost"),
            "user data"
        );
        assert_eq!(
            fs::read_to_string(outside.join("notes.txt")).expect("Outside file lost"),
            "user notes"
        );
        assert!(is_link(&logs_dir), "The planted junction was deleted");
        for relative in GENERATED_FILES.iter().filter(|r| !r.starts_with("logs/")) {
            assert!(
                !workspace_path(target_dir, relative).exists(),
                "{relative} survived removal"
            );
        }
        assert!(target_dir.is_dir());
        assert!(sandbox.records().is_empty());

        fs::remove_dir(&logs_dir).expect("Removing the junction failed");
    }
}

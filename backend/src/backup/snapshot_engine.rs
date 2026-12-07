// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Incremental multi path snapshot engine with online SQLite backup and post write BLAKE3 verification.

use crate::backup::hasher::{compute_manifest_blake3, hash_file_blake3};
use crate::db::backups_repo::{
    get_backup_target_by_id, get_latest_verified_snapshot, get_target_file_hashes,
    list_enabled_backup_targets, list_snapshots_for_target, mark_backup_target_status,
    record_snapshot_and_prune,
};
use crate::domain::models::{
    BackupFileHashRecord, BackupSnapshot, BackupTarget, BackupTargetStatus, SnapshotManifest,
    SnapshotManifestFileItem,
};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::atomic_io::write_string_atomically;
use chrono::Utc;
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags};
use savetheplan_sentinel::PathGuardError;
use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::thread;
use std::time::{Duration, SystemTime};
use uuid::Uuid;
use walkdir::WalkDir;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

const COPY_CHUNK_BYTES: usize = 65_536;
const SNAPSHOT_FOLDER_PREFIX: &str = "snap_";
const SQLITE_STAGING_FOLDER_NAME: &str = "backup_staging";
const LEGACY_TEMP_STAGING_PREFIX: &str = "stp_sql_stage_";
const STALE_STAGING_MIN_AGE: Duration = Duration::from_secs(60 * 60);
const STAGE_SOURCE_BUSY_TIMEOUT: Duration = Duration::from_millis(5_000);
const STAGE_STEP_RETRY_LIMIT: u32 = 3;

/// Everything a run needs from the session, captured while the session lock is held.
struct PreparedSnapshotRun {
    target: BackupTarget,
    active_vault_dir: PathBuf,
    prior_hashes: HashMap<String, BackupFileHashRecord>,
    prev_snapshot_folder: Option<String>,
}

/// Private per run folder (`<AppData config>\backup_staging\<uuid>`) holding the staged SQLite
/// copy. Dropping it deletes the folder, so every return and error path removes the plaintext copy.
struct SqliteStagingDir {
    path: PathBuf,
}

impl SqliteStagingDir {
    fn create(app_config_dir: &Path) -> Result<Self, AppError> {
        let path = app_config_dir
            .join(SQLITE_STAGING_FOLDER_NAME)
            .join(Uuid::new_v4().simple().to_string());
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }
}

impl Drop for SqliteStagingDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/* Attempts of one run while the vault keeps changing underneath it */
const MAX_CONSISTENT_SNAPSHOT_ATTEMPTS: u32 = 3;

pub fn run_snapshot_for_target(
    state: &AppState,
    target_id: &str,
    fail_if_already_running: bool,
) -> Result<Option<BackupSnapshot>, AppError> {
    if state.is_shutting_down() {
        return Ok(None);
    }

    let Some(_lease) = state.try_acquire_backup_lease(target_id) else {
        if fail_if_already_running {
            return Err(AppError::Validation(
                "A backup snapshot is already running for this target".to_string(),
            ));
        }
        return Ok(None);
    };

    /* The staged index is a plaintext copy of the whole database: keep it inside the AppData
    config folder, a protected root of every ForbiddenRootGuard (so no backup target, sentinel
    node or vault can overlap it), instead of the shared %TEMP% folder */
    let stage_dir = match SqliteStagingDir::create(state.app_config_dir()) {
        Ok(stage_dir) => stage_dir,
        Err(err) => {
            /* Every failed run shows on the target's card, also one that never started copying */
            mark_run_failed(state, target_id, &err);
            return Err(err);
        }
    };
    /* The index copy is taken first and the vault files are read afterwards, without holding
    the session lock (a long copy must not block the UI). A save in between would leave the
    snapshot with an index older than its files, so a run that saw a vault write is taken again,
    a few times at most; the last attempt is kept either way, as a slightly mixed snapshot is
    still better than none */
    let mut attempt: u32 = 1;
    let (target, snapshots_base_dir, current_snapshot_dir, copy_outcome) = loop {
        let generation_before = state.vault_write_generation();
        let staged_db_path = stage_dir.path.join(format!("savetheplan_{attempt}.db"));

        let PreparedSnapshotRun {
            target,
            active_vault_dir,
            prior_hashes,
            prev_snapshot_folder,
        } = match prepare_target_and_stage_sqlite(state, target_id, &staged_db_path) {
            Ok(prepared) => prepared,
            Err(err) => {
                /* Never leave the target in the running state after a failed preparation */
                mark_run_failed(state, target_id, &err);
                return Err(err);
            }
        };

        let created_at = Utc::now().timestamp_millis();
        let snapshot_id = format!("snp_{}", Uuid::new_v4().simple());
        let snapshot_folder_name = format!("snap_{created_at}_{}", &snapshot_id[4..12]);
        let target_root = PathBuf::from(&target.target_path);
        let snapshots_base_dir = target_root.join("snapshots");
        let current_snapshot_dir = snapshots_base_dir.join(&snapshot_folder_name);

        let copy_outcome = execute_incremental_copy_and_verify_cancellable(
            &active_vault_dir,
            &staged_db_path,
            &snapshots_base_dir,
            &current_snapshot_dir,
            &snapshot_id,
            &target.id,
            &snapshot_folder_name,
            created_at,
            &prior_hashes,
            prev_snapshot_folder.as_deref(),
            Some(state.cancel_flag()),
        );
        let _ = fs::remove_file(&staged_db_path);

        let vault_changed = state.vault_write_generation() != generation_before;
        if vault_changed
            && copy_outcome.is_ok()
            && attempt < MAX_CONSISTENT_SNAPSHOT_ATTEMPTS
            && !state.is_shutting_down()
        {
            remove_snapshot_dir(&current_snapshot_dir);
            attempt += 1;
            continue;
        }
        break (
            target,
            snapshots_base_dir,
            current_snapshot_dir,
            copy_outcome,
        );
    };

    /* The staged copy is not needed any more: delete it before going back to the database */
    drop(stage_dir);

    match copy_outcome {
        Ok((completed_snapshot, updated_hash_records)) => {
            let recorded = {
                let mut session = state.lock_session();
                record_snapshot_and_prune(
                    &mut session.db,
                    &completed_snapshot,
                    &updated_hash_records,
                    target.max_snapshots as usize,
                )
                .map(|pruned| {
                    let retained: Result<Vec<String>, AppError> =
                        list_snapshots_for_target(&session.db, &target.id, 500).map(|kept| {
                            kept.into_iter()
                                .map(|snap| snap.snapshot_folder_name)
                                .collect()
                        });
                    (pruned, retained)
                })
            };
            /* The session lock is released here, mark_run_failed takes it again */
            let (pruned_folders, retained_folders) = match recorded {
                Ok(recorded) => recorded,
                Err(err) => {
                    /* The transaction rolled back, so no row names the copied folder. It stays on
                    the target (no later run reuses or prunes it), and the target must not stay in
                    the running state */
                    mark_run_failed(state, target_id, &err);
                    return Err(err);
                }
            };

            /* Without the retained list a pruned name cannot be proven unused: keep the folders */
            if let Ok(retained) = retained_folders {
                remove_pruned_snapshot_folders(&snapshots_base_dir, &pruned_folders, &retained);
            }

            Ok(Some(completed_snapshot))
        }
        Err(err) => {
            if current_snapshot_dir.exists() {
                remove_snapshot_dir(&current_snapshot_dir);
            }
            if state.is_shutting_down() {
                mark_run_idle_on_shutdown(state, target_id);
                return Ok(None);
            }
            mark_run_failed(state, target_id, &err);
            Err(err)
        }
    }
}

fn mark_run_idle_on_shutdown(state: &AppState, target_id: &str) {
    if let Some(session) = state.0.session.try_lock_for(Duration::from_millis(120)) {
        let _ = mark_backup_target_status(&session.db, target_id, BackupTargetStatus::Idle, "");
    }
}

fn mark_run_failed(state: &AppState, target_id: &str, err: &AppError) {
    let session = state.lock_session();
    let _ = mark_backup_target_status(
        &session.db,
        target_id,
        BackupTargetStatus::Failed,
        &err.to_string(),
    );
}

/// Runs every enabled target, oldest first. A failing target, for example one on an unplugged
/// drive, does not stop the batch: its failure is recorded on its card and the next target runs.
/// Returns the completed snapshots, or once every target ran, an error that names each failed
/// target with its reason. A target whose snapshot is already running is skipped.
pub fn run_all_enabled_backups(state: &AppState) -> Result<Vec<BackupSnapshot>, AppError> {
    let targets: Vec<(String, String)> = {
        let session = state.lock_session();
        list_enabled_backup_targets(&session.db)?
            .into_iter()
            .map(|t| (t.id, t.label))
            .collect()
    };

    let mut completed = Vec::new();
    let mut failures = Vec::new();
    for (tid, label) in &targets {
        if state.is_shutting_down() {
            break;
        }
        match run_snapshot_for_target(state, tid, false) {
            Ok(Some(snap)) => completed.push(snap),
            Ok(None) => {}
            /* run_snapshot_for_target has put the failure on the target's card already */
            Err(err) => failures.push(format!("{label}: {err}")),
        }
    }

    if failures.is_empty() {
        return Ok(completed);
    }
    Err(AppError::Storage(format!(
        "Backup failed for {} of {} enabled targets ({} completed). {}",
        failures.len(),
        targets.len(),
        completed.len(),
        failures.join("; ")
    )))
}

fn prepare_target_and_stage_sqlite(
    state: &AppState,
    target_id: &str,
    staged_db_path: &Path,
) -> Result<PreparedSnapshotRun, AppError> {
    /* Hold the session lock only for the quick reads; the page copy runs without it */
    let (prepared, live_db_path) = {
        let session = state.lock_session();
        let target = get_backup_target_by_id(&session.db, target_id)?;

        let guard = state.build_guard_for_backup_target(&session, Some(target_id))?;
        let target_root = Path::new(&target.target_path);
        let refusal = |err: PathGuardError| {
            crate::error::folder_guard_refusal("Backup target", target_root, &err)
        };
        guard.validate_candidate(target_root).map_err(refusal)?;
        /* The guard resolves the folder itself, while the snapshots are written below it: for a
        last name whose trailing dots or spaces Windows drops only when nothing follows it (a
        stored E:\Backups..) these are two folders. Every new path must use plain names, a stored
        E:\Backups. still names one folder both ways and keeps working */
        if crate::state::folder_opened_below_if_different(target_root).is_some() {
            return Err(refusal(PathGuardError::RewrittenFolderName));
        }

        mark_backup_target_status(&session.db, target_id, BackupTargetStatus::Running, "")?;

        let prior_hashes = get_target_file_hashes(&session.db, target_id)?;
        let prev_snapshot_folder =
            get_latest_verified_snapshot(&session.db, target_id)?.map(|s| s.snapshot_folder_name);
        let prepared = PreparedSnapshotRun {
            target,
            active_vault_dir: session.bootstrap.active_vault_dir.clone(),
            prior_hashes,
            prev_snapshot_folder,
        };

        if !connection_uses_wal(&session.db) {
            /* Rollback journal mode (WAL could not be enabled on this volume): a long read on a
            second connection would make UI writes fail with SQLITE_BUSY, so keep copying
            through the session connection while the lock is held, exactly as before */
            stage_consistent_sqlite_copy(&session.db, staged_db_path)?;
            return Ok(prepared);
        }
        (prepared, session.bootstrap.sqlite_index_path())
    };

    /* The index path cannot change underneath this copy: the per target lease rules out a
    second run of this target, and relocate_vault_root refuses to start while any backup lease
    is held. It checks the leases while holding the session lock, and this run took its lease
    before it locked the session above, so a relocation either saw the lease and refused, or
    finished before the paths above were read. */
    let source = open_snapshot_source_connection(&live_db_path)?;
    let staged = stage_consistent_sqlite_copy(&source, staged_db_path);
    /* Release the second handle on the live index before the staged file is hashed and copied */
    drop(source);
    staged?;
    Ok(prepared)
}

fn connection_uses_wal(conn: &Connection) -> bool {
    conn.query_row("PRAGMA journal_mode", [], |row| row.get::<_, String>(0))
        .map(|mode| mode.eq_ignore_ascii_case("wal"))
        .unwrap_or(false)
}

/// Second connection to the live index, used only as the source of the staging copy. In WAL mode
/// its read transaction and the UI connection's writes never block each other.
fn open_snapshot_source_connection(db_path: &Path) -> Result<Connection, AppError> {
    /* No SQLITE_OPEN_CREATE: a missing index fails instead of being recreated empty, and
    query_only rejects any write through this handle. Read write open flags keep WAL shared
    memory access as reliable as for the main connection. */
    let source = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    source.busy_timeout(STAGE_SOURCE_BUSY_TIMEOUT)?;
    source.execute_batch("PRAGMA query_only = ON;")?;
    Ok(source)
}

/// Copies `source` into a new database file with the online backup API in one
/// `sqlite3_backup_step(-1)`: every page is read inside a single read transaction, so the copy is
/// a consistent point in time snapshot even while the UI keeps committing, and unlike small steps
/// it can never be restarted by those commits. The backup API is used rather than `VACUUM INTO`
/// because VACUUM INTO is rejected on a `query_only` connection and has to rebuild every table and
/// index, while the page copy reproduces the file exactly (schema version, user_version, FTS5
/// shadow tables). The destination is a fresh rollback journal database whose connection is closed
/// before returning, so the staged file is complete and self-contained (no -wal or -shm files) and
/// no handle blocks hashing, copying or deleting it on Windows.
fn stage_consistent_sqlite_copy(
    source: &Connection,
    staged_db_path: &Path,
) -> Result<(), AppError> {
    let mut dest_conn = Connection::open(staged_db_path)?;
    {
        let online_backup = Backup::new(source, &mut dest_conn)?;
        let mut retries = 0;
        loop {
            match online_backup.step(-1)? {
                StepResult::Done => break,
                /* Busy or Locked even after the source connection's busy timeout */
                _ if retries < STAGE_STEP_RETRY_LIMIT => {
                    retries += 1;
                    thread::sleep(Duration::from_millis(250));
                }
                _ => {
                    return Err(AppError::Database(
                        "The SQLite index stayed busy while staging the backup copy".to_string(),
                    ));
                }
            }
        }
    }
    dest_conn.close().map_err(|(_, err)| AppError::from(err))
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn execute_incremental_copy_and_verify(
    active_vault_dir: &Path,
    staged_db_path: &Path,
    snapshots_base_dir: &Path,
    current_snapshot_dir: &Path,
    snapshot_id: &str,
    target_id: &str,
    snapshot_folder_name: &str,
    created_at_ms: i64,
    prior_hashes: &HashMap<String, BackupFileHashRecord>,
    prev_snapshot_folder: Option<&str>,
) -> Result<(BackupSnapshot, Vec<BackupFileHashRecord>), AppError> {
    execute_incremental_copy_and_verify_cancellable(
        active_vault_dir,
        staged_db_path,
        snapshots_base_dir,
        current_snapshot_dir,
        snapshot_id,
        target_id,
        snapshot_folder_name,
        created_at_ms,
        prior_hashes,
        prev_snapshot_folder,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn execute_incremental_copy_and_verify_cancellable(
    active_vault_dir: &Path,
    staged_db_path: &Path,
    snapshots_base_dir: &Path,
    current_snapshot_dir: &Path,
    snapshot_id: &str,
    target_id: &str,
    snapshot_folder_name: &str,
    created_at_ms: i64,
    prior_hashes: &HashMap<String, BackupFileHashRecord>,
    prev_snapshot_folder: Option<&str>,
    cancel_flag: Option<&AtomicBool>,
) -> Result<(BackupSnapshot, Vec<BackupFileHashRecord>), AppError> {
    let ensure_not_cancelled = || -> Result<(), AppError> {
        if cancel_flag.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(AppError::Storage(
                "Backup interrupted by application shutdown".to_string(),
            ));
        }
        Ok(())
    };

    ensure_not_cancelled()?;
    fs::create_dir_all(current_snapshot_dir)?;

    let mut source_items: Vec<(String, PathBuf)> = Vec::new();
    /* "notes" holds the floating notes (schema v8): their mirror files and images */
    for subfolder in ["projects", "attachments", "notes"] {
        let dir = active_vault_dir.join(subfolder);
        if dir.exists() {
            for entry_res in WalkDir::new(&dir).follow_links(false) {
                let entry = entry_res.map_err(|e| AppError::Storage(e.to_string()))?;
                if entry.file_type().is_file() {
                    let fname = entry.file_name().to_string_lossy();
                    if fname.ends_with(".tmp") {
                        continue;
                    }
                    let rel = entry
                        .path()
                        .strip_prefix(active_vault_dir)
                        .map_err(|e| AppError::Storage(e.to_string()))?
                        .to_string_lossy()
                        .replace('\\', "/");
                    source_items.push((rel, entry.path().to_path_buf()));
                }
            }
        }
    }

    source_items.push((
        "index/savetheplan.db".to_string(),
        staged_db_path.to_path_buf(),
    ));
    source_items.sort_by(|a, b| a.0.cmp(&b.0));

    let mut files_copied_count: usize = 0;
    let mut files_reused_count: usize = 0;
    let mut total_bytes: u64 = 0;
    let mut manifest_items: Vec<SnapshotManifestFileItem> = Vec::with_capacity(source_items.len());
    let mut db_hash_records: Vec<BackupFileHashRecord> = Vec::with_capacity(source_items.len());

    /* The previous folder name comes from the database: reuse nothing unless it is a plain
    snap_* child of this target's snapshots folder */
    let prev_snapshot_dir = prev_snapshot_folder
        .filter(|name| is_plain_snapshot_folder_name(name))
        .map(|name| snapshots_base_dir.join(name));

    for (rel_slash_path, src_full_path) in &source_items {
        ensure_not_cancelled()?;
        let (src_hash, src_size) = hash_file_blake3(src_full_path)?;
        let rel_os_path = PathBuf::from(rel_slash_path.replace('/', r"\"));
        let dest_full_path = current_snapshot_dir.join(&rel_os_path);

        if let Some(parent) = dest_full_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut reused_size = None;
        if let (Some(prev_rec), Some(prev_dir)) = (
            prior_hashes.get(rel_slash_path),
            prev_snapshot_dir.as_deref(),
        ) {
            if prev_rec.blake3_hash == src_hash
                && reuse_previous_snapshot_file(&prev_dir.join(&rel_os_path), &dest_full_path)
            {
                /* Files inside the previous snapshot may have been edited after it was verified:
                a reused file that no longer matches is replaced by a fresh copy below instead of
                failing this and every later run of the target */
                reused_size = verified_size_if_matching(&dest_full_path, &src_hash, src_size)
                    .ok()
                    .flatten();
            }
        }

        let verified_dest_size = match reused_size {
            Some(size) => {
                files_reused_count += 1;
                size
            }
            None => {
                /* A mismatching hard link (its file was edited after its snapshot was verified)
                is a read-only file that MoveFileExW cannot replace: remove this directory entry
                first, the other snapshots keep theirs */
                remove_snapshot_file_entry(&dest_full_path)?;
                copy_file_flushed_atomic_cancellable(src_full_path, &dest_full_path, cancel_flag)?;
                files_copied_count += 1;
                let fresh_size = verified_size_if_matching(&dest_full_path, &src_hash, src_size)?;
                fresh_size.ok_or_else(|| {
                    AppError::Storage(format!(
                        "Backup hash verification failed for {rel_slash_path}"
                    ))
                })?
            }
        };

        /* Unchanged files are hard links shared by many snapshots: read-only keeps an editor or
        a careless save in one snapshot from changing that file in all of them */
        protect_snapshot_file(&dest_full_path);

        total_bytes += verified_dest_size;
        manifest_items.push(SnapshotManifestFileItem {
            relative_vault_path: rel_slash_path.clone(),
            blake3_hash: src_hash.clone(),
            byte_size: verified_dest_size,
        });

        let byte_size_i64 = i64::try_from(verified_dest_size)
            .map_err(|_| AppError::Storage("Snapshot file size overflow".to_string()))?;
        db_hash_records.push(BackupFileHashRecord {
            target_id: target_id.to_string(),
            relative_vault_path: rel_slash_path.clone(),
            blake3_hash: src_hash,
            byte_size: byte_size_i64,
            last_snapshot_id: snapshot_id.to_string(),
            updated_at: created_at_ms,
        });
    }

    let manifest_blake3_hash = compute_manifest_blake3(&manifest_items);
    let verified_at_ms = Utc::now().timestamp_millis();

    let manifest = SnapshotManifest {
        snapshot_id: snapshot_id.to_string(),
        target_id: target_id.to_string(),
        snapshot_folder_name: snapshot_folder_name.to_string(),
        created_at_ms,
        verified_at_ms,
        files_copied_count,
        files_reused_count,
        total_bytes,
        manifest_blake3_hash: manifest_blake3_hash.clone(),
        files: manifest_items,
    };

    let manifest_path = current_snapshot_dir.join("snapshot_manifest.json");
    let manifest_json = serde_json::to_string_pretty(&manifest)?;
    write_string_atomically(&manifest_path, &manifest_json)?;

    let (manifest_disk_hash, _) = hash_file_blake3(&manifest_path)?;
    let expected_manifest_disk_hash = blake3::hash(manifest_json.as_bytes()).to_hex().to_string();
    if manifest_disk_hash != expected_manifest_disk_hash {
        return Err(AppError::Storage(
            "Snapshot manifest verification failed on target drive".to_string(),
        ));
    }

    let total_bytes_i64 = i64::try_from(total_bytes)
        .map_err(|_| AppError::Storage("Total snapshot byte count overflow".to_string()))?;

    let snapshot = BackupSnapshot {
        id: snapshot_id.to_string(),
        target_id: target_id.to_string(),
        snapshot_folder_name: snapshot_folder_name.to_string(),
        manifest_blake3_hash,
        files_copied_count: files_copied_count as i64,
        files_reused_count: files_reused_count as i64,
        total_bytes: total_bytes_i64,
        is_hash_verified: true,
        status: "verified".to_string(),
        error_message: String::new(),
        created_at: created_at_ms,
        verified_at: Some(verified_at_ms),
    };

    Ok((snapshot, db_hash_records))
}

pub(crate) fn copy_file_flushed_atomic(src: &Path, dst: &Path) -> Result<(), AppError> {
    copy_file_flushed_atomic_cancellable(src, dst, None)
}

fn copy_file_flushed_atomic_cancellable(
    src: &Path,
    dst: &Path,
    cancel_flag: Option<&AtomicBool>,
) -> Result<(), AppError> {
    let parent = dst.parent().ok_or_else(|| {
        AppError::Storage("Destination file path must have a valid parent folder".to_string())
    })?;
    fs::create_dir_all(parent)?;

    let temp_path = parent.join(format!(".bkp_tmp_{}.tmp", Uuid::new_v4().simple()));
    /* Verbatim paths, so the final move also works beyond MAX_PATH */
    let src_wide = crate::storage::atomic_io::verbatim_wide_path(&temp_path)?;
    let dst_wide = crate::storage::atomic_io::verbatim_wide_path(dst)?;
    if let Err(err) = write_flushed_copy(src, &temp_path, cancel_flag) {
        /* Never leave a partial temp file behind in a snapshot or vault folder */
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }

    let move_res = unsafe {
        MoveFileExW(
            PCWSTR(src_wide.as_ptr()),
            PCWSTR(dst_wide.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };

    if let Err(err) = move_res {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::Storage(format!(
            "Atomic backup file move failed: {err}"
        )));
    }

    Ok(())
}

fn write_flushed_copy(
    src: &Path,
    temp_path: &Path,
    cancel_flag: Option<&AtomicBool>,
) -> Result<(), AppError> {
    let mut reader = File::open(src)?;
    let mut writer = File::create(temp_path)?;
    let mut buf = vec![0u8; COPY_CHUNK_BYTES];
    loop {
        if cancel_flag.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(AppError::Storage(
                "Backup copy interrupted by application shutdown".to_string(),
            ));
        }
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
    }
    writer.sync_all()?;
    Ok(())
}

/// Hard links the unchanged file of the previous snapshot into the new one, or copies it where
/// linking fails. Returns false when nothing could be reused; the caller then copies the source.
fn reuse_previous_snapshot_file(prev_file_path: &Path, dest_full_path: &Path) -> bool {
    /* symlink_metadata: a symlink or junction planted in an old snapshot is never followed */
    let is_regular_file = fs::symlink_metadata(prev_file_path)
        .map(|meta| meta.file_type().is_file())
        .unwrap_or(false);
    is_regular_file
        && (fs::hard_link(prev_file_path, dest_full_path).is_ok()
            || copy_file_flushed_atomic(prev_file_path, dest_full_path).is_ok())
}

/// Hashes `path` and returns its size when content and size match the expected source file.
fn verified_size_if_matching(
    path: &Path,
    expected_hash: &str,
    expected_size: u64,
) -> Result<Option<u64>, AppError> {
    let (hash, size) = hash_file_blake3(path)?;
    Ok((hash == expected_hash && size == expected_size).then_some(size))
}

/// Snapshot folder names read back from the database are joined onto the target's snapshots
/// folder for reuse and for pruning, so only the plain single component shape the engine itself
/// generates (`snap_<millis>_<hex>`) is accepted: ASCII letters, digits, `_` and `-` after the
/// prefix. That rules out separators, `..`, drive or stream colons, absolute and UNC paths, `~`
/// short name aliases, and trailing dots or spaces that Windows silently strips.
fn is_plain_snapshot_folder_name(name: &str) -> bool {
    name.strip_prefix(SNAPSHOT_FOLDER_PREFIX)
        .is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
}

/// Deletes the folders of pruned snapshots. Only plain `snap_*` children of this target's
/// snapshots folder are touched, and never a folder that a retained snapshot (including the one
/// just written) still uses.
fn remove_pruned_snapshot_folders(
    snapshots_base_dir: &Path,
    pruned_folders: &[String],
    retained_folders: &[String],
) {
    for old_folder in pruned_folders {
        let still_retained = retained_folders
            .iter()
            .any(|kept| kept.eq_ignore_ascii_case(old_folder));
        if still_retained || !is_plain_snapshot_folder_name(old_folder) {
            continue;
        }
        let old_dir = snapshots_base_dir.join(old_folder);
        if old_dir.exists() {
            remove_snapshot_dir(&old_dir);
        }
    }
}

/// Marks a verified snapshot file read-only (best effort; a target that keeps no attributes
/// still gets its snapshots).
fn protect_snapshot_file(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.file_type().is_file() && !meta.permissions().readonly() {
        let mut perms = meta.permissions();
        perms.set_readonly(true);
        let _ = fs::set_permissions(path, perms);
    }
}

/* On Windows this clears the FILE_ATTRIBUTE_READONLY flag and nothing else */
#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(path: &Path) {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_file() && meta.permissions().readonly() {
            let mut perms = meta.permissions();
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }
}

/// Removes one file entry of a snapshot, clearing the read-only flag when Windows refuses to
/// delete it. A missing entry is fine.
fn remove_snapshot_file_entry(path: &Path) -> Result<(), AppError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => {
            clear_readonly(path);
            fs::remove_file(path).map_err(|err| {
                AppError::Storage(format!(
                    "Could not replace the snapshot file {}: {err}",
                    path.display()
                ))
            })
        }
    }
}

/// Deletes a snapshot folder whose files may be read-only. When the plain removal fails, the
/// flag is cleared on its files (links are never followed) and the removal is tried again; a
/// file shared with a retained snapshot then loses the flag until the next run sets it again.
fn remove_snapshot_dir(dir: &Path) {
    if fs::remove_dir_all(dir).is_ok() {
        return;
    }
    for entry in WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_type().is_file() {
            clear_readonly(entry.path());
        }
    }
    let _ = fs::remove_dir_all(dir);
}

/// Best effort removal of staged index copies that a crash or a hard abort left behind: per run
/// folders below `<AppData config>\backup_staging` and the `%TEMP%\stp_sql_stage_*` folders of
/// earlier versions. Only folders untouched for at least an hour are deleted, and only by the first
/// call in this process, which the backup scheduler makes from a helper thread right after process
/// start; later calls return at once. Any run of this process (scheduled, or a manual one already
/// under way) is seconds old at that moment, so its folder is never affected, and a run lasting
/// longer than an hour can never meet a later sweep (for example after a scheduler restart).
pub fn remove_stale_sqlite_staging_dirs(app_config_dir: &Path) {
    static FIRST_SWEEP: Once = Once::new();
    FIRST_SWEEP.call_once(|| {
        let now = SystemTime::now();
        remove_stale_staging_dirs_in(&app_config_dir.join(SQLITE_STAGING_FOLDER_NAME), "", now);
        remove_stale_staging_dirs_in(&env::temp_dir(), LEGACY_TEMP_STAGING_PREFIX, now);
    });
}

fn remove_stale_staging_dirs_in(parent: &Path, name_prefix: &str, now: SystemTime) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        if !is_staging_dir_name(name, name_prefix) {
            continue;
        }
        /* symlink_metadata: only real folders, never a junction or symlink planted in %TEMP% */
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        let is_stale = meta
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age >= STALE_STAGING_MIN_AGE);
        if meta.file_type().is_dir() && is_stale {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Staging folders are named `<prefix><uuid simple>`: the prefix followed by 32 hex digits.
fn is_staging_dir_name(name: &str, name_prefix: &str) -> bool {
    name.strip_prefix(name_prefix)
        .is_some_and(|rest| rest.len() == 32 && rest.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES};

    fn new_sandbox(tag: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("stp_snap_{tag}_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn backdate_dir(dir: &Path, age: Duration) {
        let dir_handle = OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(dir)
            .unwrap();
        dir_handle.set_modified(SystemTime::now() - age).unwrap();
    }

    #[test]
    fn accepts_only_plain_snapshot_folder_names_from_the_database() {
        assert!(is_plain_snapshot_folder_name("snap_1732900000000_abcdef12"));
        for rejected in [
            "",
            "snap_",
            "snapshots",
            "SNAP_1~1",
            "snap_1~1",
            "..",
            "snap_..",
            r"snap_1\..\..\Users",
            "snap_1/../../Users",
            r"C:\Users\victim",
            r"\\server\share\snap_1",
            "snap_1:hidden",
            "snap_1.",
            "snap_1 ",
        ] {
            assert!(
                !is_plain_snapshot_folder_name(rejected),
                "{rejected:?} must be rejected"
            );
        }
    }

    #[test]
    fn prunes_only_plain_snapshot_folders_that_no_retained_snapshot_uses() {
        let sandbox = new_sandbox("prune");
        let snapshots = sandbox.join("target").join("snapshots");
        let outside = sandbox.join("outside_keep");
        for dir in [
            snapshots.join("snap_1_old"),
            snapshots.join("snap_2_kept"),
            outside.clone(),
        ] {
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("file.txt"), "payload").unwrap();
        }

        remove_pruned_snapshot_folders(
            &snapshots,
            &[
                "snap_1_old".to_string(),
                "snap_2_kept".to_string(),
                r"..\..\outside_keep".to_string(),
                outside.to_string_lossy().into_owned(),
            ],
            &["snap_2_kept".to_string()],
        );

        assert!(!snapshots.join("snap_1_old").exists());
        assert!(snapshots.join("snap_2_kept").join("file.txt").exists());
        assert!(outside.join("file.txt").exists());
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn replaces_edited_previous_snapshot_file_with_fresh_source_copy() {
        let sandbox = new_sandbox("tamper");
        let vault = sandbox.join("vault");
        let staged_db = sandbox.join("stage").join("savetheplan.db");
        let snapshots = sandbox.join("target").join("snapshots");
        let notes_rel = Path::new("projects").join("alpha").join("notes.md");
        write_string_atomically(&vault.join(&notes_rel), "original notes").unwrap();
        write_string_atomically(&vault.join("attachments").join("spec.txt"), "attachment").unwrap();
        write_string_atomically(&staged_db, "staged index bytes").unwrap();

        let first_dir = snapshots.join("snap_1_aaaaaaaa");
        let (first, first_hashes) = execute_incremental_copy_and_verify(
            &vault,
            &staged_db,
            &snapshots,
            &first_dir,
            "snp_first",
            "tgt_test",
            "snap_1_aaaaaaaa",
            1,
            &HashMap::new(),
            None,
        )
        .unwrap();
        assert_eq!((first.files_copied_count, first.files_reused_count), (3, 0));

        /* 1. Verified snapshot files are read-only, so a plain save into one is refused. A
        program that clears the flag can still edit the file */
        let edited = first_dir.join(&notes_rel);
        assert!(fs::metadata(&edited).unwrap().permissions().readonly());
        assert!(fs::write(&edited, "edited inside the snapshot").is_err());
        super::clear_readonly(&edited);
        fs::write(&edited, "edited inside the snapshot").unwrap();

        let prior: HashMap<String, BackupFileHashRecord> = first_hashes
            .into_iter()
            .map(|rec| (rec.relative_vault_path.clone(), rec))
            .collect();
        let second_dir = snapshots.join("snap_2_bbbbbbbb");
        let (second, _) = execute_incremental_copy_and_verify(
            &vault,
            &staged_db,
            &snapshots,
            &second_dir,
            "snp_second",
            "tgt_test",
            "snap_2_bbbbbbbb",
            2,
            &prior,
            Some("snap_1_aaaaaaaa"),
        )
        .unwrap();
        assert!(second.is_hash_verified);
        assert_eq!(
            (second.files_copied_count, second.files_reused_count),
            (1, 2)
        );
        assert_eq!(
            fs::read_to_string(second_dir.join(&notes_rel)).unwrap(),
            "original notes"
        );
        assert_eq!(
            fs::read_to_string(&edited).unwrap(),
            "edited inside the snapshot"
        );
        assert!(fs::metadata(second_dir.join(&notes_rel))
            .unwrap()
            .permissions()
            .readonly());

        /* 2. A previous folder name that is not one plain snap_* component is never joined */
        let third_dir = snapshots.join("snap_3_cccccccc");
        let (third, _) = execute_incremental_copy_and_verify(
            &vault,
            &staged_db,
            &snapshots,
            &third_dir,
            "snp_third",
            "tgt_test",
            "snap_3_cccccccc",
            3,
            &prior,
            Some(r"..\snapshots\snap_1_aaaaaaaa"),
        )
        .unwrap();
        assert_eq!((third.files_copied_count, third.files_reused_count), (3, 0));

        /* Pruning removes a snapshot whose files are read-only and keeps the others intact */
        super::remove_snapshot_dir(&first_dir);
        assert!(!first_dir.exists());
        assert_eq!(
            fs::read_to_string(second_dir.join(&notes_rel)).unwrap(),
            "original notes"
        );

        super::remove_snapshot_dir(&sandbox);
    }

    #[test]
    fn stages_self_contained_snapshot_through_second_query_only_connection() {
        let sandbox = new_sandbox("stage_db");
        let live_path = sandbox.join("index").join("savetheplan.db");
        let staging_dir = sandbox.join("staging");
        let staged_path = staging_dir.join("savetheplan.db");
        fs::create_dir_all(live_path.parent().unwrap()).unwrap();
        fs::create_dir_all(&staging_dir).unwrap();

        let live = Connection::open(&live_path).unwrap();
        let _mode: String = live
            .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
            .unwrap();
        live.execute_batch(
            "CREATE TABLE notes(body TEXT); INSERT INTO notes VALUES ('committed');",
        )
        .unwrap();
        assert!(connection_uses_wal(&live));

        /* An open write transaction of the UI connection neither blocks nor leaks into the copy */
        live.execute_batch("BEGIN IMMEDIATE; INSERT INTO notes VALUES ('uncommitted');")
            .unwrap();
        let source = open_snapshot_source_connection(&live_path).unwrap();
        assert!(source
            .execute("INSERT INTO notes VALUES ('through the source')", [])
            .is_err());
        stage_consistent_sqlite_copy(&source, &staged_path).unwrap();
        drop(source);
        live.execute_batch("COMMIT;").unwrap();

        let staging_entries: Vec<String> = fs::read_dir(&staging_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(staging_entries, vec!["savetheplan.db".to_string()]);

        /* No handle is left on the staged file: Windows lets it be deleted right away */
        let restored_path = sandbox.join("restored.db");
        fs::copy(&staged_path, &restored_path).unwrap();
        fs::remove_file(&staged_path).unwrap();

        let restored = Connection::open(&restored_path).unwrap();
        let bodies: Vec<String> = restored
            .prepare("SELECT body FROM notes ORDER BY rowid")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(bodies, vec!["committed".to_string()]);
        let integrity: String = restored
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");

        /* A missing index is an error, never silently recreated as an empty database */
        assert!(open_snapshot_source_connection(&sandbox.join("missing.db")).is_err());
        assert!(!sandbox.join("missing.db").exists());

        drop(restored);
        drop(live);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn removes_only_stale_staging_folders_with_own_names() {
        let sandbox = new_sandbox("staging");
        let stale = sandbox.join(format!("stp_sql_stage_{}", Uuid::new_v4().simple()));
        let fresh = sandbox.join(format!("stp_sql_stage_{}", Uuid::new_v4().simple()));
        let unrelated = sandbox.join("stp_sql_stage_keep_me");
        for dir in [&stale, &fresh, &unrelated] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("savetheplan.db"), "staged").unwrap();
        }
        backdate_dir(&stale, Duration::from_secs(2 * 60 * 60));
        backdate_dir(&unrelated, Duration::from_secs(2 * 60 * 60));

        remove_stale_staging_dirs_in(&sandbox, LEGACY_TEMP_STAGING_PREFIX, SystemTime::now());

        assert!(!stale.exists());
        assert!(fresh.join("savetheplan.db").exists());
        assert!(unrelated.join("savetheplan.db").exists());

        assert!(is_staging_dir_name(
            &Uuid::new_v4().simple().to_string(),
            ""
        ));
        assert!(!is_staging_dir_name("notes", ""));
        assert!(!is_staging_dir_name(
            &format!("stp_sql_stage_{}", Uuid::new_v4().simple()),
            ""
        ));
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn runs_every_enabled_target_when_an_older_one_fails() {
        use crate::db::backups_repo::{create_backup_target, list_backup_targets};
        use crate::domain::models::NewBackupTargetInput;
        use rusqlite::params;

        let sandbox = new_sandbox("runall");
        let state = AppState::initialize_with_config_dir(sandbox.join("AppConfig"), false).unwrap();
        let good_folder = sandbox.join("GoodDrive");
        let good_id = {
            let session = state.lock_session();
            /* The oldest target was stored while its folder was fine; that folder lies inside
            the Local Vault now, so every run refuses it, just like an unplugged drive */
            let refused_folder = session.bootstrap.active_vault_dir.join("Backups");
            session
                .db
                .execute(
                    "INSERT INTO backup_targets (id, label, target_path, is_enabled,
                         interval_minutes, max_snapshots, last_status, last_error, created_at,
                         updated_at)
                     VALUES ('bkp_old', 'Old stick', ?1, 1, 30, 20, 'idle', '', 1, 1)",
                    params![refused_folder.to_string_lossy()],
                )
                .unwrap();
            let guard = state.build_guard_for_backup_target(&session, None).unwrap();
            create_backup_target(
                &session.db,
                &guard,
                &NewBackupTargetInput {
                    label: "Good drive".to_string(),
                    target_path: good_folder.to_string_lossy().into_owned(),
                    interval_minutes: None,
                    max_snapshots: None,
                },
            )
            .unwrap()
            .id
        };

        match run_all_enabled_backups(&state) {
            Err(AppError::Storage(msg)) => {
                assert!(
                    msg.starts_with(
                        "Backup failed for 1 of 2 enabled targets (1 completed). Old stick: "
                    ),
                    "{msg}"
                );
                assert!(!msg.contains("Good drive"), "{msg}");
            }
            other => panic!("expected the batch to name the failed target, got {other:?}"),
        }

        {
            let session = state.lock_session();
            let targets = list_backup_targets(&session.db).unwrap();
            let old = targets.iter().find(|t| t.id == "bkp_old").unwrap();
            assert_eq!(old.last_status, BackupTargetStatus::Failed);
            assert!(old.last_error.contains("overlaps"), "{}", old.last_error);
            let good = targets.iter().find(|t| t.id == good_id).unwrap();
            assert_eq!(good.last_status, BackupTargetStatus::Verified);
            assert_eq!(
                list_snapshots_for_target(&session.db, &good_id, 10)
                    .unwrap()
                    .len(),
                1
            );
        }
        assert!(good_folder.join("snapshots").is_dir());

        state.shutdown_scheduler();
        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn refuses_a_stored_target_with_blanks_before_writing_anything() {
        use crate::db::backups_repo::get_backup_target_by_id;
        use rusqlite::params;

        let sandbox = new_sandbox("padded");
        let state = AppState::initialize_with_config_dir(sandbox.join("AppConfig"), false).unwrap();
        let stick = sandbox.join("Stick");
        /* Hand edited rows: the guard would judge the trimmed folder, while the run would write
        below the stored spelling, whose blanks Windows keeps in folder names */
        for padded in [
            format!("\u{a0}{}", stick.display()),
            format!("{}\u{a0}", stick.display()),
            format!("{} ", stick.display()),
        ] {
            {
                let session = state.lock_session();
                session
                    .db
                    .execute(
                        "INSERT INTO backup_targets (id, label, target_path, is_enabled,
                             interval_minutes, max_snapshots, last_status, last_error,
                             created_at, updated_at)
                         VALUES ('bkp_pad', 'Padded', ?1, 1, 30, 20, 'idle', '', 1, 1)",
                        params![padded],
                    )
                    .unwrap();
            }
            match run_snapshot_for_target(&state, "bkp_pad", true) {
                Err(AppError::Validation(msg)) => {
                    assert!(msg.contains("cannot be used"), "{msg}");
                    assert!(msg.contains("leading or trailing blanks"), "{msg}");
                }
                other => panic!("expected a refusal of {padded:?}, got {other:?}"),
            }
            let session = state.lock_session();
            let target = get_backup_target_by_id(&session.db, "bkp_pad").unwrap();
            assert_eq!(target.last_status, BackupTargetStatus::Failed, "{padded:?}");
            assert!(list_snapshots_for_target(&session.db, "bkp_pad", 10)
                .unwrap()
                .is_empty());
            session
                .db
                .execute("DELETE FROM backup_targets WHERE id = 'bkp_pad'", [])
                .unwrap();
        }
        assert!(!stick.exists());

        state.shutdown_scheduler();
        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    /* For a stored E:\Stick.. the guard resolves E:\Stick, while Windows writes the snapshots
    below it to a literal E:\Stick.., which a plain path cannot even create */
    #[test]
    fn refuses_a_stored_target_whose_snapshots_windows_writes_to_another_folder() {
        use crate::db::backups_repo::get_backup_target_by_id;
        use rusqlite::params;

        let sandbox = new_sandbox("dotted");
        let state = AppState::initialize_with_config_dir(sandbox.join("AppConfig"), false).unwrap();
        let insert_target = |id: &str, stored: &str| {
            let session = state.lock_session();
            session
                .db
                .execute(
                    "INSERT INTO backup_targets (id, label, target_path, is_enabled,
                         interval_minutes, max_snapshots, last_status, last_error,
                         created_at, updated_at)
                     VALUES (?1, 'Stick', ?2, 1, 30, 20, 'idle', '', 1, 1)",
                    params![id, stored],
                )
                .unwrap();
        };
        for odd in ["Stick..", "Stick .", "Stick. ."] {
            let stored = sandbox.join(odd).to_string_lossy().into_owned();
            insert_target("bkp_dot", &stored);
            match run_snapshot_for_target(&state, "bkp_dot", true) {
                Err(AppError::Validation(msg)) => {
                    assert!(msg.contains("cannot be used"), "{msg}");
                    assert!(msg.contains("ends with a dot or a space"), "{msg}");
                }
                other => panic!("expected a refusal of {stored:?}, got {other:?}"),
            }
            let session = state.lock_session();
            let target = get_backup_target_by_id(&session.db, "bkp_dot").unwrap();
            assert_eq!(target.last_status, BackupTargetStatus::Failed, "{stored:?}");
            assert!(list_snapshots_for_target(&session.db, "bkp_dot", 10)
                .unwrap()
                .is_empty());
            session
                .db
                .execute("DELETE FROM backup_targets WHERE id = 'bkp_dot'", [])
                .unwrap();
        }
        let created: Vec<String> = fs::read_dir(&sandbox)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with("Stick"))
            .collect();
        assert!(created.is_empty(), "{created:?}");

        /* A single trailing dot names the same folder both ways, so such a stored target keeps
        working */
        insert_target("bkp_one", &sandbox.join("Stick.").to_string_lossy());
        assert!(run_snapshot_for_target(&state, "bkp_one", true)
            .unwrap()
            .is_some());
        assert!(sandbox.join("Stick").join("snapshots").is_dir());

        state.shutdown_scheduler();
        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn aborts_snapshot_cleanly_when_shutdown_is_signaled_and_resets_stale_running_status() {
        let sandbox = new_sandbox("shutdown_cancel");
        let app_config = sandbox.join("AppConfig");
        let backup_dir = sandbox.join("TargetDrive");
        let state = AppState::initialize_with_config_dir(app_config.clone(), false).unwrap();

        let target_id = {
            let session = state.lock_session();
            let guard = state.build_guard_for_backup_target(&session, None).unwrap();
            let created = crate::db::backups_repo::create_backup_target(
                &session.db,
                &guard,
                &crate::domain::models::NewBackupTargetInput {
                    label: "Shutdown Test".to_string(),
                    target_path: backup_dir.to_string_lossy().to_string(),
                    interval_minutes: Some(15),
                    max_snapshots: Some(5),
                },
            )
            .unwrap();
            mark_backup_target_status(&session.db, &created.id, BackupTargetStatus::Running, "")
                .unwrap();
            created.id
        };

        /* Cooperative shutdown prevents new snapshot runs from starting */
        state.mark_shutting_down();
        assert!(run_snapshot_for_target(&state, &target_id, false)
            .unwrap()
            .is_none());

        /* shutdown_cleanly is idempotent and flushes WAL cleanly */
        state.shutdown_cleanly();
        state.shutdown_cleanly();
        drop(state);

        /* Reopening AppState resets any stale Running backup target back to Idle */
        let reopened = AppState::initialize_with_config_dir(app_config, false).unwrap();
        {
            let session = reopened.lock_session();
            let target = get_backup_target_by_id(&session.db, &target_id).unwrap();
            assert_eq!(target.last_status, BackupTargetStatus::Idle);
        }
        reopened.shutdown_cleanly();
        drop(reopened);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

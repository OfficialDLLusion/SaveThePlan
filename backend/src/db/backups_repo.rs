// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository for Multi Path Backup Targets, Snapshot History, and Incremental File Hashes.

use crate::domain::models::{
    validate_non_empty_trimmed, BackupFileHashRecord, BackupSnapshot, BackupTarget,
    BackupTargetStatus, NewBackupTargetInput, UpdateBackupTargetInput,
};
use crate::error::{folder_guard_refusal, AppError};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use savetheplan_sentinel::ForbiddenRootGuard;
use std::collections::HashMap;
use std::path::Path;
use uuid::Uuid;

pub fn list_backup_targets(conn: &Connection) -> Result<Vec<BackupTarget>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, label, target_path, is_enabled, interval_minutes, max_snapshots,
                last_backup_at, last_verified_at, last_status, last_error, created_at, updated_at
         FROM backup_targets
         ORDER BY created_at ASC",
    )?;
    let rows = stmt.query_map([], map_backup_target_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn list_enabled_backup_targets(conn: &Connection) -> Result<Vec<BackupTarget>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, label, target_path, is_enabled, interval_minutes, max_snapshots,
                last_backup_at, last_verified_at, last_status, last_error, created_at, updated_at
         FROM backup_targets
         WHERE is_enabled = 1
         ORDER BY created_at ASC",
    )?;
    let rows = stmt.query_map([], map_backup_target_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn get_backup_target_by_id(
    conn: &Connection,
    target_id: &str,
) -> Result<BackupTarget, AppError> {
    conn.query_row(
        "SELECT id, label, target_path, is_enabled, interval_minutes, max_snapshots,
                last_backup_at, last_verified_at, last_status, last_error, created_at, updated_at
         FROM backup_targets
         WHERE id = ?1",
        params![target_id],
        map_backup_target_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Backup target not found: {target_id}")))
}

pub fn create_backup_target(
    conn: &Connection,
    exclusion_guard: &ForbiddenRootGuard,
    input: &NewBackupTargetInput,
) -> Result<BackupTarget, AppError> {
    let label = validate_non_empty_trimmed(&input.label, "Backup target label")?;
    let raw_path = validate_non_empty_trimmed(&input.target_path, "Backup target path")?;

    /* A new folder must use plain folder names (no name ending in a dot or a space) */
    exclusion_guard
        .validate_new_folder(Path::new(&raw_path))
        .map_err(|err| folder_guard_refusal("Backup folder", Path::new(&raw_path), &err))?;

    let interval_minutes = input.interval_minutes.unwrap_or(30);
    if !(5..=10080).contains(&interval_minutes) {
        return Err(AppError::Validation(
            "Backup interval must be between 5 and 10080 minutes".to_string(),
        ));
    }

    let max_snapshots = input.max_snapshots.unwrap_or(20);
    if !(1..=500).contains(&max_snapshots) {
        return Err(AppError::Validation(
            "Maximum retained snapshots must be between 1 and 500".to_string(),
        ));
    }

    let now_ms = Utc::now().timestamp_millis();
    let id = format!("bkp_{}", Uuid::new_v4().simple());

    conn.execute(
        "INSERT INTO backup_targets (
            id, label, target_path, is_enabled, interval_minutes, max_snapshots,
            last_backup_at, last_verified_at, last_status, last_error, created_at, updated_at
        ) VALUES (?1, ?2, ?3, 1, ?4, ?5, NULL, NULL, 'idle', '', ?6, ?7)",
        params![
            id,
            label,
            raw_path,
            interval_minutes,
            max_snapshots,
            now_ms,
            now_ms,
        ],
    )?;

    get_backup_target_by_id(conn, &id)
}

pub fn update_backup_target(
    conn: &Connection,
    exclusion_guard: &ForbiddenRootGuard,
    input: &UpdateBackupTargetInput,
) -> Result<BackupTarget, AppError> {
    let existing = get_backup_target_by_id(conn, &input.id)?;
    let label = validate_non_empty_trimmed(&input.label, "Backup target label")?;
    let raw_path = validate_non_empty_trimmed(&input.target_path, "Backup target path")?;

    /* Only a new folder is checked here. The stored one was checked when it was set, and every
    run checks it again under the session lock before anything is written, so a target on an
    unplugged drive can still be renamed, rescheduled or switched off */
    if raw_path != existing.target_path {
        exclusion_guard
            .validate_new_folder(Path::new(&raw_path))
            .map_err(|err| folder_guard_refusal("Backup folder", Path::new(&raw_path), &err))?;
    }

    if !(5..=10080).contains(&input.interval_minutes) {
        return Err(AppError::Validation(
            "Backup interval must be between 5 and 10080 minutes".to_string(),
        ));
    }
    if !(1..=500).contains(&input.max_snapshots) {
        return Err(AppError::Validation(
            "Maximum retained snapshots must be between 1 and 500".to_string(),
        ));
    }

    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE backup_targets
         SET label = ?1,
             target_path = ?2,
             is_enabled = ?3,
             interval_minutes = ?4,
             max_snapshots = ?5,
             updated_at = ?6
         WHERE id = ?7",
        params![
            label,
            raw_path,
            i64::from(input.is_enabled),
            input.interval_minutes,
            input.max_snapshots,
            now_ms,
            input.id,
        ],
    )?;

    get_backup_target_by_id(conn, &input.id)
}

pub fn delete_backup_target(conn: &Connection, target_id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM backup_targets WHERE id = ?1", params![target_id])?;
    Ok(())
}

pub fn mark_backup_target_status(
    conn: &Connection,
    target_id: &str,
    status: BackupTargetStatus,
    error_message: &str,
) -> Result<(), AppError> {
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE backup_targets
         SET last_status = ?1, last_error = ?2, updated_at = ?3
         WHERE id = ?4",
        params![status.as_str(), error_message, now_ms, target_id],
    )?;
    Ok(())
}

pub fn reset_stale_running_backup_targets(conn: &Connection) -> Result<(), AppError> {
    conn.execute(
        "UPDATE backup_targets
         SET last_status = 'idle', last_error = ''
         WHERE last_status = 'running'",
        [],
    )?;
    Ok(())
}

pub fn get_target_file_hashes(
    conn: &Connection,
    target_id: &str,
) -> Result<HashMap<String, BackupFileHashRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT target_id, relative_vault_path, blake3_hash, byte_size, last_snapshot_id, updated_at
         FROM backup_file_hashes
         WHERE target_id = ?1",
    )?;
    let rows = stmt.query_map(params![target_id], |row| {
        Ok(BackupFileHashRecord {
            target_id: row.get(0)?,
            relative_vault_path: row.get(1)?,
            blake3_hash: row.get(2)?,
            byte_size: row.get(3)?,
            last_snapshot_id: row.get(4)?,
            updated_at: row.get(5)?,
        })
    })?;

    let mut map = HashMap::new();
    for item in rows {
        let rec = item?;
        map.insert(rec.relative_vault_path.clone(), rec);
    }
    Ok(map)
}

pub fn get_latest_verified_snapshot(
    conn: &Connection,
    target_id: &str,
) -> Result<Option<BackupSnapshot>, AppError> {
    let found = conn
        .query_row(
            "SELECT id, target_id, snapshot_folder_name, manifest_blake3_hash,
                    files_copied_count, files_reused_count, total_bytes,
                    is_hash_verified, status, error_message, created_at, verified_at
             FROM backup_snapshots
             WHERE target_id = ?1 AND is_hash_verified = 1 AND status = 'verified'
             ORDER BY rowid DESC
             LIMIT 1",
            params![target_id],
            map_snapshot_row,
        )
        .optional()?;
    Ok(found)
}

pub fn list_snapshots_for_target(
    conn: &Connection,
    target_id: &str,
    limit: usize,
) -> Result<Vec<BackupSnapshot>, AppError> {
    let capped = limit.clamp(1, 500) as i64;
    let mut stmt = conn.prepare(
        "SELECT id, target_id, snapshot_folder_name, manifest_blake3_hash,
                files_copied_count, files_reused_count, total_bytes,
                is_hash_verified, status, error_message, created_at, verified_at
         FROM backup_snapshots
         WHERE target_id = ?1
         ORDER BY created_at DESC, rowid DESC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![target_id, capped], map_snapshot_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn record_snapshot_and_prune(
    conn: &mut Connection,
    snapshot: &BackupSnapshot,
    current_hashes: &[BackupFileHashRecord],
    max_snapshots: usize,
) -> Result<Vec<String>, AppError> {
    let keep = max_snapshots.max(1);
    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO backup_snapshots (
            id, target_id, snapshot_folder_name, manifest_blake3_hash,
            files_copied_count, files_reused_count, total_bytes,
            is_hash_verified, status, error_message, created_at, verified_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            snapshot.id,
            snapshot.target_id,
            snapshot.snapshot_folder_name,
            snapshot.manifest_blake3_hash,
            snapshot.files_copied_count,
            snapshot.files_reused_count,
            snapshot.total_bytes,
            i64::from(snapshot.is_hash_verified),
            snapshot.status,
            snapshot.error_message,
            snapshot.created_at,
            snapshot.verified_at,
        ],
    )?;

    tx.execute(
        "DELETE FROM backup_file_hashes WHERE target_id = ?1",
        params![snapshot.target_id],
    )?;

    for rec in current_hashes {
        tx.execute(
            "INSERT INTO backup_file_hashes (
                target_id, relative_vault_path, blake3_hash, byte_size, last_snapshot_id, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                rec.target_id,
                rec.relative_vault_path,
                rec.blake3_hash,
                rec.byte_size,
                rec.last_snapshot_id,
                rec.updated_at,
            ],
        )?;
    }

    tx.execute(
        "UPDATE backup_targets
         SET last_backup_at = ?1,
             last_verified_at = ?2,
             last_status = 'verified',
             last_error = '',
             updated_at = ?3
         WHERE id = ?4",
        params![
            snapshot.created_at,
            snapshot.verified_at,
            snapshot.created_at,
            snapshot.target_id,
        ],
    )?;

    /* Newest first by insertion order (rowid), not by created_at: after the system clock was
    set back, snapshots taken while it ran ahead carry later timestamps than the one just
    recorded, and sorting by time would prune the fresh snapshot right away */
    let all_snapshots: Vec<(String, String)> = {
        let mut stmt = tx.prepare(
            "SELECT id, snapshot_folder_name
             FROM backup_snapshots
             WHERE target_id = ?1
             ORDER BY rowid DESC",
        )?;
        let rows = stmt.query_map(params![snapshot.target_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        items
    };

    let mut pruned_folder_names = Vec::new();
    if all_snapshots.len() > keep {
        for (old_id, old_folder) in all_snapshots
            .into_iter()
            .filter(|(id, _)| id != &snapshot.id)
            .skip(keep.saturating_sub(1))
        {
            tx.execute("DELETE FROM backup_snapshots WHERE id = ?1", params![old_id])?;
            pruned_folder_names.push(old_folder);
        }
    }

    tx.commit()?;
    Ok(pruned_folder_names)
}

fn map_backup_target_row(row: &Row<'_>) -> rusqlite::Result<BackupTarget> {
    let enabled_int: i64 = row.get(3)?;
    let status_raw: String = row.get(8)?;
    let last_status =
        BackupTargetStatus::from_str_checked(&status_raw).unwrap_or(BackupTargetStatus::Idle);

    Ok(BackupTarget {
        id: row.get(0)?,
        label: row.get(1)?,
        target_path: row.get(2)?,
        is_enabled: enabled_int != 0,
        interval_minutes: row.get(4)?,
        max_snapshots: row.get(5)?,
        last_backup_at: row.get(6)?,
        last_verified_at: row.get(7)?,
        last_status,
        last_error: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

fn map_snapshot_row(row: &Row<'_>) -> rusqlite::Result<BackupSnapshot> {
    let verified_int: i64 = row.get(7)?;
    Ok(BackupSnapshot {
        id: row.get(0)?,
        target_id: row.get(1)?,
        snapshot_folder_name: row.get(2)?,
        manifest_blake3_hash: row.get(3)?,
        files_copied_count: row.get(4)?,
        files_reused_count: row.get(5)?,
        total_bytes: row.get(6)?,
        is_hash_verified: verified_int != 0,
        status: row.get(8)?,
        error_message: row.get(9)?,
        created_at: row.get(10)?,
        verified_at: row.get(11)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_memory_database;
    use std::env;
    use std::fs;

    /* A drive letter with no volume or device behind it on this machine, if there is one; the
    bitmask check keeps the probe away from empty card readers and optical drives */
    fn absent_drive_letter() -> Option<char> {
        let assigned = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        ('D'..='Z').rev().find(|&letter| {
            assigned & (1 << (letter as u32 - 'A' as u32)) == 0
                && !Path::new(&format!(r"{letter}:\")).exists()
        })
    }

    #[test]
    fn edits_and_switches_off_a_target_whose_stored_folder_fails_the_check() {
        let sandbox = env::temp_dir().join(format!(
            "stp_bkrepo_{}",
            &Uuid::new_v4().simple().to_string()[..12]
        ));
        let protected = sandbox.join("AppConfig");
        fs::create_dir_all(&protected).unwrap();
        let guard = ForbiddenRootGuard::new(std::slice::from_ref(&protected)).unwrap();
        let conn = open_memory_database().unwrap();

        /* Folders stored while they were fine: one now overlaps a protected folder, the other
        lies on a drive that is unplugged now */
        let unplugged = absent_drive_letter();
        if unplugged.is_none() {
            eprintln!("Skipping the unplugged drive case: every drive letter is in use");
        }
        let mut stored = vec![protected.join("Backups").to_string_lossy().into_owned()];
        stored.extend(unplugged.map(|letter| format!(r"{letter}:\SaveThePlan Backups")));
        let mut refused_moves = vec![(
            protected.join("Other").to_string_lossy().into_owned(),
            "overlaps",
        )];
        refused_moves.extend(
            unplugged.map(|letter| (format!(r"{letter}:\Elsewhere"), "cannot be resolved")),
        );

        for (index, stored_path) in stored.iter().enumerate() {
            let id = format!("bkp_{index}");
            conn.execute(
                "INSERT INTO backup_targets (id, label, target_path, is_enabled, interval_minutes,
                     max_snapshots, last_status, last_error, created_at, updated_at)
                 VALUES (?1, 'USB Stick', ?2, 1, 30, 20, 'failed', 'gone', ?3, ?3)",
                params![id, stored_path, index as i64],
            )
            .unwrap();
            let edit = |target_path: &str, is_enabled: bool| UpdateBackupTargetInput {
                id: id.clone(),
                label: "Offsite stick".to_string(),
                target_path: target_path.to_string(),
                is_enabled,
                interval_minutes: 120,
                max_snapshots: 10,
            };

            /* The toggle and the edit form resend the stored folder, which is not checked again */
            let switched_off =
                update_backup_target(&conn, &guard, &edit(&format!(" {stored_path} "), false))
                    .unwrap();
            assert!(!switched_off.is_enabled);
            assert_eq!(&switched_off.target_path, stored_path);
            assert_eq!(switched_off.label, "Offsite stick");
            assert_eq!(switched_off.interval_minutes, 120);
            assert_eq!(switched_off.max_snapshots, 10);
            assert!(
                update_backup_target(&conn, &guard, &edit(stored_path, true))
                    .unwrap()
                    .is_enabled
            );

            /* A new folder is still checked, and a refused one leaves the stored folder as is */
            for (moved, expected) in &refused_moves {
                match update_backup_target(&conn, &guard, &edit(moved, true)) {
                    Err(AppError::Validation(msg)) => assert!(msg.contains(expected), "{msg}"),
                    other => panic!("expected a refusal of {moved}, got {other:?}"),
                }
            }
            let kept = get_backup_target_by_id(&conn, &id).unwrap();
            assert_eq!(&kept.target_path, stored_path);
            assert!(kept.is_enabled);
        }

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    /* Windows drops the trailing dots and spaces of a last name, but a name that another name
    follows loses only a single trailing dot and keeps two or more as well as trailing spaces, so
    the guard would judge another folder than the snapshots go to */
    #[test]
    fn refuses_a_new_folder_whose_name_windows_rewrites() {
        let sandbox = env::temp_dir().join(format!(
            "stp_bkname_{}",
            &Uuid::new_v4().simple().to_string()[..12]
        ));
        let protected = sandbox.join("AppConfig");
        fs::create_dir_all(&protected).unwrap();
        let guard = ForbiddenRootGuard::new(std::slice::from_ref(&protected)).unwrap();
        let conn = open_memory_database().unwrap();
        let new_target = |folder: &Path| NewBackupTargetInput {
            label: "Stick".to_string(),
            target_path: folder.to_string_lossy().into_owned(),
            interval_minutes: None,
            max_snapshots: None,
        };
        let refusal_of = |result: Result<BackupTarget, AppError>, odd: &str| match result {
            Err(AppError::Validation(msg)) => {
                assert!(msg.contains("cannot be used"), "{msg}");
                assert!(msg.contains("ends with a dot or a space"), "{msg}");
            }
            other => panic!("expected a refusal of {odd}, got {other:?}"),
        };

        let odd_names = ["D.", "D..", r"D .\x", r"D.\x", r"D \x"];
        for odd in odd_names {
            refusal_of(
                create_backup_target(&conn, &guard, &new_target(&sandbox.join(odd))),
                odd,
            );
        }
        assert!(list_backup_targets(&conn).unwrap().is_empty());

        let created = create_backup_target(&conn, &guard, &new_target(&sandbox.join("D"))).unwrap();
        for odd in odd_names {
            let moved = UpdateBackupTargetInput {
                id: created.id.clone(),
                label: "Stick".to_string(),
                target_path: sandbox.join(odd).to_string_lossy().into_owned(),
                is_enabled: true,
                interval_minutes: 30,
                max_snapshots: 20,
            };
            refusal_of(update_backup_target(&conn, &guard, &moved), odd);
        }
        assert_eq!(
            get_backup_target_by_id(&conn, &created.id)
                .unwrap()
                .target_path,
            created.target_path
        );

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

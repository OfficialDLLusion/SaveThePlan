// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for Multi Path Local Backups and Snapshot verification.

use crate::backup::snapshot_engine::{run_all_enabled_backups, run_snapshot_for_target};
use crate::db::backups_repo;
use crate::domain::models::{
    BackupSnapshot, BackupTarget, NewBackupTargetInput, UpdateBackupTargetInput,
};
use crate::error::AppError;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn list_backup_targets_cmd(state: State<'_, AppState>) -> Result<Vec<BackupTarget>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    backups_repo::list_backup_targets(&session.db)
}

#[tauri::command]
pub fn create_backup_target_cmd(
    state: State<'_, AppState>,
    input: NewBackupTargetInput,
) -> Result<BackupTarget, AppError> {
    state.ensure_unlocked()?;
    let created = {
        let session = state.lock_session();
        let guard = state.build_guard_for_backup_target(&session, None)?;
        backups_repo::create_backup_target(&session.db, &guard, &input)?
    };
    state.notify_backup_schedule_changed();
    Ok(created)
}

#[tauri::command]
pub fn update_backup_target_cmd(
    state: State<'_, AppState>,
    input: UpdateBackupTargetInput,
) -> Result<BackupTarget, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let session = state.lock_session();
        let guard = state.build_guard_for_backup_target(&session, Some(&input.id))?;
        backups_repo::update_backup_target(&session.db, &guard, &input)?
    };
    state.notify_backup_schedule_changed();
    Ok(updated)
}

#[tauri::command]
pub fn delete_backup_target_cmd(
    state: State<'_, AppState>,
    target_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    {
        let session = state.lock_session();
        backups_repo::delete_backup_target(&session.db, &target_id)?;
    }
    state.notify_backup_schedule_changed();
    Ok(())
}

#[tauri::command]
pub fn list_backup_snapshots_cmd(
    state: State<'_, AppState>,
    target_id: String,
    limit: Option<usize>,
) -> Result<Vec<BackupSnapshot>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    backups_repo::list_snapshots_for_target(&session.db, &target_id, limit.unwrap_or(50))
}

#[tauri::command]
pub async fn run_backup_now_cmd(
    state: State<'_, AppState>,
    target_id: String,
) -> Result<BackupSnapshot, AppError> {
    state.ensure_unlocked()?;
    let state_cloned = state.inner().clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        run_snapshot_for_target(&state_cloned, &target_id, true)
    })
    .await
    .map_err(|err| AppError::Storage(format!("Backup task execution error: {err}")))??;

    let snapshot = result.ok_or_else(|| {
        AppError::Validation("A backup snapshot is already running for this target".to_string())
    })?;
    state.notify_backup_schedule_changed();
    Ok(snapshot)
}

#[tauri::command]
pub async fn run_all_enabled_backups_cmd(
    state: State<'_, AppState>,
) -> Result<Vec<BackupSnapshot>, AppError> {
    state.ensure_unlocked()?;
    let state_cloned = state.inner().clone();
    let snapshots =
        tauri::async_runtime::spawn_blocking(move || run_all_enabled_backups(&state_cloned))
            .await
            .map_err(|err| AppError::Storage(format!("Batch backup execution error: {err}")))??;

    state.notify_backup_schedule_changed();
    Ok(snapshots)
}

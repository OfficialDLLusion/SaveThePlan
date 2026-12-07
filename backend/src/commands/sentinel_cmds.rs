// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for decoy AI agent workspaces. The `savetheplan_sentinel` crate only
//! writes, refreshes and removes synthetic decoy files; no agent process, pipe or model runs.

use crate::error::AppError;
use crate::instance_guard::append_startup_diagnostic_log;
use crate::state::AppState;
use savetheplan_sentinel::{
    deploy_sentinel_endpoint, listed_decoy_opened_by, load_sentinel_endpoints,
    refresh_sentinel_endpoint, SentinelEndpointRecord, SentinelRemoval,
};
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub fn list_sentinel_nodes_cmd(
    state: State<'_, AppState>,
) -> Result<Vec<SentinelEndpointRecord>, AppError> {
    state.ensure_unlocked()?;
    let index_path = state.sentinel_endpoints_path();
    Ok(load_sentinel_endpoints(&index_path)?)
}

#[tauri::command]
pub async fn deploy_sentinel_node_cmd(
    state: State<'_, AppState>,
    label: String,
    target_path: String,
) -> Result<SentinelEndpointRecord, AppError> {
    state.ensure_unlocked()?;
    let (index_path, guard) = {
        let session = state.lock_session();
        let g = state.build_guard_for_sentinel_target(&session)?;
        (state.sentinel_endpoints_path(), g)
    };

    tauri::async_runtime::spawn_blocking(move || {
        let candidate = PathBuf::from(target_path.trim());
        Ok(deploy_sentinel_endpoint(
            &index_path,
            &guard,
            &label,
            &candidate,
        )?)
    })
    .await
    .map_err(|err| AppError::Sentinel(format!("Decoy workspace deployment error: {err}")))?
}

#[tauri::command]
pub async fn refresh_sentinel_node_cmd(
    state: State<'_, AppState>,
    target_path: String,
) -> Result<SentinelEndpointRecord, AppError> {
    state.ensure_unlocked()?;
    let (index_path, guard) = {
        let session = state.lock_session();
        let g = state.build_guard_for_sentinel_target(&session)?;
        (state.sentinel_endpoints_path(), g)
    };

    tauri::async_runtime::spawn_blocking(move || {
        let candidate = PathBuf::from(target_path.trim());
        Ok(refresh_sentinel_endpoint(
            &index_path,
            &guard,
            &candidate,
        )?)
    })
    .await
    .map_err(|err| AppError::Sentinel(format!("Decoy workspace refresh error: {err}")))?
}

/// Removes a decoy workspace. Resolves to a notice for the user when only its list entry could be
/// removed (its stored folder path uses a spelling the folder guard refuses, or its stored key no
/// longer matches its folder, so nothing on disk was touched), otherwise to `null`. When Windows
/// opens that path as the folder of another listed decoy workspace, the notice names that one and
/// warns against deleting the folder by hand.
#[tauri::command]
pub async fn remove_sentinel_node_cmd(
    state: State<'_, AppState>,
    target_path: String,
) -> Result<Option<String>, AppError> {
    state.ensure_unlocked()?;
    let state_cloned = state.inner().clone();

    tauri::async_runtime::spawn_blocking(move || {
        /* Not trimmed: the list passes the stored spelling, and a stored path with leading or
        trailing blanks must reach the removal as it is to be removed from the list only */
        let candidate = PathBuf::from(&target_path);
        if state_cloned.remove_sentinel_target(&candidate)? != SentinelRemoval::IndexRecordOnly {
            return Ok(None);
        }
        append_startup_diagnostic_log(
            Some(state_cloned.app_config_dir()),
            &format!(
                "Removed only the list entry of the decoy workspace {}: SaveThePlan can no longer check that entry against its folder, so it deleted no files there",
                candidate.display()
            ),
        );
        /* A stale E:\Lab. record opens the folder of a decoy listed as E:\Lab */
        let advice =
            match listed_decoy_opened_by(&state_cloned.sentinel_endpoints_path(), &candidate) {
                Ok(Some(listed)) => format!(
                    "Windows opens that path as the folder of the decoy workspace \"{}\" ({}), which is still listed, so do not delete that folder.",
                    listed.label, listed.target_path
                ),
                _ => "If that folder still exists and you no longer need it, delete it yourself, unless it is the folder of another decoy workspace in the list."
                    .to_string(),
            };
        Ok(Some(format!(
            "Removed only the list entry of the decoy workspace {}. SaveThePlan can no longer check that entry against its folder, so it deleted no files there. {advice}",
            candidate.display()
        )))
    })
    .await
    .map_err(|err| AppError::Sentinel(format!("Decoy workspace removal error: {err}")))?
}

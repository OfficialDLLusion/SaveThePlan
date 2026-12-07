// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for the Appearance Engine and Theme Studio.

use crate::commands::window_cmds::emit_workspace_sync;
use crate::db::theme_repo;
use crate::domain::models::{
    ThemeSettings, ThemeStudioBundle, UpdateThemeSettingsInput, WorkspaceSyncScope,
};
use crate::error::AppError;
use crate::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn get_theme_studio_bundle_cmd(
    state: State<'_, AppState>,
) -> Result<ThemeStudioBundle, AppError> {
    let session = state.lock_session();
    theme_repo::get_theme_studio_bundle(&session.db)
}

#[tauri::command]
pub fn update_theme_settings_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateThemeSettingsInput,
) -> Result<ThemeSettings, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let session = state.lock_session();
        theme_repo::update_theme_settings(&session.db, &input)?
    };
    emit_workspace_sync(&app, WorkspaceSyncScope::Theme, None, None);
    Ok(updated)
}

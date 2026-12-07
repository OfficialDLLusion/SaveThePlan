// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for Projects, Vault root relocation, and async native Windows rfd dialogs.

use crate::commands::window_cmds::{
    allow_vault_directory_in_asset_scope, forbid_vault_directory_in_asset_scope, emit_workspace_sync,
};
use crate::db::content_locks_repo::ContentRef;
use crate::db::projects_repo;
use crate::domain::models::{
    NewProjectInput, Project, ProjectOverviewStats, UpdateProjectInput, UpdateProjectThemeInput,
    VaultStatusInfo, WorkspaceSyncScope,
};
use crate::error::AppError;
use crate::state::AppState;
use std::path::Path;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub fn list_projects_cmd(
    state: State<'_, AppState>,
    include_archived: bool,
) -> Result<Vec<Project>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    let access = state.content_access(&session.db)?;
    let mut projects = projects_repo::list_projects(&session.db, include_archived)?;
    /* A closed project keeps its name and icon in the rail, its overview stays hidden */
    for project in projects
        .iter_mut()
        .filter(|p| access.is_project_closed(&p.id))
    {
        project.overview_markdown.clear();
    }
    Ok(projects)
}

#[tauri::command]
pub fn get_project_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Project, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    let mut project = projects_repo::get_project_by_id(&session.db, &project_id)?;
    if state
        .content_access(&session.db)?
        .is_project_closed(&project.id)
    {
        project.overview_markdown.clear();
    }
    Ok(project)
}

#[tauri::command]
pub fn get_project_overview_stats_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<ProjectOverviewStats, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    state.ensure_content_access(&session.db, ContentRef::Project(&project_id))?;
    projects_repo::get_project_overview_stats(&session.db, &project_id)
}

#[tauri::command]
pub fn create_project_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewProjectInput,
) -> Result<Project, AppError> {
    state.ensure_unlocked()?;
    state.ensure_source_files_approved(
        input.icon_image_source_path.as_deref(),
        crate::domain::source_registry::UNAPPROVED_PROJECT_IMAGE_MESSAGE,
    )?;
    let created = {
        let mut session = state.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        projects_repo::create_project(&mut session.db, &vault_root, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Projects,
        Some(created.id.clone()),
        None,
    );
    Ok(created)
}

#[tauri::command]
pub fn update_project_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateProjectInput,
) -> Result<Project, AppError> {
    state.ensure_unlocked()?;
    state.ensure_source_files_approved(
        input.icon_image_source_path.as_deref(),
        crate::domain::source_registry::UNAPPROVED_PROJECT_IMAGE_MESSAGE,
    )?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&input.id))?;
        let vault_root = session.bootstrap.active_vault_dir.clone();
        projects_repo::update_project(&mut session.db, &vault_root, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Projects,
        Some(updated.id.clone()),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn update_project_theme_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateProjectThemeInput,
) -> Result<Project, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&input.project_id))?;
        let vault_root = session.bootstrap.active_vault_dir.clone();
        projects_repo::update_project_theme(&mut session.db, &vault_root, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Projects,
        Some(updated.id.clone()),
        None,
    );
    emit_workspace_sync(&app, WorkspaceSyncScope::Theme, Some(updated.id.clone()), None);
    Ok(updated)
}

#[tauri::command]
pub fn update_project_overview_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    overview_markdown: String,
) -> Result<Project, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&project_id))?;
        projects_repo::update_project_overview(&mut session.db, &project_id, &overview_markdown)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Projects,
        Some(updated.id.clone()),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn set_project_archived_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    is_archived: bool,
) -> Result<Project, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&project_id))?;
        projects_repo::set_project_archived(&mut session.db, &project_id, is_archived)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Projects,
        Some(updated.id.clone()),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn reorder_projects_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    {
        let mut session = state.lock_session();
        projects_repo::reorder_projects(&mut session.db, &ordered_ids)?;
    }
    emit_workspace_sync(&app, WorkspaceSyncScope::Projects, None, None);
    Ok(())
}

#[tauri::command]
pub fn delete_project_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&project_id))?;
        let vault_root = session.bootstrap.active_vault_dir.clone();
        projects_repo::delete_project(&mut session.db, &vault_root, &project_id)?;
    }
    emit_workspace_sync(&app, WorkspaceSyncScope::Projects, Some(project_id), None);
    Ok(())
}

#[tauri::command]
pub fn get_vault_status_cmd(state: State<'_, AppState>) -> Result<VaultStatusInfo, AppError> {
    state.ensure_unlocked()?;
    Ok(state.get_vault_status())
}

#[tauri::command]
pub async fn relocate_vault_root_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    new_vault_path: String,
) -> Result<VaultStatusInfo, AppError> {
    state.ensure_unlocked()?;
    let trimmed = new_vault_path.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "New Local Vault path cannot be empty".to_string(),
        ));
    }
    let previous_vault_dir = state.get_vault_status().active_vault_dir;
    let state_cloned = state.inner().clone();
    let relocated = tauri::async_runtime::spawn_blocking(move || {
        state_cloned.relocate_vault_root(Path::new(&trimmed))
    })
    .await
    .map_err(|err| AppError::Storage(format!("Vault relocation worker failed: {err}")))??;

    allow_vault_directory_in_asset_scope(&app, Path::new(&relocated.active_vault_dir));
    /* The old vault folder stays on disk after a relocation; the webview no longer reads it */
    if relocated.active_vault_dir != previous_vault_dir {
        forbid_vault_directory_in_asset_scope(&app, Path::new(&previous_vault_dir));
    }
    emit_workspace_sync(&app, WorkspaceSyncScope::Projects, None, None);
    Ok(relocated)
}

#[tauri::command]
pub fn open_vault_folder_cmd(state: State<'_, AppState>) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let bootstrap = {
        let session = state.lock_session();
        session.bootstrap.clone()
    };
    bootstrap.open_active_vault_in_explorer()
}

#[tauri::command]
pub async fn pick_local_folder_cmd(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    title: Option<String>,
) -> Result<Option<String>, AppError> {
    state.ensure_unlocked()?;
    let dialog_title = title.unwrap_or_else(|| "Select Local Folder".to_string());
    tauri::async_runtime::spawn_blocking(move || {
        let chosen = rfd::FileDialog::new()
            .set_parent(&window)
            .set_title(&dialog_title)
            .pick_folder();
        Ok(chosen.map(|p| p.to_string_lossy().to_string()))
    })
    .await
    .map_err(|err| AppError::Storage(format!("Folder picker failed: {err}")))?
}

#[tauri::command]
pub async fn pick_local_files_cmd(
    window: tauri::WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    title: Option<String>,
) -> Result<Vec<String>, AppError> {
    state.ensure_unlocked()?;
    let dialog_title = title.unwrap_or_else(|| "Attach Local Files".to_string());
    let paths: Vec<String> = tauri::async_runtime::spawn_blocking(move || {
        let chosen = rfd::FileDialog::new()
            .set_parent(&window)
            .set_title(&dialog_title)
            .pick_files();
        let out = chosen
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        Ok::<Vec<String>, AppError>(out)
    })
    .await
    .map_err(|err| AppError::Storage(format!("File picker failed: {err}")))??;

    state.approve_source_files(&paths);
    for raw in &paths {
        let _ = app.asset_protocol_scope().allow_file(Path::new(raw));
    }
    Ok(paths)
}

#[tauri::command]
pub async fn pick_local_image_cmd(
    window: tauri::WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    title: Option<String>,
) -> Result<Option<String>, AppError> {
    state.ensure_unlocked()?;
    let dialog_title = title.unwrap_or_else(|| "Select Project Icon Image".to_string());
    let picked: Option<String> = tauri::async_runtime::spawn_blocking(move || {
        let chosen = rfd::FileDialog::new()
            .set_parent(&window)
            .set_title(&dialog_title)
            .add_filter(
                "Images",
                &["png", "jpg", "jpeg", "webp", "ico", "bmp", "svg", "gif"],
            )
            .pick_file();
        Ok::<Option<String>, AppError>(chosen.map(|p| p.to_string_lossy().to_string()))
    })
    .await
    .map_err(|err| AppError::Storage(format!("Image picker failed: {err}")))??;

    if let Some(ref raw) = picked {
        state.approve_source_files(&[raw]);
        let _ = app.asset_protocol_scope().allow_file(Path::new(raw));
    }
    Ok(picked)
}

#[tauri::command]
pub fn allow_local_asset_paths_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    /* Only single files the user picked or dropped in get preview access; the rest is skipped */
    for raw in paths {
        let trimmed = raw.trim();
        let p = Path::new(trimmed);
        if !trimmed.is_empty() && p.is_file() && state.is_source_file_approved(p) {
            let _ = app.asset_protocol_scope().allow_file(p);
        }
    }
    Ok(())
}

// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for optional Contexts and Entry Types.

use crate::commands::window_cmds::emit_workspace_sync;
use crate::db::content_locks_repo::ContentRef;
use crate::db::metadata_repo;
use crate::domain::models::{
    EntryContext, EntryType, NewContextInput, NewEntryTypeInput, UpdateContextInput,
    UpdateEntryTypeInput, WorkspaceSyncScope,
};
use crate::error::AppError;
use crate::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn list_contexts_cmd(
    state: State<'_, AppState>,
    category_id: String,
) -> Result<Vec<EntryContext>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    if state
        .ensure_content_access(&session.db, ContentRef::Category(&category_id))
        .is_err()
    {
        return Ok(Vec::new());
    }
    metadata_repo::list_contexts_for_category(&session.db, &category_id)
}

#[tauri::command]
pub fn list_project_contexts_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<EntryContext>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    let access = state.content_access(&session.db)?;
    if access.is_project_closed(&project_id) {
        return Ok(Vec::new());
    }
    let mut contexts = metadata_repo::list_contexts_for_project(&session.db, &project_id)?;
    /* Contexts of a closed channel stay hidden until its password is entered */
    contexts.retain(|ctx| match ctx.category_id.as_deref() {
        Some(category_id) => !access.is_category_closed(&project_id, category_id),
        None => true,
    });
    Ok(contexts)
}

#[tauri::command]
pub fn create_context_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewContextInput,
) -> Result<EntryContext, AppError> {
    state.ensure_unlocked()?;
    if input
        .category_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_none()
    {
        return Err(AppError::Validation(
            "Channel (categoryId) is required to create a context".to_string(),
        ));
    }
    let created = {
        let session = state.lock_session();
        if let Some(category_id) = input.category_id.as_deref() {
            state.ensure_content_access(&session.db, ContentRef::Category(category_id))?;
        }
        if let Some(project_id) = input.project_id.as_deref() {
            state.ensure_content_access(&session.db, ContentRef::Project(project_id))?;
        }
        metadata_repo::create_context(&session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Metadata,
        created.project_id.clone(),
        created.category_id.clone(),
    );
    Ok(created)
}

#[tauri::command]
pub fn update_context_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateContextInput,
) -> Result<EntryContext, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Context(&input.id))?;
        metadata_repo::update_context(&session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Metadata,
        updated.project_id.clone(),
        updated.category_id.clone(),
    );
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        updated.project_id.clone(),
        updated.category_id.clone(),
    );
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        updated.project_id.clone(),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn delete_context_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    context_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let (project_id, category_id) = {
        let session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Context(&context_id))?;
        let existing = metadata_repo::get_context_by_id(&session.db, &context_id).ok();
        metadata_repo::delete_context(&session.db, &context_id)?;
        (
            existing.as_ref().and_then(|c| c.project_id.clone()),
            existing.and_then(|c| c.category_id),
        )
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Metadata,
        project_id.clone(),
        category_id.clone(),
    );
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        project_id.clone(),
        category_id,
    );
    emit_workspace_sync(&app, WorkspaceSyncScope::Kanban, project_id, None);
    Ok(())
}

#[tauri::command]
pub fn list_entry_types_cmd(
    state: State<'_, AppState>,
    category_id: String,
) -> Result<Vec<EntryType>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    if state
        .ensure_content_access(&session.db, ContentRef::Category(&category_id))
        .is_err()
    {
        return Ok(Vec::new());
    }
    metadata_repo::list_entry_types_for_category(&session.db, &category_id)
}

#[tauri::command]
pub fn create_entry_type_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewEntryTypeInput,
) -> Result<EntryType, AppError> {
    state.ensure_unlocked()?;
    if input
        .category_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_none()
    {
        return Err(AppError::Validation(
            "Channel (categoryId) is required to create an entry type".to_string(),
        ));
    }
    let created = {
        let session = state.lock_session();
        if let Some(category_id) = input.category_id.as_deref() {
            state.ensure_content_access(&session.db, ContentRef::Category(category_id))?;
        }
        if let Some(project_id) = input.project_id.as_deref() {
            state.ensure_content_access(&session.db, ContentRef::Project(project_id))?;
        }
        metadata_repo::create_entry_type(&session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Metadata,
        created.project_id.clone(),
        created.category_id.clone(),
    );
    Ok(created)
}

#[tauri::command]
pub fn update_entry_type_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateEntryTypeInput,
) -> Result<EntryType, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::EntryType(&input.id))?;
        metadata_repo::update_entry_type(&session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Metadata,
        updated.project_id.clone(),
        updated.category_id.clone(),
    );
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        updated.project_id.clone(),
        updated.category_id.clone(),
    );
    Ok(updated)
}

#[tauri::command]
pub fn delete_entry_type_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    type_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let (project_id, category_id) = {
        let session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::EntryType(&type_id))?;
        let existing = metadata_repo::get_entry_type_by_id(&session.db, &type_id).ok();
        metadata_repo::delete_entry_type(&session.db, &type_id)?;
        (
            existing.as_ref().and_then(|t| t.project_id.clone()),
            existing.and_then(|t| t.category_id),
        )
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Metadata,
        project_id.clone(),
        category_id.clone(),
    );
    emit_workspace_sync(&app, WorkspaceSyncScope::Entries, project_id, category_id);
    Ok(())
}

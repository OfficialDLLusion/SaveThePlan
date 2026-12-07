// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for collapsible Category Groups and Text Channels.

use crate::commands::window_cmds::emit_workspace_sync;
use crate::db::categories_repo;
use crate::db::content_locks_repo::ContentRef;
use crate::domain::models::{
    Category, CategoryGroup, CategoryPlacementInput, NewCategoryGroupInput, NewCategoryInput,
    UpdateCategoryGroupInput, UpdateCategoryInput, WorkspaceSyncScope,
};
use crate::error::AppError;
use crate::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn list_category_groups_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<CategoryGroup>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    if state
        .ensure_content_access(&session.db, ContentRef::Project(&project_id))
        .is_err()
    {
        return Ok(Vec::new());
    }
    categories_repo::list_category_groups_for_project(&session.db, &project_id)
}

#[tauri::command]
pub fn create_category_group_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewCategoryGroupInput,
) -> Result<CategoryGroup, AppError> {
    state.ensure_unlocked()?;
    let created = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&input.project_id))?;
        categories_repo::create_category_group(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(created.project_id.clone()),
        None,
    );
    Ok(created)
}

#[tauri::command]
pub fn update_category_group_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateCategoryGroupInput,
) -> Result<CategoryGroup, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::CategoryGroup(&input.id))?;
        categories_repo::update_category_group(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(updated.project_id.clone()),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn set_category_group_collapsed_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: String,
    is_collapsed: bool,
) -> Result<CategoryGroup, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::CategoryGroup(&group_id))?;
        categories_repo::set_category_group_collapsed(&mut session.db, &group_id, is_collapsed)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(updated.project_id.clone()),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn set_category_group_color_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: String,
    color_hex: Option<String>,
) -> Result<CategoryGroup, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::CategoryGroup(&group_id))?;
        categories_repo::set_category_group_color(
            &mut session.db,
            &group_id,
            color_hex.as_deref(),
        )?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(updated.project_id.clone()),
        None,
    );
    emit_workspace_sync(&app, WorkspaceSyncScope::Theme, Some(updated.project_id.clone()), None);
    Ok(updated)
}

#[tauri::command]
pub fn reorder_category_groups_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    ordered_group_ids: Vec<String>,
) -> Result<Vec<CategoryGroup>, AppError> {
    state.ensure_unlocked()?;
    let groups = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&project_id))?;
        categories_repo::reorder_category_groups(&mut session.db, &project_id, &ordered_group_ids)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(project_id),
        None,
    );
    Ok(groups)
}

#[tauri::command]
pub fn delete_category_group_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let project_id = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::CategoryGroup(&group_id))?;
        let existing = categories_repo::get_category_group_by_id(&session.db, &group_id)?;
        categories_repo::delete_category_group(&mut session.db, &group_id)?;
        existing.project_id
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(project_id),
        None,
    );
    Ok(())
}

#[tauri::command]
pub fn list_categories_cmd(
    state: State<'_, AppState>,
    project_id: String,
    include_archived: bool,
) -> Result<Vec<Category>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    let access = state.content_access(&session.db)?;
    if access.is_project_closed(&project_id) {
        return Ok(Vec::new());
    }
    let mut categories =
        categories_repo::list_categories_for_project(&session.db, &project_id, include_archived)?;
    /* A closed channel keeps its name in the sidebar, its description stays hidden */
    for category in categories
        .iter_mut()
        .filter(|c| access.is_category_closed(&project_id, &c.id))
    {
        category.description.clear();
    }
    Ok(categories)
}

#[tauri::command]
pub fn create_category_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewCategoryInput,
) -> Result<Category, AppError> {
    state.ensure_unlocked()?;
    let created = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&input.project_id))?;
        categories_repo::create_category(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(created.project_id.clone()),
        Some(created.id.clone()),
    );
    Ok(created)
}

#[tauri::command]
pub fn update_category_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateCategoryInput,
) -> Result<Category, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Category(&input.id))?;
        categories_repo::update_category(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(updated.project_id.clone()),
        Some(updated.id.clone()),
    );
    emit_workspace_sync(&app, WorkspaceSyncScope::Theme, Some(updated.project_id.clone()), Some(updated.id.clone()));
    Ok(updated)
}

#[tauri::command]
pub fn set_category_highlighted_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    category_id: String,
    is_highlighted: bool,
) -> Result<Category, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Category(&category_id))?;
        categories_repo::set_category_highlighted(&mut session.db, &category_id, is_highlighted)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(updated.project_id.clone()),
        Some(updated.id.clone()),
    );
    Ok(updated)
}

#[tauri::command]
pub fn set_category_color_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    category_id: String,
    color_hex: Option<String>,
) -> Result<Category, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Category(&category_id))?;
        categories_repo::set_category_color(&mut session.db, &category_id, color_hex.as_deref())?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(updated.project_id.clone()),
        Some(updated.id.clone()),
    );
    emit_workspace_sync(&app, WorkspaceSyncScope::Theme, Some(updated.project_id.clone()), Some(updated.id.clone()));
    Ok(updated)
}

#[tauri::command]
pub fn reorder_categories_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    ordered_ids: Vec<String>,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&project_id))?;
        categories_repo::reorder_categories(&mut session.db, &project_id, &ordered_ids)?;
    }
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(project_id),
        None,
    );
    Ok(())
}

#[tauri::command]
pub fn move_and_reorder_categories_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    placements: Vec<CategoryPlacementInput>,
) -> Result<Vec<Category>, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&project_id))?;
        categories_repo::move_and_reorder_categories(&mut session.db, &project_id, &placements)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(project_id),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn delete_category_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    category_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let project_id = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Category(&category_id))?;
        let vault_root = session.bootstrap.active_vault_dir.clone();
        let existing = categories_repo::get_category_by_id(&session.db, &category_id)?;
        categories_repo::delete_category(&mut session.db, &vault_root, &category_id)?;
        existing.project_id
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Categories,
        Some(project_id),
        Some(category_id),
    );
    Ok(())
}

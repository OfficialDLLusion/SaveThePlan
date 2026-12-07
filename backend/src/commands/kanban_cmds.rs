// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for dynamic Project Plan Kanban columns, tasks, and Entry task linking.

use crate::commands::window_cmds::emit_workspace_sync;
use crate::db::content_locks_repo::ContentRef;
use crate::db::kanban_repo;
use crate::domain::models::{
    Entry, KanbanColumn, KanbanTask, NewKanbanColumnInput, NewKanbanTaskInput,
    UpdateKanbanColumnInput, UpdateKanbanTaskInput, WorkspaceSyncScope,
};
use crate::error::AppError;
use crate::state::{AppState, ContentAccess};
use tauri::{AppHandle, State};

/// A task tied to a closed channel stays hidden until the channel's password is entered.
fn task_is_visible(access: &ContentAccess, task: &KanbanTask) -> bool {
    match task.category_id.as_deref() {
        Some(category_id) => !access.is_category_closed(&task.project_id, category_id),
        None => !access.is_project_closed(&task.project_id),
    }
}

/// The board places a dropped task among the tasks it shows; hidden tasks of closed channels
/// are skipped there, so the visible slot is mapped to its place in the whole column.
fn absolute_drop_position(
    column_tasks: &[KanbanTask],
    access: &ContentAccess,
    visible_position: usize,
) -> usize {
    column_tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| task_is_visible(access, task))
        .nth(visible_position)
        .map_or(column_tasks.len(), |(idx, _)| idx)
}

#[tauri::command]
pub fn list_kanban_columns_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<KanbanColumn>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    if state
        .ensure_content_access(&session.db, ContentRef::Project(&project_id))
        .is_err()
    {
        return Ok(Vec::new());
    }
    kanban_repo::list_kanban_columns(&session.db, &project_id)
}

#[tauri::command]
pub fn create_kanban_column_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewKanbanColumnInput,
) -> Result<KanbanColumn, AppError> {
    state.ensure_unlocked()?;
    let created = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&input.project_id))?;
        kanban_repo::create_kanban_column(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(created.project_id.clone()),
        None,
    );
    Ok(created)
}

#[tauri::command]
pub fn update_kanban_column_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateKanbanColumnInput,
) -> Result<KanbanColumn, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::KanbanColumn(&input.id))?;
        kanban_repo::update_kanban_column(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(updated.project_id.clone()),
        None,
    );
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        Some(updated.project_id.clone()),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn reorder_kanban_columns_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    ordered_column_ids: Vec<String>,
) -> Result<Vec<KanbanColumn>, AppError> {
    state.ensure_unlocked()?;
    let cols = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&project_id))?;
        kanban_repo::reorder_kanban_columns(&mut session.db, &project_id, &ordered_column_ids)?
    };
    emit_workspace_sync(&app, WorkspaceSyncScope::Kanban, Some(project_id), None);
    Ok(cols)
}

#[tauri::command]
pub fn delete_kanban_column_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    column_id: String,
    fallback_column_id: Option<String>,
) -> Result<Vec<KanbanColumn>, AppError> {
    state.ensure_unlocked()?;
    let (project_id, cols) = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::KanbanColumn(&column_id))?;
        let existing = kanban_repo::get_kanban_column_by_id(&session.db, &column_id)?;
        let cols = kanban_repo::delete_kanban_column(
            &mut session.db,
            &column_id,
            fallback_column_id.as_deref(),
        )?;
        (existing.project_id, cols)
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(project_id.clone()),
        None,
    );
    emit_workspace_sync(&app, WorkspaceSyncScope::Entries, Some(project_id), None);
    Ok(cols)
}

#[tauri::command]
pub fn list_kanban_tasks_cmd(
    state: State<'_, AppState>,
    project_id: String,
    category_id: Option<String>,
) -> Result<Vec<KanbanTask>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    let access = state.content_access(&session.db)?;
    if access.is_project_closed(&project_id) {
        return Ok(Vec::new());
    }
    let mut tasks =
        kanban_repo::list_kanban_tasks(&session.db, &project_id, category_id.as_deref())?;
    tasks.retain(|task| task_is_visible(&access, task));
    Ok(tasks)
}

#[tauri::command]
pub fn create_kanban_task_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewKanbanTaskInput,
) -> Result<KanbanTask, AppError> {
    state.ensure_unlocked()?;
    let created = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Project(&input.project_id))?;
        if let Some(category_id) = input.category_id.as_deref() {
            state.ensure_content_access(&session.db, ContentRef::Category(category_id))?;
        }
        if let Some(entry_id) = input.source_entry_id.as_deref() {
            state.ensure_content_access(&session.db, ContentRef::Entry(entry_id))?;
        }
        kanban_repo::create_kanban_task(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(created.project_id.clone()),
        created.category_id.clone(),
    );
    if created.source_entry_id.is_some() {
        emit_workspace_sync(
            &app,
            WorkspaceSyncScope::Entries,
            Some(created.project_id.clone()),
            created.category_id.clone(),
        );
    }
    Ok(created)
}

#[tauri::command]
pub fn update_kanban_task_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateKanbanTaskInput,
) -> Result<KanbanTask, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::KanbanTask(&input.id))?;
        if let Some(category_id) = input.category_id.as_deref() {
            state.ensure_content_access(&session.db, ContentRef::Category(category_id))?;
        }
        kanban_repo::update_kanban_task(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(updated.project_id.clone()),
        updated.category_id.clone(),
    );
    if updated.source_entry_id.is_some() {
        emit_workspace_sync(
            &app,
            WorkspaceSyncScope::Entries,
            Some(updated.project_id.clone()),
            updated.category_id.clone(),
        );
    }
    Ok(updated)
}

#[tauri::command]
pub fn move_kanban_task_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    target_column_id: String,
    target_position: usize,
) -> Result<Vec<KanbanTask>, AppError> {
    state.ensure_unlocked()?;
    let (project_id, has_linked_entry, tasks) = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::KanbanTask(&task_id))?;
        let existing = kanban_repo::get_kanban_task_by_id(&session.db, &task_id)?;
        let access = state.content_access(&session.db)?;
        let target_column = kanban_repo::resolve_project_column(
            &session.db,
            &existing.project_id,
            Some(&target_column_id),
            Some(&target_column_id),
        )?;
        let column_tasks: Vec<KanbanTask> =
            kanban_repo::list_kanban_tasks(&session.db, &existing.project_id, None)?
                .into_iter()
                .filter(|task| task.column_id == target_column.id && task.id != task_id)
                .collect();
        let position = absolute_drop_position(&column_tasks, &access, target_position);
        let mut tasks =
            kanban_repo::move_kanban_task(&mut session.db, &task_id, &target_column_id, position)?;
        tasks.retain(|task| task_is_visible(&access, task));
        (
            existing.project_id,
            existing.source_entry_id.is_some(),
            tasks,
        )
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(project_id.clone()),
        None,
    );
    if has_linked_entry {
        emit_workspace_sync(&app, WorkspaceSyncScope::Entries, Some(project_id), None);
    }
    Ok(tasks)
}

#[tauri::command]
pub fn link_entry_to_kanban_task_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    entry_id: String,
    task_id: Option<String>,
) -> Result<Entry, AppError> {
    state.ensure_unlocked()?;
    let entry = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Entry(&entry_id))?;
        if let Some(task_id) = task_id.as_deref() {
            state.ensure_content_access(&session.db, ContentRef::KanbanTask(task_id))?;
        }
        kanban_repo::link_entry_to_kanban_task(&mut session.db, &entry_id, task_id.as_deref())?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        Some(entry.project_id.clone()),
        Some(entry.category_id.clone()),
    );
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(entry.project_id.clone()),
        Some(entry.category_id.clone()),
    );
    Ok(entry)
}

#[tauri::command]
pub fn set_entry_kanban_column_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    entry_id: String,
    target_column_id: String,
) -> Result<Entry, AppError> {
    state.ensure_unlocked()?;
    let entry = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Entry(&entry_id))?;
        kanban_repo::set_entry_linked_task_column(&mut session.db, &entry_id, &target_column_id)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        Some(entry.project_id.clone()),
        Some(entry.category_id.clone()),
    );
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(entry.project_id.clone()),
        Some(entry.category_id.clone()),
    );
    Ok(entry)
}

#[tauri::command]
pub fn delete_kanban_task_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let (project_id, has_linked_entry) = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::KanbanTask(&task_id))?;
        let vault_root = session.bootstrap.active_vault_dir.clone();
        let existing = kanban_repo::get_kanban_task_by_id(&session.db, &task_id)?;
        kanban_repo::delete_kanban_task(&mut session.db, &vault_root, &task_id)?;
        (existing.project_id, existing.source_entry_id.is_some())
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Kanban,
        Some(project_id.clone()),
        None,
    );
    if has_linked_entry {
        emit_workspace_sync(&app, WorkspaceSyncScope::Entries, Some(project_id), None);
    }
    Ok(())
}

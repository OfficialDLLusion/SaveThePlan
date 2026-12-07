// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for Category stream Entries, Pinned entries, Backlinks, Topics, and Attachments.

use crate::commands::window_cmds::emit_workspace_sync;
use crate::db::content_locks_repo::ContentRef;
use crate::db::{entries_repo, links_repo};
use crate::domain::models::{
    Backlink, Entry, NewEntryInput, Topic, UpdateEntryInput, WorkspaceSyncScope,
};
use crate::error::AppError;
use crate::state::AppState;
use std::path::Path;
use std::process::Command;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn list_entries_cmd(
    state: State<'_, AppState>,
    category_id: String,
) -> Result<Vec<Entry>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    if state
        .ensure_content_access(&session.db, ContentRef::Category(&category_id))
        .is_err()
    {
        return Ok(Vec::new());
    }
    entries_repo::list_entries_for_category(&session.db, &category_id)
}

#[tauri::command]
pub fn list_pinned_entries_cmd(
    state: State<'_, AppState>,
    category_id: String,
) -> Result<Vec<Entry>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    if state
        .ensure_content_access(&session.db, ContentRef::Category(&category_id))
        .is_err()
    {
        return Ok(Vec::new());
    }
    entries_repo::list_pinned_entries_for_category(&session.db, &category_id)
}

#[tauri::command]
pub fn get_entry_cmd(state: State<'_, AppState>, entry_id: String) -> Result<Entry, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    state.ensure_content_access(&session.db, ContentRef::Entry(&entry_id))?;
    entries_repo::get_entry_by_id(&session.db, &entry_id)
}

#[tauri::command]
pub fn create_entry_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewEntryInput,
) -> Result<Entry, AppError> {
    state.ensure_unlocked()?;
    state.ensure_source_files_approved(
        input.attachment_source_paths.iter().map(String::as_str),
        crate::domain::source_registry::UNAPPROVED_ATTACHMENT_MESSAGE,
    )?;
    let created = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Category(&input.category_id))?;
        state.ensure_content_access(&session.db, ContentRef::Project(&input.project_id))?;
        entries_repo::create_entry(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        Some(created.project_id.clone()),
        Some(created.category_id.clone()),
    );
    Ok(created)
}

#[tauri::command]
pub fn update_entry_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateEntryInput,
) -> Result<Entry, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Entry(&input.id))?;
        entries_repo::update_entry(&mut session.db, &input)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        Some(updated.project_id.clone()),
        Some(updated.category_id.clone()),
    );
    Ok(updated)
}

#[tauri::command]
pub fn set_entry_pinned_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    entry_id: String,
    is_pinned: bool,
) -> Result<Entry, AppError> {
    state.ensure_unlocked()?;
    let updated = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Entry(&entry_id))?;
        entries_repo::set_entry_pinned(&mut session.db, &entry_id, is_pinned)?
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        Some(updated.project_id.clone()),
        Some(updated.category_id.clone()),
    );
    Ok(updated)
}

#[tauri::command]
pub fn delete_entry_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    entry_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let (project_id, category_id) = {
        let mut session = state.lock_session();
        state.ensure_content_access(&session.db, ContentRef::Entry(&entry_id))?;
        let vault_root = session.bootstrap.active_vault_dir.clone();
        let existing = entries_repo::get_entry_by_id(&session.db, &entry_id)?;
        entries_repo::delete_entry(&mut session.db, &vault_root, &entry_id)?;
        (existing.project_id, existing.category_id)
    };
    emit_workspace_sync(
        &app,
        WorkspaceSyncScope::Entries,
        Some(project_id.clone()),
        Some(category_id),
    );
    emit_workspace_sync(&app, WorkspaceSyncScope::Kanban, Some(project_id), None);
    Ok(())
}

#[tauri::command]
pub fn list_category_backlinks_cmd(
    state: State<'_, AppState>,
    category_id: String,
) -> Result<Vec<Backlink>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    if state
        .ensure_content_access(&session.db, ContentRef::Category(&category_id))
        .is_err()
    {
        return Ok(Vec::new());
    }
    let access = state.content_access(&session.db)?;
    let mut backlinks =
        links_repo::list_incoming_backlinks_for_category(&session.db, &category_id)?;
    /* Links written in a closed channel are not shown, their excerpt would reveal its text */
    backlinks.retain(|link| !access.is_category_closed(&link.project_id, &link.source_category_id));
    Ok(backlinks)
}

#[tauri::command]
pub fn list_project_topics_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<Topic>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    if state
        .ensure_content_access(&session.db, ContentRef::Project(&project_id))
        .is_err()
    {
        return Ok(Vec::new());
    }
    links_repo::list_topics_for_project(&session.db, &project_id)
}

#[tauri::command]
pub fn list_entry_ids_by_topic_cmd(
    state: State<'_, AppState>,
    project_id: String,
    tag_normalized: String,
) -> Result<Vec<String>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    let access = state.content_access(&session.db)?;
    if access.is_project_closed(&project_id) {
        return Ok(Vec::new());
    }
    let entry_ids = links_repo::list_entry_ids_by_topic(&session.db, &project_id, &tag_normalized)?;
    if access.closed_categories.is_empty() {
        return Ok(entry_ids);
    }
    let mut visible = Vec::with_capacity(entry_ids.len());
    for entry_id in entry_ids {
        if state
            .ensure_content_access(&session.db, ContentRef::Entry(&entry_id))
            .is_ok()
        {
            visible.push(entry_id);
        }
    }
    Ok(visible)
}

#[tauri::command]
pub fn reveal_vault_file_in_explorer_cmd(
    state: State<'_, AppState>,
    stored_vault_path: String,
) -> Result<(), AppError> {
    use crate::storage::path_safety::canonical_shell_path;

    state.ensure_unlocked()?;
    let vault_root = state.lock_session().bootstrap.active_vault_dir.clone();
    let target = Path::new(stored_vault_path.trim());
    ensure_revealable(&state, &vault_root, target)?;
    if !target.exists() {
        return Err(AppError::Validation(
            "Requested local file does not exist on disk".to_string(),
        ));
    }
    let canonical_target = canonical_shell_path(target)?;

    Command::new("explorer.exe")
        .arg("/select,")
        .arg(&canonical_target)
        .spawn()
        .map_err(|err| {
            AppError::Storage(format!("Unable to reveal file in Windows Explorer: {err}"))
        })?;
    Ok(())
}

/* Vault items, or a staged file the user picked or dropped in this session; nothing else */
fn ensure_revealable(state: &AppState, vault_root: &Path, target: &Path) -> Result<(), AppError> {
    match crate::storage::path_safety::ensure_strictly_inside(vault_root, target) {
        Err(refusal) if !state.is_source_file_approved(target) => Err(refusal),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn reveals_vault_items_and_approved_staged_files_only() {
        let sandbox = env::temp_dir().join(format!(
            "stp_reveal_{}",
            &Uuid::new_v4().simple().to_string()[..12]
        ));
        let state = AppState::initialize_with_config_dir(sandbox.join("cfg"), false).unwrap();
        let vault_root = state.lock_session().bootstrap.active_vault_dir.clone();

        let vault_file = vault_root.join("projects").join("demo").join("note.md");
        let pictures = sandbox.join("Pictures");
        let staged = pictures.join("screenshot.png");
        let sibling = pictures.join("private.png");
        fs::create_dir_all(vault_file.parent().unwrap()).unwrap();
        fs::create_dir_all(&pictures).unwrap();
        for file in [&vault_file, &staged, &sibling] {
            fs::write(file, b"payload").unwrap();
        }

        ensure_revealable(&state, &vault_root, &vault_file).unwrap();
        assert!(matches!(
            ensure_revealable(&state, &vault_root, &staged),
            Err(AppError::Validation(_))
        ));

        /* Picking or dropping the file approves it; its folder and siblings stay refused */
        assert_eq!(state.approve_source_files(&[&staged]), 1);
        ensure_revealable(&state, &vault_root, &staged).unwrap();
        for refused in [&sibling, &pictures] {
            assert!(matches!(
                ensure_revealable(&state, &vault_root, refused),
                Err(AppError::Validation(_))
            ));
        }

        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

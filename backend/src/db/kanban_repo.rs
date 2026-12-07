// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository for dynamic Project Plan Kanban columns, tasks, and direct Entry linking.

use crate::db::categories_repo::get_category_by_id;
use crate::db::entries_repo::get_entry_by_id;
use crate::db::metadata_repo::get_context_by_id;
use crate::db::projects_repo::get_project_by_id;
use crate::domain::models::{
    validate_hex_color, validate_non_empty_trimmed, Entry, KanbanColumn, KanbanPriority,
    KanbanTask, NewKanbanColumnInput, NewKanbanTaskInput, UpdateKanbanColumnInput,
    UpdateKanbanTaskInput,
};
use crate::error::AppError;
use crate::storage::path_safety::{ensure_inside_vault_projects, vault_root_of_index};
use crate::storage::vault_layout::{build_windows_safe_slug, kanban_task_file_path};
use crate::storage::vault_sync::{
    ensure_write_targets_inside, entry_write_targets, kanban_columns_write_targets,
    kanban_task_write_targets, remove_kanban_task_from_vault, sync_entry_to_vault,
    sync_kanban_columns_to_vault, sync_kanban_task_to_vault,
};
use crate::storage::vault_trash::rollback_staged_removal;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;
use uuid::Uuid;

const DEFAULT_COLUMN_COLOR_HEX: &str = "#E5B842";

/* ========================================================================== */
/* Dynamic User Customizable Kanban Columns                                   */
/* ========================================================================== */

pub fn list_kanban_columns(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<KanbanColumn>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, slug, name, color_hex, is_done_column, position, created_at, updated_at
         FROM kanban_columns
         WHERE project_id = ?1
         ORDER BY position ASC, created_at ASC",
    )?;
    let rows = stmt.query_map(params![project_id], map_column_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn get_kanban_column_by_id(
    conn: &Connection,
    column_id: &str,
) -> Result<KanbanColumn, AppError> {
    conn.query_row(
        "SELECT id, project_id, slug, name, color_hex, is_done_column, position, created_at, updated_at
         FROM kanban_columns
         WHERE id = ?1",
        params![column_id],
        map_column_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Project Plan column not found: {column_id}")))
}

pub fn resolve_project_column(
    conn: &Connection,
    project_id: &str,
    column_id: Option<&str>,
    status_slug: Option<&str>,
) -> Result<KanbanColumn, AppError> {
    if let Some(raw_cid) = column_id {
        let trimmed = raw_cid.trim();
        if !trimmed.is_empty() {
            if let Some(found) = conn
                .query_row(
                    "SELECT id, project_id, slug, name, color_hex, is_done_column, position, created_at, updated_at
                     FROM kanban_columns
                     WHERE project_id = ?1 AND (id = ?2 OR slug = ?2)
                     LIMIT 1",
                    params![project_id, trimmed],
                    map_column_row,
                )
                .optional()?
            {
                return Ok(found);
            }
            return Err(AppError::Validation(format!(
                "Selected Project Plan column does not exist in this project: {trimmed}"
            )));
        }
    }

    if let Some(raw_slug) = status_slug {
        let trimmed = raw_slug.trim();
        if !trimmed.is_empty() {
            if let Some(found) = conn
                .query_row(
                    "SELECT id, project_id, slug, name, color_hex, is_done_column, position, created_at, updated_at
                     FROM kanban_columns
                     WHERE project_id = ?1 AND (slug = ?2 OR id = ?2)
                     LIMIT 1",
                    params![project_id, trimmed],
                    map_column_row,
                )
                .optional()?
            {
                return Ok(found);
            }
        }
    }

    conn.query_row(
        "SELECT id, project_id, slug, name, color_hex, is_done_column, position, created_at, updated_at
         FROM kanban_columns
         WHERE project_id = ?1
         ORDER BY position ASC, created_at ASC
         LIMIT 1",
        params![project_id],
        map_column_row,
    )
    .optional()?
    .ok_or_else(|| {
        AppError::Validation("Project has no configured Project Plan columns".to_string())
    })
}

pub fn create_kanban_column(
    conn: &mut Connection,
    input: &NewKanbanColumnInput,
) -> Result<KanbanColumn, AppError> {
    let project = get_project_by_id(conn, &input.project_id)?;
    let name = validate_non_empty_trimmed(&input.name, "Column name")?;
    let color_hex = match &input.color_hex {
        Some(raw) if !raw.trim().is_empty() => validate_hex_color(raw)?,
        _ => DEFAULT_COLUMN_COLOR_HEX.to_string(),
    };
    let is_done = input.is_done_column.unwrap_or(false);
    let slug = allocate_unique_column_slug(conn, &project.id, &name)?;
    let id = format!("kcol_{}", Uuid::new_v4().simple());
    let now_ms = Utc::now().timestamp_millis();
    /* Column changes rewrite kanban\columns.json in the stored project folder, so a folder
    outside the vault, or an outward junction at <project>\kanban, refuses them before the
    database is touched */
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &kanban_columns_write_targets(project_dir))?;

    let tx = conn.transaction()?;
    let position: i64 = tx.query_row(
        "SELECT CASE WHEN COUNT(*) = 0 THEN 0 ELSE MAX(position) + 1 END
         FROM kanban_columns
         WHERE project_id = ?1",
        params![project.id],
        |r| r.get(0),
    )?;

    tx.execute(
        "INSERT INTO kanban_columns (
            id, project_id, slug, name, color_hex, is_done_column, position, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            project.id,
            slug,
            name,
            color_hex,
            i64::from(is_done),
            position,
            now_ms,
            now_ms,
        ],
    )?;
    tx.commit()?;

    let all_cols = list_kanban_columns(conn, &project.id)?;
    sync_kanban_columns_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &all_cols,
    )?;
    get_kanban_column_by_id(conn, &id)
}

pub fn update_kanban_column(
    conn: &mut Connection,
    input: &UpdateKanbanColumnInput,
) -> Result<KanbanColumn, AppError> {
    let existing = get_kanban_column_by_id(conn, &input.id)?;
    let project = get_project_by_id(conn, &existing.project_id)?;
    let name = validate_non_empty_trimmed(&input.name, "Column name")?;
    let color_hex = match &input.color_hex {
        Some(raw) if !raw.trim().is_empty() => validate_hex_color(raw)?,
        _ => existing.color_hex.clone(),
    };
    let is_done = input.is_done_column.unwrap_or(existing.is_done_column);
    let now_ms = Utc::now().timestamp_millis();
    /* The column list, every task in the column and their linked entries are rewritten after
    the commit, so all of their stored paths are checked first */
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &kanban_columns_write_targets(project_dir))?;
    let tasks_in_col = list_task_ids_in_column(conn, &input.id)?;
    ensure_task_files_inside_vault(conn, &vault_root, &tasks_in_col, true)?;

    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE kanban_columns
         SET name = ?1, color_hex = ?2, is_done_column = ?3, updated_at = ?4
         WHERE id = ?5",
        params![name, color_hex, i64::from(is_done), now_ms, input.id],
    )?;

    if is_done != existing.is_done_column {
        if is_done {
            tx.execute(
                "UPDATE kanban_tasks
                 SET completed_at = COALESCE(completed_at, ?1), updated_at = ?1
                 WHERE column_id = ?2",
                params![now_ms, input.id],
            )?;
        } else {
            tx.execute(
                "UPDATE kanban_tasks
                 SET completed_at = NULL, updated_at = ?1
                 WHERE column_id = ?2",
                params![now_ms, input.id],
            )?;
        }
    }
    tx.commit()?;

    let all_cols = list_kanban_columns(conn, &project.id)?;
    sync_kanban_columns_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &all_cols,
    )?;

    for tid in tasks_in_col {
        let refreshed = get_kanban_task_by_id(conn, &tid)?;
        sync_kanban_task_to_vault(&vault_root, &refreshed)?;
        sync_linked_entry_vault_if_present(
            conn,
            &vault_root,
            refreshed.source_entry_id.as_deref(),
        )?;
    }

    get_kanban_column_by_id(conn, &input.id)
}

pub fn reorder_kanban_columns(
    conn: &mut Connection,
    project_id: &str,
    ordered_column_ids: &[String],
) -> Result<Vec<KanbanColumn>, AppError> {
    let project = get_project_by_id(conn, project_id)?;
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &kanban_columns_write_targets(project_dir))?;
    let now_ms = Utc::now().timestamp_millis();

    let tx = conn.transaction()?;
    for (idx, cid) in ordered_column_ids.iter().enumerate() {
        tx.execute(
            "UPDATE kanban_columns
             SET position = ?1, updated_at = ?2
             WHERE id = ?3 AND project_id = ?4",
            params![idx as i64, now_ms, cid, project_id],
        )?;
    }
    tx.commit()?;

    let all_cols = list_kanban_columns(conn, project_id)?;
    sync_kanban_columns_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &all_cols,
    )?;
    Ok(all_cols)
}

pub fn delete_kanban_column(
    conn: &mut Connection,
    column_id: &str,
    fallback_column_id: Option<&str>,
) -> Result<Vec<KanbanColumn>, AppError> {
    let existing = get_kanban_column_by_id(conn, column_id)?;
    let project = get_project_by_id(conn, &existing.project_id)?;

    let all_before = list_kanban_columns(conn, &project.id)?;
    if all_before.len() <= 1 {
        return Err(AppError::Validation(
            "Project Plan must retain at least one column".to_string(),
        ));
    }

    let destination = if let Some(raw_fb) = fallback_column_id {
        let trimmed = raw_fb.trim();
        if trimmed.is_empty() || trimmed == column_id {
            all_before
                .iter()
                .find(|c| c.id != column_id)
                .cloned()
                .unwrap()
        } else {
            let fb = get_kanban_column_by_id(conn, trimmed)?;
            if fb.project_id != project.id || fb.id == column_id {
                return Err(AppError::Validation(
                    "Fallback column must belong to the same project".to_string(),
                ));
            }
            fb
        }
    } else {
        all_before
            .iter()
            .find(|c| c.id != column_id)
            .cloned()
            .unwrap()
    };

    let moving_task_ids = list_task_ids_in_column(conn, column_id)?;
    let now_ms = Utc::now().timestamp_millis();
    /* The moved tasks, their linked entries and the column list are rewritten after the commit */
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &kanban_columns_write_targets(project_dir))?;
    ensure_task_files_inside_vault(conn, &vault_root, &moving_task_ids, true)?;

    let tx = conn.transaction()?;
    if !moving_task_ids.is_empty() {
        let mut base_pos: i64 = tx.query_row(
            "SELECT CASE WHEN COUNT(*) = 0 THEN 0 ELSE MAX(position) + 1 END
             FROM kanban_tasks
             WHERE column_id = ?1",
            params![destination.id],
            |r| r.get(0),
        )?;

        for tid in &moving_task_ids {
            if destination.is_done_column {
                tx.execute(
                    "UPDATE kanban_tasks
                     SET column_id = ?1,
                         status = ?2,
                         position = ?3,
                         completed_at = COALESCE(completed_at, ?4),
                         updated_at = ?4
                     WHERE id = ?5",
                    params![destination.id, destination.slug, base_pos, now_ms, tid],
                )?;
            } else {
                tx.execute(
                    "UPDATE kanban_tasks
                     SET column_id = ?1,
                         status = ?2,
                         position = ?3,
                         completed_at = NULL,
                         updated_at = ?4
                     WHERE id = ?5",
                    params![destination.id, destination.slug, base_pos, now_ms, tid],
                )?;
            }
            base_pos += 1;
        }
    }

    tx.execute("DELETE FROM kanban_columns WHERE id = ?1", params![column_id])?;

    let remaining_ids: Vec<String> = {
        let mut stmt = tx.prepare(
            "SELECT id FROM kanban_columns
             WHERE project_id = ?1
             ORDER BY position ASC, created_at ASC",
        )?;
        let mapped = stmt.query_map(params![project.id], |r| r.get(0))?;
        let mut ids = Vec::new();
        for item in mapped {
            ids.push(item?);
        }
        ids
    };
    for (idx, cid) in remaining_ids.iter().enumerate() {
        tx.execute(
            "UPDATE kanban_columns SET position = ?1, updated_at = ?2 WHERE id = ?3",
            params![idx as i64, now_ms, cid],
        )?;
    }
    tx.commit()?;

    for tid in &moving_task_ids {
        let refreshed = get_kanban_task_by_id(conn, tid)?;
        sync_kanban_task_to_vault(&vault_root, &refreshed)?;
        sync_linked_entry_vault_if_present(
            conn,
            &vault_root,
            refreshed.source_entry_id.as_deref(),
        )?;
    }

    let updated_cols = list_kanban_columns(conn, &project.id)?;
    sync_kanban_columns_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &updated_cols,
    )?;
    Ok(updated_cols)
}

/* ========================================================================== */
/* Kanban Tasks & Direct One to One Entry Linking                             */
/* ========================================================================== */

pub fn create_kanban_task(
    conn: &mut Connection,
    input: &NewKanbanTaskInput,
) -> Result<KanbanTask, AppError> {
    let project = get_project_by_id(conn, &input.project_id)?;
    if let Some(ref cat_id) = input.category_id {
        let cat = get_category_by_id(conn, cat_id)?;
        if cat.project_id != project.id {
            return Err(AppError::Validation(
                "Kanban task channel must belong to the same project".to_string(),
            ));
        }
    }

    let clean_context_id = match &input.context_id {
        Some(raw) if !raw.trim().is_empty() => {
            let trimmed = raw.trim();
            let ctx = get_context_by_id(conn, trimmed)?;
            if ctx.project_id.as_deref() != Some(project.id.as_str()) {
                return Err(AppError::Validation(
                    "Kanban task context must belong to the same project".to_string(),
                ));
            }
            Some(ctx.id)
        }
        _ => None,
    };

    let clean_source_entry_id = match &input.source_entry_id {
        Some(raw) if !raw.trim().is_empty() => {
            let trimmed = raw.trim();
            let entry = get_entry_by_id(conn, trimmed)?;
            if entry.project_id != project.id {
                return Err(AppError::Validation(
                    "Linked channel entry must belong to the same project".to_string(),
                ));
            }
            let existing_link: i64 = conn.query_row(
                "SELECT COUNT(*) FROM kanban_tasks WHERE source_entry_id = ?1",
                params![trimmed],
                |r| r.get(0),
            )?;
            if existing_link > 0 {
                return Err(AppError::Validation(
                    "This channel entry is already linked to a Project Plan task".to_string(),
                ));
            }
            Some(trimmed.to_string())
        }
        _ => None,
    };

    let target_col = resolve_project_column(
        conn,
        &project.id,
        input.column_id.as_deref(),
        input.status.as_deref(),
    )?;

    let title = validate_non_empty_trimmed(&input.title, "Task title")?;
    let description = input.description.clone().unwrap_or_default();
    let priority = input.priority.unwrap_or(KanbanPriority::Normal);

    /* The task file is built from the stored project folder and the linked entry file is
    rewritten afterwards, so the folder and both files are checked before the insert; an outward
    junction at <project>\kanban refuses the task before the database changes */
    let vault_root = vault_root_of_index(conn)?;
    ensure_inside_vault_projects(&vault_root, Path::new(&project.vault_folder_path))?;
    ensure_linked_entry_file_inside_vault(conn, &vault_root, clean_source_entry_id.as_deref())?;

    let task_id = format!("tsk_{}", Uuid::new_v4().simple());
    let task_file_buf = kanban_task_file_path(Path::new(&project.vault_folder_path), &task_id);
    ensure_write_targets_inside(&vault_root, &kanban_task_write_targets(&task_file_buf))?;
    let vault_file_path = task_file_buf.to_string_lossy().to_string();
    let now_ms = Utc::now().timestamp_millis();
    let completed_at = if target_col.is_done_column {
        Some(now_ms)
    } else {
        None
    };

    let tx = conn.transaction()?;
    let position: i64 = tx.query_row(
        "SELECT CASE WHEN COUNT(*) = 0 THEN 0 ELSE MAX(position) + 1 END
         FROM kanban_tasks
         WHERE project_id = ?1 AND column_id = ?2",
        params![project.id, target_col.id],
        |r| r.get(0),
    )?;

    tx.execute(
        "INSERT INTO kanban_tasks (
            id, project_id, column_id, category_id, source_entry_id, context_id,
            title, description, status, priority, position,
            vault_file_path, completed_at, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            task_id,
            project.id,
            target_col.id,
            input.category_id,
            clean_source_entry_id,
            clean_context_id,
            title,
            description,
            target_col.slug,
            priority.as_str(),
            position,
            vault_file_path,
            completed_at,
            now_ms,
            now_ms,
        ],
    )?;
    tx.commit()?;

    let created = get_kanban_task_by_id(conn, &task_id)?;
    sync_kanban_task_to_vault(&vault_root, &created)?;
    sync_linked_entry_vault_if_present(conn, &vault_root, created.source_entry_id.as_deref())?;
    Ok(created)
}

pub fn get_kanban_task_by_id(conn: &Connection, task_id: &str) -> Result<KanbanTask, AppError> {
    conn.query_row(
        "SELECT k.id, k.project_id, k.column_id, kc.name, kc.color_hex, kc.is_done_column,
                k.category_id, c.name, k.source_entry_id, k.context_id,
                k.title, k.description, kc.slug, k.priority, k.position,
                k.vault_file_path, k.completed_at, k.created_at, k.updated_at
         FROM kanban_tasks k
         INNER JOIN kanban_columns kc ON kc.id = k.column_id
         LEFT JOIN categories c ON c.id = k.category_id
         WHERE k.id = ?1",
        params![task_id],
        map_kanban_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Kanban task not found: {task_id}")))
}

pub fn list_kanban_tasks(
    conn: &Connection,
    project_id: &str,
    category_filter: Option<&str>,
) -> Result<Vec<KanbanTask>, AppError> {
    let mut out = Vec::new();

    if let Some(cat_id) = category_filter {
        let mut stmt = conn.prepare(
            "SELECT k.id, k.project_id, k.column_id, kc.name, kc.color_hex, kc.is_done_column,
                    k.category_id, c.name, k.source_entry_id, k.context_id,
                    k.title, k.description, kc.slug, k.priority, k.position,
                    k.vault_file_path, k.completed_at, k.created_at, k.updated_at
             FROM kanban_tasks k
             INNER JOIN kanban_columns kc ON kc.id = k.column_id
             LEFT JOIN categories c ON c.id = k.category_id
             WHERE k.project_id = ?1 AND k.category_id = ?2
             ORDER BY kc.position ASC, k.position ASC, k.created_at ASC",
        )?;
        let rows = stmt.query_map(params![project_id, cat_id], map_kanban_row)?;
        for r in rows {
            out.push(r?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT k.id, k.project_id, k.column_id, kc.name, kc.color_hex, kc.is_done_column,
                    k.category_id, c.name, k.source_entry_id, k.context_id,
                    k.title, k.description, kc.slug, k.priority, k.position,
                    k.vault_file_path, k.completed_at, k.created_at, k.updated_at
             FROM kanban_tasks k
             INNER JOIN kanban_columns kc ON kc.id = k.column_id
             LEFT JOIN categories c ON c.id = k.category_id
             WHERE k.project_id = ?1
             ORDER BY kc.position ASC, k.position ASC, k.created_at ASC",
        )?;
        let rows = stmt.query_map(params![project_id], map_kanban_row)?;
        for r in rows {
            out.push(r?);
        }
    }

    Ok(out)
}

pub fn update_kanban_task(
    conn: &mut Connection,
    input: &UpdateKanbanTaskInput,
) -> Result<KanbanTask, AppError> {
    let existing = get_kanban_task_by_id(conn, &input.id)?;
    if let Some(ref cat_id) = input.category_id {
        let cat = get_category_by_id(conn, cat_id)?;
        if cat.project_id != existing.project_id {
            return Err(AppError::Validation(
                "Kanban task channel must belong to the same project".to_string(),
            ));
        }
    }

    let clean_context_id = match &input.context_id {
        Some(raw) if !raw.trim().is_empty() => {
            let trimmed = raw.trim();
            let ctx = get_context_by_id(conn, trimmed)?;
            let is_unchanged_legacy_global =
                ctx.project_id.is_none() && existing.context_id.as_deref() == Some(trimmed);
            if ctx.project_id.as_deref() != Some(existing.project_id.as_str())
                && !is_unchanged_legacy_global
            {
                return Err(AppError::Validation(
                    "Kanban task context must belong to the same project".to_string(),
                ));
            }
            Some(ctx.id)
        }
        _ => None,
    };

    let target_col = resolve_project_column(
        conn,
        &existing.project_id,
        input.column_id.as_deref(),
        input.status.as_deref(),
    )?;

    let title = validate_non_empty_trimmed(&input.title, "Task title")?;
    let now_ms = Utc::now().timestamp_millis();
    let completed_at = if target_col.is_done_column {
        Some(existing.completed_at.unwrap_or(now_ms))
    } else {
        None
    };
    /* The task file and the linked entry file are rewritten after the update */
    let vault_root = vault_root_of_index(conn)?;
    let task_file = Path::new(&existing.vault_file_path);
    ensure_write_targets_inside(&vault_root, &kanban_task_write_targets(task_file))?;
    ensure_linked_entry_file_inside_vault(conn, &vault_root, existing.source_entry_id.as_deref())?;

    conn.execute(
        "UPDATE kanban_tasks
         SET column_id = ?1,
             category_id = ?2,
             context_id = ?3,
             title = ?4,
             description = ?5,
             status = ?6,
             priority = ?7,
             position = ?8,
             completed_at = ?9,
             updated_at = ?10
         WHERE id = ?11",
        params![
            target_col.id,
            input.category_id,
            clean_context_id,
            title,
            input.description,
            target_col.slug,
            input.priority.as_str(),
            input.position,
            completed_at,
            now_ms,
            input.id,
        ],
    )?;

    let updated = get_kanban_task_by_id(conn, &input.id)?;
    sync_kanban_task_to_vault(&vault_root, &updated)?;
    sync_linked_entry_vault_if_present(conn, &vault_root, updated.source_entry_id.as_deref())?;
    Ok(updated)
}

pub fn move_kanban_task(
    conn: &mut Connection,
    task_id: &str,
    target_column_key: &str,
    target_position: usize,
) -> Result<Vec<KanbanTask>, AppError> {
    let moving = get_kanban_task_by_id(conn, task_id)?;
    let target_col = resolve_project_column(
        conn,
        &moving.project_id,
        Some(target_column_key),
        Some(target_column_key),
    )?;
    let now_ms = Utc::now().timestamp_millis();
    let completed_at = if target_col.is_done_column {
        Some(moving.completed_at.unwrap_or(now_ms))
    } else {
        None
    };
    /* Every task in the source and target columns is renumbered and rewritten after the commit,
    and so is the entry linked to the moved task */
    let vault_root = vault_root_of_index(conn)?;
    let target_ids = list_task_ids_in_column(conn, &target_col.id)?;
    ensure_task_files_inside_vault(conn, &vault_root, &target_ids, false)?;
    if moving.column_id != target_col.id {
        let source_ids = list_task_ids_in_column(conn, &moving.column_id)?;
        ensure_task_files_inside_vault(conn, &vault_root, &source_ids, false)?;
    }
    ensure_linked_entry_file_inside_vault(conn, &vault_root, moving.source_entry_id.as_deref())?;

    let tx = conn.transaction()?;

    let mut dest_ids: Vec<String> = {
        let mut stmt = tx.prepare(
            "SELECT id FROM kanban_tasks
             WHERE project_id = ?1 AND column_id = ?2 AND id != ?3
             ORDER BY position ASC, created_at ASC",
        )?;
        let mapped = stmt.query_map(
            params![moving.project_id, target_col.id, task_id],
            |r| r.get(0),
        )?;
        let mut ids = Vec::new();
        for item in mapped {
            ids.push(item?);
        }
        ids
    };

    let clamped_idx = target_position.min(dest_ids.len());
    dest_ids.insert(clamped_idx, task_id.to_string());

    tx.execute(
        "UPDATE kanban_tasks
         SET column_id = ?1, status = ?2, completed_at = ?3, updated_at = ?4
         WHERE id = ?5",
        params![target_col.id, target_col.slug, completed_at, now_ms, task_id],
    )?;

    for (idx, id) in dest_ids.iter().enumerate() {
        tx.execute(
            "UPDATE kanban_tasks SET position = ?1, updated_at = ?2 WHERE id = ?3",
            params![idx as i64, now_ms, id],
        )?;
    }

    let mut affected_ids = dest_ids;
    if moving.column_id != target_col.id {
        let source_ids: Vec<String> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM kanban_tasks
                 WHERE project_id = ?1 AND column_id = ?2
                 ORDER BY position ASC, created_at ASC",
            )?;
            let mapped = stmt.query_map(
                params![moving.project_id, moving.column_id],
                |r| r.get(0),
            )?;
            let mut ids = Vec::new();
            for item in mapped {
                ids.push(item?);
            }
            ids
        };

        for (idx, id) in source_ids.iter().enumerate() {
            tx.execute(
                "UPDATE kanban_tasks SET position = ?1, updated_at = ?2 WHERE id = ?3",
                params![idx as i64, now_ms, id],
            )?;
        }
        affected_ids.extend(source_ids);
    }

    tx.commit()?;

    for id in &affected_ids {
        let refreshed = get_kanban_task_by_id(conn, id)?;
        sync_kanban_task_to_vault(&vault_root, &refreshed)?;
    }
    sync_linked_entry_vault_if_present(conn, &vault_root, moving.source_entry_id.as_deref())?;

    list_kanban_tasks(conn, &moving.project_id, None)
}

pub fn link_entry_to_kanban_task(
    conn: &mut Connection,
    entry_id: &str,
    task_id: Option<&str>,
) -> Result<Entry, AppError> {
    let entry = get_entry_by_id(conn, entry_id)?;
    let target_task = match task_id {
        Some(raw) if !raw.trim().is_empty() => {
            let task = get_kanban_task_by_id(conn, raw.trim())?;
            if task.project_id != entry.project_id {
                return Err(AppError::Validation(
                    "Entry and Kanban task must belong to the same project".to_string(),
                ));
            }
            Some(task)
        }
        _ => None,
    };

    let prev_task_ids: Vec<String> = {
        let mut stmt = conn.prepare("SELECT id FROM kanban_tasks WHERE source_entry_id = ?1")?;
        let mapped = stmt.query_map(params![entry_id], |r| r.get(0))?;
        let mut ids = Vec::new();
        for item in mapped {
            ids.push(item?);
        }
        ids
    };
    let prev_other_entry_id = target_task
        .as_ref()
        .and_then(|t| t.source_entry_id.clone())
        .filter(|eid| eid != entry_id);

    /* Both entries and every task whose link changes are rewritten after the commit */
    let vault_root = vault_root_of_index(conn)?;
    let entry_file = Path::new(&entry.vault_file_path);
    ensure_write_targets_inside(&vault_root, &entry_write_targets(entry_file))?;
    ensure_task_files_inside_vault(conn, &vault_root, &prev_task_ids, false)?;
    if let Some(ref target) = target_task {
        let task_file = Path::new(&target.vault_file_path);
        ensure_write_targets_inside(&vault_root, &kanban_task_write_targets(task_file))?;
    }
    ensure_linked_entry_file_inside_vault(conn, &vault_root, prev_other_entry_id.as_deref())?;

    let now_ms = Utc::now().timestamp_millis();
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE kanban_tasks SET source_entry_id = NULL, updated_at = ?1 WHERE source_entry_id = ?2",
        params![now_ms, entry_id],
    )?;
    if let Some(ref target) = target_task {
        tx.execute(
            "UPDATE kanban_tasks SET source_entry_id = ?1, updated_at = ?2 WHERE id = ?3",
            params![entry_id, now_ms, target.id],
        )?;
    }
    tx.commit()?;

    for pid in prev_task_ids {
        if let Ok(refreshed) = get_kanban_task_by_id(conn, &pid) {
            sync_kanban_task_to_vault(&vault_root, &refreshed)?;
        }
    }
    if let Some(ref target) = target_task {
        let refreshed = get_kanban_task_by_id(conn, &target.id)?;
        sync_kanban_task_to_vault(&vault_root, &refreshed)?;
    }
    if let Some(other_eid) = prev_other_entry_id {
        sync_linked_entry_vault_if_present(conn, &vault_root, Some(&other_eid))?;
    }

    let updated_entry = get_entry_by_id(conn, entry_id)?;
    let category = get_category_by_id(conn, &updated_entry.category_id)?;
    sync_entry_to_vault(&vault_root, &updated_entry, &category.name)?;
    Ok(updated_entry)
}

pub fn set_entry_linked_task_column(
    conn: &mut Connection,
    entry_id: &str,
    target_column_key: &str,
) -> Result<Entry, AppError> {
    let task_id: String = conn
        .query_row(
            "SELECT id FROM kanban_tasks WHERE source_entry_id = ?1 LIMIT 1",
            params![entry_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| {
            AppError::Validation(
                "This channel entry is not linked to a Project Plan task".to_string(),
            )
        })?;

    let _ = move_kanban_task(conn, &task_id, target_column_key, usize::MAX)?;
    get_entry_by_id(conn, entry_id)
}

/// Deletes a Kanban task in two phases: its JSON file is staged in the vault trash first, then
/// the database row is deleted. A failed delete moves the file back; a successful one purges it
/// and refreshes the Markdown file of a linked entry. A stored task path outside
/// `<vault>\projects` is never touched; only the row is deleted. A linked entry whose file lies
/// outside the vault refuses the deletion up front, like every other change that rewrites it.
pub fn delete_kanban_task(
    conn: &mut Connection,
    vault_root: &Path,
    task_id: &str,
) -> Result<(), AppError> {
    let existing = get_kanban_task_by_id(conn, task_id)?;
    ensure_linked_entry_file_inside_vault(conn, vault_root, existing.source_entry_id.as_deref())?;
    let staged = remove_kanban_task_from_vault(vault_root, Path::new(&existing.vault_file_path))?;
    if let Err(err) = conn.execute("DELETE FROM kanban_tasks WHERE id = ?1", params![task_id]) {
        return Err(rollback_staged_removal(staged, err.into()));
    }
    if let Some(staged) = staged {
        staged.purge();
    }
    sync_linked_entry_vault_if_present(conn, vault_root, existing.source_entry_id.as_deref())?;
    Ok(())
}

fn list_task_ids_in_column(conn: &Connection, column_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id FROM kanban_tasks
         WHERE column_id = ?1
         ORDER BY position ASC, created_at ASC",
    )?;
    let mapped = stmt.query_map(params![column_id], |r| r.get(0))?;
    let mut ids = Vec::new();
    for item in mapped {
        ids.push(item?);
    }
    Ok(ids)
}

fn sync_linked_entry_vault_if_present(
    conn: &Connection,
    vault_root: &Path,
    entry_id: Option<&str>,
) -> Result<(), AppError> {
    let Some(eid) = entry_id else {
        return Ok(());
    };
    if let Ok(entry) = get_entry_by_id(conn, eid) {
        if let Ok(category) = get_category_by_id(conn, &entry.category_id) {
            sync_entry_to_vault(vault_root, &entry, &category.name)?;
        }
    }
    Ok(())
}

/* Refuses a change before it touches the database when a task file it rewrites afterwards, or
with `with_linked_entries` the Markdown file of the entry linked to such a task, lies outside
<vault>\projects */
fn ensure_task_files_inside_vault(
    conn: &Connection,
    vault_root: &Path,
    task_ids: &[String],
    with_linked_entries: bool,
) -> Result<(), AppError> {
    for tid in task_ids {
        let task = get_kanban_task_by_id(conn, tid)?;
        let task_file = Path::new(&task.vault_file_path);
        ensure_write_targets_inside(vault_root, &kanban_task_write_targets(task_file))?;
        if with_linked_entries {
            ensure_linked_entry_file_inside_vault(
                conn,
                vault_root,
                task.source_entry_id.as_deref(),
            )?;
        }
    }
    Ok(())
}

/* The same check for the entry file sync_linked_entry_vault_if_present rewrites */
fn ensure_linked_entry_file_inside_vault(
    conn: &Connection,
    vault_root: &Path,
    entry_id: Option<&str>,
) -> Result<(), AppError> {
    let Some(eid) = entry_id else {
        return Ok(());
    };
    let stored_file: Option<String> = conn
        .query_row(
            "SELECT vault_file_path FROM entries WHERE id = ?1",
            params![eid],
            |r| r.get(0),
        )
        .optional()?;
    match stored_file {
        Some(file) => {
            ensure_write_targets_inside(vault_root, &entry_write_targets(Path::new(&file)))
        }
        None => Ok(()),
    }
}

fn allocate_unique_column_slug(
    conn: &Connection,
    project_id: &str,
    name: &str,
) -> Result<String, AppError> {
    let base = build_windows_safe_slug(name);
    let mut candidate = base.clone();
    let mut suffix: u32 = 2;

    loop {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM kanban_columns WHERE project_id = ?1 AND slug = ?2",
            params![project_id, candidate],
            |r| r.get(0),
        )?;
        if count == 0 {
            return Ok(candidate);
        }
        candidate = format!("{base}_{suffix}");
        suffix += 1;
    }
}

fn map_column_row(row: &Row<'_>) -> rusqlite::Result<KanbanColumn> {
    let done_int: i64 = row.get(5)?;
    Ok(KanbanColumn {
        id: row.get(0)?,
        project_id: row.get(1)?,
        slug: row.get(2)?,
        name: row.get(3)?,
        color_hex: row.get(4)?,
        is_done_column: done_int != 0,
        position: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn map_kanban_row(row: &Row<'_>) -> rusqlite::Result<KanbanTask> {
    let done_int: i64 = row.get(5)?;
    let priority_raw: String = row.get(13)?;
    let priority = KanbanPriority::from_str_checked(&priority_raw).unwrap_or(KanbanPriority::Normal);

    Ok(KanbanTask {
        id: row.get(0)?,
        project_id: row.get(1)?,
        column_id: row.get(2)?,
        column_name: row.get(3)?,
        column_color_hex: row.get(4)?,
        is_done_column: done_int != 0,
        category_id: row.get(6)?,
        category_name: row.get(7)?,
        source_entry_id: row.get(8)?,
        context_id: row.get(9)?,
        title: row.get(10)?,
        description: row.get(11)?,
        status: row.get(12)?,
        priority,
        position: row.get(14)?,
        vault_file_path: row.get(15)?,
        completed_at: row.get(16)?,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::categories_repo::create_category;
    use crate::db::connection::open_database;
    use crate::db::entries_repo::create_entry;
    use crate::db::projects_repo::create_project;
    use crate::domain::models::{NewCategoryInput, NewEntryInput, NewProjectInput};
    use crate::state::AppState;
    use std::env;
    use std::fs;

    #[test]
    fn manages_dynamic_kanban_columns_and_switches_linked_entry_column_status() {
        let sandbox = env::temp_dir().join(format!("stp_dyn_kanban_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let db_path = vault_root.join("index").join("savetheplan.db");
        let mut conn = open_database(&db_path).unwrap();

        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Dynamic Columns Engine".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let initial_cols = list_kanban_columns(&conn, &proj.id).unwrap();
        assert_eq!(initial_cols.len(), 3);
        assert_eq!(initial_cols[0].name, "Planned");
        assert_eq!(initial_cols[1].name, "In Progress");
        assert_eq!(initial_cols[2].name, "Done");

        let qa_col = create_kanban_column(
            &mut conn,
            &NewKanbanColumnInput {
                project_id: proj.id.clone(),
                name: "QA Verification".to_string(),
                color_hex: Some("#38BDF8".to_string()),
                is_done_column: Some(false),
            },
        )
        .unwrap();
        assert_eq!(qa_col.slug, "qa_verification");

        let renamed_qa = update_kanban_column(
            &mut conn,
            &UpdateKanbanColumnInput {
                id: qa_col.id.clone(),
                name: "Ready for Review".to_string(),
                color_hex: Some("#06B6D4".to_string()),
                is_done_column: Some(false),
            },
        )
        .unwrap();
        assert_eq!(renamed_qa.name, "Ready for Review");

        /* Reorder Ready for Review before Done */
        let reordered = reorder_kanban_columns(
            &mut conn,
            &proj.id,
            &[
                initial_cols[0].id.clone(),
                initial_cols[1].id.clone(),
                renamed_qa.id.clone(),
                initial_cols[2].id.clone(),
            ],
        )
        .unwrap();
        assert_eq!(reordered[2].id, renamed_qa.id);

        let channel = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "dev stream".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let entry = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: channel.id.clone(),
                context_id: None,
                entry_type_id: None,
                body_markdown: "Verify multi window display affinity synchronization".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .unwrap();
        assert!(entry.linked_task.is_none());

        let task = create_kanban_task(
            &mut conn,
            &NewKanbanTaskInput {
                project_id: proj.id.clone(),
                column_id: Some(renamed_qa.id.clone()),
                category_id: Some(channel.id.clone()),
                source_entry_id: None,
                context_id: None,
                title: "Verify multi window display affinity".to_string(),
                description: None,
                status: None,
                priority: Some(KanbanPriority::High),
            },
        )
        .unwrap();

        /* Link existing Entry directly to existing Task */
        let linked_entry = link_entry_to_kanban_task(&mut conn, &entry.id, Some(&task.id)).unwrap();
        let lt = linked_entry.linked_task.as_ref().unwrap();
        assert_eq!(lt.task_id, task.id);
        assert_eq!(lt.column_id, renamed_qa.id);
        assert_eq!(lt.column_name, "Ready for Review");
        assert!(!lt.is_done_column);

        /* Switch linked task column right from Entry to Done */
        let switched_entry =
            set_entry_linked_task_column(&mut conn, &entry.id, &initial_cols[2].id).unwrap();
        let lt_done = switched_entry.linked_task.as_ref().unwrap();
        assert_eq!(lt_done.column_id, initial_cols[2].id);
        assert_eq!(lt_done.column_name, "Done");
        assert!(lt_done.is_done_column);

        /* Move task back into Ready for Review and delete Ready for Review with fallback to In Progress */
        let _ = set_entry_linked_task_column(&mut conn, &entry.id, &renamed_qa.id).unwrap();
        let cols_after_del =
            delete_kanban_column(&mut conn, &renamed_qa.id, Some(&initial_cols[1].id)).unwrap();
        assert_eq!(cols_after_del.len(), 3);

        let entry_after_fallback = get_entry_by_id(&conn, &entry.id).unwrap();
        assert_eq!(
            entry_after_fallback.linked_task.unwrap().column_id,
            initial_cols[1].id
        );

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn deletes_kanban_task_files_only_inside_the_vault_after_the_commit() {
        let sandbox = env::temp_dir().join(format!("stp_task_delete_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Task Cleanup".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let new_task = |title: &str| NewKanbanTaskInput {
            project_id: proj.id.clone(),
            column_id: None,
            category_id: None,
            source_entry_id: None,
            context_id: None,
            title: title.to_string(),
            description: None,
            status: None,
            priority: None,
        };
        let task = create_kanban_task(&mut conn, &new_task("Rotate backup drives")).unwrap();
        let task_file = std::path::PathBuf::from(&task.vault_file_path);
        assert!(task_file.is_file());

        conn.execute_batch(
            "CREATE TEMP TRIGGER fail_task_delete BEFORE DELETE ON kanban_tasks
             BEGIN SELECT RAISE(ABORT, 'simulated database failure'); END;",
        )
        .unwrap();
        let err = delete_kanban_task(&mut conn, &vault_root, &task.id).unwrap_err();
        assert!(matches!(err, AppError::Database(_)), "{err}");
        assert!(get_kanban_task_by_id(&conn, &task.id).is_ok());
        assert!(task_file.is_file());

        conn.execute_batch("DROP TRIGGER fail_task_delete;")
            .unwrap();
        delete_kanban_task(&mut conn, &vault_root, &task.id).unwrap();
        assert!(get_kanban_task_by_id(&conn, &task.id).is_err());
        assert!(!task_file.exists());

        /* A task row pointing outside the vault is deleted without touching the outside file */
        let other = create_kanban_task(&mut conn, &new_task("Archive invoices")).unwrap();
        let outside_file = sandbox.join("Documents").join("invoice.json");
        fs::create_dir_all(outside_file.parent().unwrap()).unwrap();
        fs::write(&outside_file, "precious").unwrap();
        conn.execute(
            "UPDATE kanban_tasks SET vault_file_path = ?1 WHERE id = ?2",
            params![outside_file.to_string_lossy(), other.id],
        )
        .unwrap();
        delete_kanban_task(&mut conn, &vault_root, &other.id).unwrap();
        assert!(get_kanban_task_by_id(&conn, &other.id).is_err());
        assert_eq!(fs::read_to_string(&outside_file).unwrap(), "precious");
        assert!(Path::new(&other.vault_file_path).is_file());
        assert!(Path::new(&proj.vault_folder_path)
            .join("project.json")
            .is_file());
        assert!(vault_root.join("index").join("savetheplan.db").is_file());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    fn assert_refused<T: std::fmt::Debug>(result: Result<T, AppError>) {
        match result {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused vault path"), "{msg}"),
            other => panic!("expected a refused vault path, got {other:?}"),
        }
    }

    fn task_input(project_id: &str, column_id: &str, title: &str) -> NewKanbanTaskInput {
        NewKanbanTaskInput {
            project_id: project_id.to_string(),
            column_id: Some(column_id.to_string()),
            category_id: None,
            source_entry_id: None,
            context_id: None,
            title: title.to_string(),
            description: None,
            status: None,
            priority: None,
        }
    }

    #[test]
    fn refuses_task_moves_and_edits_that_would_write_outside_the_vault() {
        let sandbox = env::temp_dir().join(format!("stp_task_tamper_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Task Guard".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let cols = list_kanban_columns(&conn, &proj.id).unwrap();
        let (planned, in_progress, done) = (&cols[0], &cols[1], &cols[2]);
        let neighbour =
            create_kanban_task(&mut conn, &task_input(&proj.id, &planned.id, "Plan")).unwrap();
        let tampered =
            create_kanban_task(&mut conn, &task_input(&proj.id, &planned.id, "Ship")).unwrap();
        let elsewhere =
            create_kanban_task(&mut conn, &task_input(&proj.id, &done.id, "Done")).unwrap();

        let outside_file = sandbox.join("Documents").join("thesis.json");
        fs::create_dir_all(outside_file.parent().unwrap()).unwrap();
        fs::write(&outside_file, "precious").unwrap();
        conn.execute(
            "UPDATE kanban_tasks SET vault_file_path = ?1 WHERE id = ?2",
            params![outside_file.to_string_lossy(), tampered.id],
        )
        .unwrap();
        let tampered_before = get_kanban_task_by_id(&conn, &tampered.id).unwrap();
        let neighbour_before = get_kanban_task_by_id(&conn, &neighbour.id).unwrap();

        /* Editing or moving the tampered task, or any change that renumbers its column, is
        refused before the database changes */
        let edit = UpdateKanbanTaskInput {
            id: tampered.id.clone(),
            column_id: Some(in_progress.id.clone()),
            category_id: None,
            context_id: None,
            title: "calc.exe".to_string(),
            description: "calc.exe".to_string(),
            status: None,
            priority: KanbanPriority::High,
            position: 0,
        };
        assert_refused(update_kanban_task(&mut conn, &edit));
        let next_col = in_progress.id.as_str();
        assert_refused(move_kanban_task(&mut conn, &tampered.id, next_col, 0));
        assert_refused(move_kanban_task(&mut conn, &neighbour.id, next_col, 0));
        assert_refused(move_kanban_task(&mut conn, &elsewhere.id, &planned.id, 0));
        let rename = UpdateKanbanColumnInput {
            id: planned.id.clone(),
            name: "Backlog".to_string(),
            color_hex: None,
            is_done_column: Some(true),
        };
        assert_refused(update_kanban_column(&mut conn, &rename));
        assert_refused(delete_kanban_column(&mut conn, &planned.id, Some(&done.id)));
        let tampered_after = get_kanban_task_by_id(&conn, &tampered.id).unwrap();
        assert_eq!(tampered_after, tampered_before);
        let neighbour_after = get_kanban_task_by_id(&conn, &neighbour.id).unwrap();
        assert_eq!(neighbour_after, neighbour_before);
        let planned_after = get_kanban_column_by_id(&conn, &planned.id).unwrap();
        assert_eq!(planned_after, cols[0]);
        assert_eq!(fs::read_to_string(&outside_file).unwrap(), "precious");
        let documents = outside_file.parent().unwrap();
        assert_eq!(fs::read_dir(documents).unwrap().count(), 1);

        /* Columns without a tampered task keep working */
        let moved = move_kanban_task(&mut conn, &elsewhere.id, &in_progress.id, 0).unwrap();
        let moved_task = moved.iter().find(|t| t.id == elsewhere.id).unwrap();
        assert_eq!(moved_task.column_id, in_progress.id);

        /* A task linked to an entry whose file lies outside the vault is refused as well */
        let channel = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "notes".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let entry = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: channel.id.clone(),
                context_id: None,
                entry_type_id: None,
                body_markdown: "Linked note".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .unwrap();
        link_entry_to_kanban_task(&mut conn, &entry.id, Some(&elsewhere.id)).unwrap();
        let outside_entry = outside_file.with_file_name("diary.md");
        fs::write(&outside_entry, "precious").unwrap();
        conn.execute(
            "UPDATE entries SET vault_file_path = ?1 WHERE id = ?2",
            params![outside_entry.to_string_lossy(), entry.id],
        )
        .unwrap();
        assert_refused(move_kanban_task(&mut conn, &elsewhere.id, &done.id, 0));
        assert_refused(link_entry_to_kanban_task(&mut conn, &entry.id, None));
        assert_refused(delete_kanban_task(&mut conn, &vault_root, &elsewhere.id));
        assert!(get_kanban_task_by_id(&conn, &elsewhere.id).is_ok());
        assert_eq!(fs::read_to_string(&outside_entry).unwrap(), "precious");
        assert_eq!(fs::read_dir(documents).unwrap().count(), 2);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn relocation_leaves_tampered_task_rows_alone_and_writes_nothing_outside() {
        let sandbox = env::temp_dir().join(format!(
            "stp_reloc_{}",
            &Uuid::new_v4().simple().to_string()[..12]
        ));
        let state = AppState::initialize_with_config_dir(sandbox.join("cfg"), false).unwrap();
        let old_vault = std::path::PathBuf::from(state.get_vault_status().active_vault_dir);
        let outside_file = sandbox.join("Documents").join("plan.json");
        fs::create_dir_all(outside_file.parent().unwrap()).unwrap();
        fs::write(&outside_file, "precious").unwrap();
        let old_index_file = old_vault.join("index").join("plan.json");

        let (good_id, outside_id, index_id) = {
            let mut session = state.lock_session();
            let proj = create_project(
                &mut session.db,
                &old_vault,
                &NewProjectInput {
                    name: "Relocated".to_string(),
                    ..Default::default()
                },
            )
            .unwrap();
            let cols = list_kanban_columns(&session.db, &proj.id).unwrap();
            let mut ids = Vec::new();
            for title in ["Good", "Outside", "Index"] {
                let task_in = task_input(&proj.id, &cols[0].id, title);
                ids.push(create_kanban_task(&mut session.db, &task_in).unwrap().id);
            }
            for (tampered, id) in [(&outside_file, &ids[1]), (&old_index_file, &ids[2])] {
                session
                    .db
                    .execute(
                        "UPDATE kanban_tasks SET vault_file_path = ?1 WHERE id = ?2",
                        params![tampered.to_string_lossy(), id],
                    )
                    .unwrap();
            }
            (ids[0].clone(), ids[1].clone(), ids[2].clone())
        };

        let new_vault = sandbox.join("moved");
        state.relocate_vault_root(&new_vault).unwrap();

        {
            let session = state.lock_session();
            let good = get_kanban_task_by_id(&session.db, &good_id).unwrap();
            ensure_inside_vault_projects(&new_vault, Path::new(&good.vault_file_path)).unwrap();
            assert!(Path::new(&good.vault_file_path).is_file());
            /* Both tampered rows keep their stored path and no JSON is written for them */
            let outside_row = get_kanban_task_by_id(&session.db, &outside_id).unwrap();
            assert_eq!(outside_row.vault_file_path, outside_file.to_string_lossy());
            let index_row = get_kanban_task_by_id(&session.db, &index_id).unwrap();
            assert_eq!(index_row.vault_file_path, old_index_file.to_string_lossy());
        }
        assert_eq!(fs::read_to_string(&outside_file).unwrap(), "precious");
        let documents = outside_file.parent().unwrap();
        assert_eq!(fs::read_dir(documents).unwrap().count(), 1);
        assert!(!old_index_file.exists());
        assert!(!new_vault.join("index").join("plan.json").exists());

        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_tasks_and_columns_below_an_outward_kanban_junction() {
        use crate::storage::vault_sync::make_test_junction;

        let sandbox = env::temp_dir().join(format!("stp_kanban_jct_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Linked Plan".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let cols = list_kanban_columns(&conn, &proj.id).unwrap();
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let kanban_dir = Path::new(&proj.vault_folder_path).join("kanban");
        fs::remove_dir_all(&kanban_dir).unwrap();
        if !make_test_junction(&kanban_dir, &outside) {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            drop(conn);
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }

        /* Task files and columns.json would land outside, so creating a task or a column is
        refused before the insert, and retrying adds no row either */
        let new_column = NewKanbanColumnInput {
            project_id: proj.id.clone(),
            name: "QA".to_string(),
            color_hex: None,
            is_done_column: None,
        };
        for _attempt in 0..2 {
            assert_refused(create_kanban_task(
                &mut conn,
                &task_input(&proj.id, &cols[0].id, "Ship"),
            ));
            assert_refused(create_kanban_column(&mut conn, &new_column));
        }

        /* Every other column change rewrites columns.json and is refused the same way */
        let rename = UpdateKanbanColumnInput {
            id: cols[0].id.clone(),
            name: "Backlog".to_string(),
            color_hex: None,
            is_done_column: None,
        };
        assert_refused(update_kanban_column(&mut conn, &rename));
        let reversed: Vec<String> = cols.iter().rev().map(|c| c.id.clone()).collect();
        assert_refused(reorder_kanban_columns(&mut conn, &proj.id, &reversed));
        assert_refused(delete_kanban_column(&mut conn, &cols[2].id, None));
        assert!(list_kanban_tasks(&conn, &proj.id, None).unwrap().is_empty());
        assert_eq!(list_kanban_columns(&conn, &proj.id).unwrap(), cols);
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        let _ = fs::remove_dir(&kanban_dir);
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn validates_kanban_task_context_id_belongs_to_project_across_channels_and_serverwide_tasks() {
        use crate::db::metadata_repo::create_context;
        use crate::domain::models::NewContextInput;

        let sandbox = env::temp_dir().join(format!("stp_kanban_ctx_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();

        let proj_a = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Kanban Alpha".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let proj_b = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Kanban Beta".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let ch_a1 = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj_a.id.clone(),
                name: "channel one".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let ch_a2 = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj_a.id.clone(),
                name: "channel two".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let ch_b1 = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj_b.id.clone(),
                name: "beta channel".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let ctx_a1 = create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj_a.id.clone()),
                category_id: Some(ch_a1.id.clone()),
                name: "Architecture".to_string(),
                symbol: "@".to_string(),
                color_preset: "indigo".to_string(),
                color_hex: "#5865F2".to_string(),
            },
        )
        .unwrap();
        let ctx_b1 = create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj_b.id.clone()),
                category_id: Some(ch_b1.id.clone()),
                name: "Beta Context".to_string(),
                symbol: "!".to_string(),
                color_preset: "amber".to_string(),
                color_hex: "#F59E0B".to_string(),
            },
        )
        .unwrap();

        /* Global context and cross-project context are rejected on create */
        assert!(create_kanban_task(
            &mut conn,
            &NewKanbanTaskInput {
                project_id: proj_a.id.clone(),
                column_id: None,
                category_id: Some(ch_a1.id.clone()),
                source_entry_id: None,
                context_id: Some("ctx_architecture".to_string()),
                title: "Global ref rejected".to_string(),
                description: None,
                status: None,
                priority: None,
            },
        )
        .is_err());
        assert!(create_kanban_task(
            &mut conn,
            &NewKanbanTaskInput {
                project_id: proj_a.id.clone(),
                column_id: None,
                category_id: Some(ch_a1.id.clone()),
                source_entry_id: None,
                context_id: Some(ctx_b1.id.clone()),
                title: "Cross-project ref rejected".to_string(),
                description: None,
                status: None,
                priority: None,
            },
        )
        .is_err());

        /* Serverwide task (category_id: None) and cross-channel task within same project succeed */
        let serverwide_task = create_kanban_task(
            &mut conn,
            &NewKanbanTaskInput {
                project_id: proj_a.id.clone(),
                column_id: None,
                category_id: None,
                source_entry_id: None,
                context_id: Some(ctx_a1.id.clone()),
                title: "Serverwide task with channel context".to_string(),
                description: None,
                status: None,
                priority: None,
            },
        )
        .unwrap();
        assert_eq!(serverwide_task.context_id.as_deref(), Some(ctx_a1.id.as_str()));

        /* Moving task to ch_a2 while keeping ctx_a1 succeeds, and empty string normalizes to None */
        let updated_cross_ch = update_kanban_task(
            &mut conn,
            &UpdateKanbanTaskInput {
                id: serverwide_task.id.clone(),
                column_id: Some(serverwide_task.column_id.clone()),
                category_id: Some(ch_a2.id.clone()),
                context_id: Some(ctx_a1.id.clone()),
                title: serverwide_task.title.clone(),
                description: String::new(),
                status: None,
                priority: KanbanPriority::Normal,
                position: 0,
            },
        )
        .unwrap();
        assert_eq!(updated_cross_ch.category_id.as_deref(), Some(ch_a2.id.as_str()));
        assert_eq!(updated_cross_ch.context_id.as_deref(), Some(ctx_a1.id.as_str()));

        /* Rejects cross-project context on update */
        assert!(update_kanban_task(
            &mut conn,
            &UpdateKanbanTaskInput {
                id: serverwide_task.id.clone(),
                column_id: Some(serverwide_task.column_id.clone()),
                category_id: Some(ch_a2.id.clone()),
                context_id: Some(ctx_b1.id),
                title: serverwide_task.title.clone(),
                description: String::new(),
                status: None,
                priority: KanbanPriority::Normal,
                position: 0,
            },
        )
        .is_err());

        /* Empty whitespace context_id normalizes to None */
        let cleared = update_kanban_task(
            &mut conn,
            &UpdateKanbanTaskInput {
                id: serverwide_task.id.clone(),
                column_id: Some(serverwide_task.column_id),
                category_id: None,
                context_id: Some("   ".to_string()),
                title: serverwide_task.title,
                description: String::new(),
                status: None,
                priority: KanbanPriority::Normal,
                position: 0,
            },
        )
        .unwrap();
        assert!(cleared.context_id.is_none());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

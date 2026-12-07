// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository for collapsible Category Groups (folders) and Text Channels inside a project.

use crate::db::projects_repo::get_project_by_id;
use crate::domain::models::{
    validate_hex_color, validate_non_empty_trimmed, Category, CategoryGroup,
    CategoryPlacementInput, NewCategoryGroupInput, NewCategoryInput, UpdateCategoryGroupInput,
    UpdateCategoryInput,
};
use crate::error::AppError;
use crate::storage::attachment_store::delete_attachment_blob_if_exists;
use crate::storage::path_safety::{ensure_inside_vault_projects, vault_root_of_index};
use crate::storage::vault_layout::{build_windows_safe_slug, category_vault_dir};
use crate::storage::vault_sync::{
    category_groups_write_targets, category_write_targets, ensure_write_targets_inside,
    remove_category_from_vault, sync_category_groups_to_vault, sync_category_to_vault,
};
use crate::storage::vault_trash::rollback_staged_removal;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;
use uuid::Uuid;

/* ========================================================================== */
/* Collapsible Category Groups (Discord style folders)                        */
/* ========================================================================== */

fn normalize_optional_color_hex(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(val) = raw else {
        return Ok(None);
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    Ok(Some(validate_hex_color(trimmed)?))
}

pub fn create_category_group(
    conn: &mut Connection,
    input: &NewCategoryGroupInput,
) -> Result<CategoryGroup, AppError> {
    let project = get_project_by_id(conn, &input.project_id)?;
    let name = validate_non_empty_trimmed(&input.name, "Category group name")?;
    let name_normalized = collapse_and_lowercase(&name);
    let clean_color = normalize_optional_color_hex(input.color_hex.as_deref())?;

    let duplicate_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM category_groups WHERE project_id = ?1 AND name_normalized = ?2",
        params![project.id, name_normalized],
        |r| r.get(0),
    )?;
    if duplicate_count > 0 {
        return Err(AppError::Validation(format!(
            "A category group named {name} already exists in this project"
        )));
    }

    /* Every group change rewrites category_groups.json in the stored project folder, so a folder
    outside the vault, or a link at that file leading outside, refuses the change before the
    database is touched */
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_groups_write_targets(project_dir))?;
    let now_ms = Utc::now().timestamp_millis();
    let id = format!("grp_{}", Uuid::new_v4().simple());

    let tx = conn.transaction()?;
    let sort_order: i64 = tx.query_row(
        "SELECT CASE WHEN COUNT(*) = 0 THEN 0 ELSE MAX(sort_order) + 1 END
         FROM category_groups
         WHERE project_id = ?1",
        params![project.id],
        |r| r.get(0),
    )?;

    tx.execute(
        "INSERT INTO category_groups (
            id, project_id, name, name_normalized, color_hex, sort_order, is_collapsed, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8)",
        params![
            id,
            project.id,
            name,
            name_normalized,
            clean_color,
            sort_order,
            now_ms,
            now_ms
        ],
    )?;
    tx.commit()?;

    let all_groups = list_category_groups_for_project(conn, &project.id)?;
    sync_category_groups_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &all_groups,
    )?;
    get_category_group_by_id(conn, &id)
}

pub fn get_category_group_by_id(
    conn: &Connection,
    group_id: &str,
) -> Result<CategoryGroup, AppError> {
    conn.query_row(
        "SELECT id, project_id, name, name_normalized, color_hex, sort_order, is_collapsed, created_at, updated_at
         FROM category_groups
         WHERE id = ?1",
        params![group_id],
        map_category_group_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Category group not found: {group_id}")))
}

pub fn list_category_groups_for_project(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<CategoryGroup>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, name, name_normalized, color_hex, sort_order, is_collapsed, created_at, updated_at
         FROM category_groups
         WHERE project_id = ?1
         ORDER BY sort_order ASC, created_at ASC",
    )?;
    let rows = stmt.query_map(params![project_id], map_category_group_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn update_category_group(
    conn: &mut Connection,
    input: &UpdateCategoryGroupInput,
) -> Result<CategoryGroup, AppError> {
    let existing = get_category_group_by_id(conn, &input.id)?;
    let project = get_project_by_id(conn, &existing.project_id)?;
    let name = validate_non_empty_trimmed(&input.name, "Category group name")?;
    let name_normalized = collapse_and_lowercase(&name);
    let next_color = if input.clear_color {
        None
    } else if input.color_hex.is_some() {
        normalize_optional_color_hex(input.color_hex.as_deref())?
    } else {
        existing.color_hex.clone()
    };

    let conflict: i64 = conn.query_row(
        "SELECT COUNT(*) FROM category_groups
         WHERE project_id = ?1 AND name_normalized = ?2 AND id != ?3",
        params![existing.project_id, name_normalized, input.id],
        |r| r.get(0),
    )?;
    if conflict > 0 {
        return Err(AppError::Validation(format!(
            "Another category group named {name} already exists in this project"
        )));
    }

    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_groups_write_targets(project_dir))?;
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE category_groups
         SET name = ?1,
             name_normalized = ?2,
             color_hex = ?3,
             is_collapsed = ?4,
             sort_order = ?5,
             updated_at = ?6
         WHERE id = ?7",
        params![
            name,
            name_normalized,
            next_color,
            i64::from(input.is_collapsed),
            input.sort_order,
            now_ms,
            input.id,
        ],
    )?;

    let all_groups = list_category_groups_for_project(conn, &project.id)?;
    sync_category_groups_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &all_groups,
    )?;
    get_category_group_by_id(conn, &input.id)
}

pub fn set_category_group_color(
    conn: &mut Connection,
    group_id: &str,
    color_hex: Option<&str>,
) -> Result<CategoryGroup, AppError> {
    let existing = get_category_group_by_id(conn, group_id)?;
    let project = get_project_by_id(conn, &existing.project_id)?;
    let clean_color = normalize_optional_color_hex(color_hex)?;
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_groups_write_targets(project_dir))?;
    let now_ms = Utc::now().timestamp_millis();

    conn.execute(
        "UPDATE category_groups
         SET color_hex = ?1, updated_at = ?2
         WHERE id = ?3",
        params![clean_color, now_ms, group_id],
    )?;

    let all_groups = list_category_groups_for_project(conn, &project.id)?;
    sync_category_groups_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &all_groups,
    )?;
    get_category_group_by_id(conn, group_id)
}

pub fn set_category_group_collapsed(
    conn: &mut Connection,
    group_id: &str,
    is_collapsed: bool,
) -> Result<CategoryGroup, AppError> {
    let existing = get_category_group_by_id(conn, group_id)?;
    let project = get_project_by_id(conn, &existing.project_id)?;
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_groups_write_targets(project_dir))?;
    let now_ms = Utc::now().timestamp_millis();

    conn.execute(
        "UPDATE category_groups
         SET is_collapsed = ?1, updated_at = ?2
         WHERE id = ?3",
        params![i64::from(is_collapsed), now_ms, group_id],
    )?;

    let all_groups = list_category_groups_for_project(conn, &project.id)?;
    sync_category_groups_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &all_groups,
    )?;
    get_category_group_by_id(conn, group_id)
}

pub fn reorder_category_groups(
    conn: &mut Connection,
    project_id: &str,
    ordered_group_ids: &[String],
) -> Result<Vec<CategoryGroup>, AppError> {
    let project = get_project_by_id(conn, project_id)?;
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_groups_write_targets(project_dir))?;
    let now_ms = Utc::now().timestamp_millis();

    let tx = conn.transaction()?;
    for (idx, gid) in ordered_group_ids.iter().enumerate() {
        tx.execute(
            "UPDATE category_groups
             SET sort_order = ?1, updated_at = ?2
             WHERE id = ?3 AND project_id = ?4",
            params![idx as i64, now_ms, gid, project_id],
        )?;
    }
    tx.commit()?;

    let all_groups = list_category_groups_for_project(conn, project_id)?;
    sync_category_groups_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &all_groups,
    )?;
    Ok(all_groups)
}

pub fn delete_category_group(conn: &mut Connection, group_id: &str) -> Result<(), AppError> {
    let existing = get_category_group_by_id(conn, group_id)?;
    let project = get_project_by_id(conn, &existing.project_id)?;

    let affected_channel_ids: Vec<String> = {
        let mut stmt = conn.prepare("SELECT id FROM categories WHERE group_id = ?1")?;
        let mapped = stmt.query_map(params![group_id], |r| r.get(0))?;
        let mut ids = Vec::new();
        for item in mapped {
            ids.push(item?);
        }
        ids
    };

    /* The ungrouped channels and the group list are rewritten after the delete, so every folder
    and file those syncs write is checked first */
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&project.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_groups_write_targets(project_dir))?;
    for cid in &affected_channel_ids {
        let channel = get_category_by_id(conn, cid)?;
        let channel_dir = Path::new(&channel.vault_folder_path);
        ensure_write_targets_inside(&vault_root, &category_write_targets(channel_dir))?;
    }

    conn.execute("DELETE FROM category_groups WHERE id = ?1", params![group_id])?;

    for cid in affected_channel_ids {
        let refreshed = get_category_by_id(conn, &cid)?;
        sync_category_to_vault(&vault_root, &refreshed)?;
    }

    let remaining_groups = list_category_groups_for_project(conn, &project.id)?;
    sync_category_groups_to_vault(
        &vault_root,
        Path::new(&project.vault_folder_path),
        &remaining_groups,
    )?;
    Ok(())
}

/* ========================================================================== */
/* Project Text Channels (categories table)                                   */
/* ========================================================================== */

pub fn create_category(
    conn: &mut Connection,
    input: &NewCategoryInput,
) -> Result<Category, AppError> {
    let project = get_project_by_id(conn, &input.project_id)?;
    let name = validate_non_empty_trimmed(&input.name, "Channel name")?;
    let name_normalized = collapse_and_lowercase(&name);

    let clean_group_id = normalize_and_validate_group_scope(
        conn,
        &project.id,
        input.group_id.as_deref(),
    )?;

    let duplicate_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM categories WHERE project_id = ?1 AND name_normalized = ?2",
        params![input.project_id, name_normalized],
        |r| r.get(0),
    )?;
    if duplicate_count > 0 {
        return Err(AppError::Validation(format!(
            "A channel named {name} already exists in this project"
        )));
    }

    let channel_symbol = match &input.channel_symbol {
        Some(sym) if !sym.trim().is_empty() => sym.trim().chars().take(4).collect(),
        _ => "#".to_string(),
    };
    let description = input.description.clone().unwrap_or_default();
    let clean_color = normalize_optional_color_hex(input.color_hex.as_deref())?;
    let is_highlighted = input.is_highlighted.unwrap_or(false);

    /* The channel folder is built from the stored project folder. Both, and everything the
    channel sync writes after the commit, are checked before the insert, so a link such as an
    outward junction at <project>\categories refuses the channel before the database changes */
    let vault_root = vault_root_of_index(conn)?;
    ensure_inside_vault_projects(&vault_root, Path::new(&project.vault_folder_path))?;
    let slug = allocate_unique_category_slug(conn, &input.project_id, &name)?;
    let folder_buf = category_vault_dir(Path::new(&project.vault_folder_path), &slug);
    ensure_write_targets_inside(&vault_root, &category_write_targets(&folder_buf))?;
    let vault_folder_path = folder_buf.to_string_lossy().to_string();

    let now_ms = Utc::now().timestamp_millis();
    let id = format!("cat_{}", Uuid::new_v4().simple());

    let tx = conn.transaction()?;
    let sort_order: i64 = tx.query_row(
        "SELECT CASE WHEN COUNT(*) = 0 THEN 0 ELSE MAX(sort_order) + 1 END
         FROM categories
         WHERE project_id = ?1 AND group_id IS ?2",
        params![input.project_id, clean_group_id],
        |r| r.get(0),
    )?;

    tx.execute(
        "INSERT INTO categories (
            id, project_id, group_id, name, name_normalized, slug, channel_symbol,
            description, color_hex, is_highlighted, vault_folder_path, sort_order, is_archived, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, ?13, ?14)",
        params![
            id,
            input.project_id,
            clean_group_id,
            name,
            name_normalized,
            slug,
            channel_symbol,
            description,
            clean_color,
            i64::from(is_highlighted),
            vault_folder_path,
            sort_order,
            now_ms,
            now_ms,
        ],
    )?;
    tx.commit()?;

    let created = get_category_by_id(conn, &id)?;
    sync_category_to_vault(&vault_root, &created)?;
    Ok(created)
}

pub fn get_category_by_id(conn: &Connection, category_id: &str) -> Result<Category, AppError> {
    conn.query_row(
        "SELECT c.id, c.project_id, c.group_id, c.name, c.name_normalized, c.slug, c.channel_symbol,
                c.description, c.color_hex, c.is_highlighted, c.vault_folder_path, c.sort_order, c.is_archived,
                c.created_at, c.updated_at,
                (SELECT COUNT(*) FROM entries e WHERE e.category_id = c.id) AS entry_count
         FROM categories c
         WHERE c.id = ?1",
        params![category_id],
        map_category_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Channel not found: {category_id}")))
}

pub fn find_category_by_normalized_name(
    conn: &Connection,
    project_id: &str,
    name_normalized: &str,
) -> Result<Option<Category>, AppError> {
    let found = conn
        .query_row(
            "SELECT c.id, c.project_id, c.group_id, c.name, c.name_normalized, c.slug, c.channel_symbol,
                    c.description, c.color_hex, c.is_highlighted, c.vault_folder_path, c.sort_order, c.is_archived,
                    c.created_at, c.updated_at,
                    (SELECT COUNT(*) FROM entries e WHERE e.category_id = c.id) AS entry_count
             FROM categories c
             WHERE c.project_id = ?1 AND c.name_normalized = ?2",
            params![project_id, name_normalized],
            map_category_row,
        )
        .optional()?;
    Ok(found)
}

pub fn list_categories_for_project(
    conn: &Connection,
    project_id: &str,
    include_archived: bool,
) -> Result<Vec<Category>, AppError> {
    let sql = if include_archived {
        "SELECT c.id, c.project_id, c.group_id, c.name, c.name_normalized, c.slug, c.channel_symbol,
                c.description, c.color_hex, c.is_highlighted, c.vault_folder_path, c.sort_order, c.is_archived,
                c.created_at, c.updated_at,
                (SELECT COUNT(*) FROM entries e WHERE e.category_id = c.id) AS entry_count
         FROM categories c
         LEFT JOIN category_groups cg ON cg.id = c.group_id
         WHERE c.project_id = ?1
         ORDER BY c.is_archived ASC,
                  CASE WHEN c.group_id IS NULL THEN 0 ELSE 1 END ASC,
                  COALESCE(cg.sort_order, 0) ASC,
                  c.sort_order ASC,
                  c.created_at ASC"
    } else {
        "SELECT c.id, c.project_id, c.group_id, c.name, c.name_normalized, c.slug, c.channel_symbol,
                c.description, c.color_hex, c.is_highlighted, c.vault_folder_path, c.sort_order, c.is_archived,
                c.created_at, c.updated_at,
                (SELECT COUNT(*) FROM entries e WHERE e.category_id = c.id) AS entry_count
         FROM categories c
         LEFT JOIN category_groups cg ON cg.id = c.group_id
         WHERE c.project_id = ?1 AND c.is_archived = 0
         ORDER BY CASE WHEN c.group_id IS NULL THEN 0 ELSE 1 END ASC,
                  COALESCE(cg.sort_order, 0) ASC,
                  c.sort_order ASC,
                  c.created_at ASC"
    };

    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![project_id], map_category_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn update_category(
    conn: &mut Connection,
    input: &UpdateCategoryInput,
) -> Result<Category, AppError> {
    let existing = get_category_by_id(conn, &input.id)?;
    let name = validate_non_empty_trimmed(&input.name, "Channel name")?;
    let name_normalized = collapse_and_lowercase(&name);

    let clean_group_id = normalize_and_validate_group_scope(
        conn,
        &existing.project_id,
        input.group_id.as_deref(),
    )?;

    let conflict: i64 = conn.query_row(
        "SELECT COUNT(*) FROM categories
         WHERE project_id = ?1 AND name_normalized = ?2 AND id != ?3",
        params![existing.project_id, name_normalized, input.id],
        |r| r.get(0),
    )?;
    if conflict > 0 {
        return Err(AppError::Validation(format!(
            "Another channel named {name} already exists in this project"
        )));
    }

    let channel_symbol = match &input.channel_symbol {
        Some(sym) if !sym.trim().is_empty() => sym.trim().chars().take(4).collect(),
        Some(_) => "#".to_string(),
        None => {
            if existing.channel_symbol.trim().is_empty() {
                "#".to_string()
            } else {
                existing.channel_symbol.clone()
            }
        }
    };
    let description = input
        .description
        .clone()
        .unwrap_or_else(|| existing.description.clone());
    let next_color = if input.clear_color {
        None
    } else if input.color_hex.is_some() {
        normalize_optional_color_hex(input.color_hex.as_deref())?
    } else {
        existing.color_hex.clone()
    };
    let next_highlighted = input.is_highlighted.unwrap_or(existing.is_highlighted);

    /* category.json is rewritten after the update, so a stored folder outside the vault, or a
    link at that file, refuses the change before the database is touched */
    let vault_root = vault_root_of_index(conn)?;
    let channel_dir = Path::new(&existing.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_write_targets(channel_dir))?;
    let now_ms = Utc::now().timestamp_millis();

    conn.execute(
        "UPDATE categories
         SET group_id = ?1,
             name = ?2,
             name_normalized = ?3,
             channel_symbol = ?4,
             description = ?5,
             color_hex = ?6,
             is_highlighted = ?7,
             sort_order = ?8,
             is_archived = ?9,
             updated_at = ?10
         WHERE id = ?11",
        params![
            clean_group_id,
            name,
            name_normalized,
            channel_symbol,
            description,
            next_color,
            i64::from(next_highlighted),
            input.sort_order,
            i64::from(input.is_archived),
            now_ms,
            input.id,
        ],
    )?;

    let updated = get_category_by_id(conn, &input.id)?;
    sync_category_to_vault(&vault_root, &updated)?;
    Ok(updated)
}

pub fn set_category_highlighted(
    conn: &mut Connection,
    category_id: &str,
    is_highlighted: bool,
) -> Result<Category, AppError> {
    let existing = get_category_by_id(conn, category_id)?;
    let vault_root = vault_root_of_index(conn)?;
    let channel_dir = Path::new(&existing.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_write_targets(channel_dir))?;
    let now_ms = Utc::now().timestamp_millis();

    conn.execute(
        "UPDATE categories SET is_highlighted = ?1, updated_at = ?2 WHERE id = ?3",
        params![i64::from(is_highlighted), now_ms, category_id],
    )?;

    let updated = get_category_by_id(conn, category_id)?;
    sync_category_to_vault(&vault_root, &updated)?;
    Ok(updated)
}

pub fn set_category_color(
    conn: &mut Connection,
    category_id: &str,
    color_hex: Option<&str>,
) -> Result<Category, AppError> {
    let existing = get_category_by_id(conn, category_id)?;
    let clean_color = normalize_optional_color_hex(color_hex)?;
    let vault_root = vault_root_of_index(conn)?;
    let channel_dir = Path::new(&existing.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &category_write_targets(channel_dir))?;
    let now_ms = Utc::now().timestamp_millis();

    conn.execute(
        "UPDATE categories SET color_hex = ?1, updated_at = ?2 WHERE id = ?3",
        params![clean_color, now_ms, category_id],
    )?;

    let updated = get_category_by_id(conn, category_id)?;
    sync_category_to_vault(&vault_root, &updated)?;
    Ok(updated)
}

pub fn reorder_categories(
    conn: &mut Connection,
    project_id: &str,
    ordered_ids: &[String],
) -> Result<(), AppError> {
    let now_ms = Utc::now().timestamp_millis();
    let tx = conn.transaction()?;
    for (idx, category_id) in ordered_ids.iter().enumerate() {
        tx.execute(
            "UPDATE categories
             SET sort_order = ?1, updated_at = ?2
             WHERE id = ?3 AND project_id = ?4",
            params![idx as i64, now_ms, category_id, project_id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn move_and_reorder_categories(
    conn: &mut Connection,
    project_id: &str,
    placements: &[CategoryPlacementInput],
) -> Result<Vec<Category>, AppError> {
    let _project = get_project_by_id(conn, project_id)?;

    /* Every moved channel of this project gets its category.json rewritten afterwards, so all of
    their stored folders and files are checked before the transaction */
    let vault_root = vault_root_of_index(conn)?;
    let mut validated: Vec<(String, Option<String>, i64)> = Vec::with_capacity(placements.len());
    for item in placements {
        let clean_gid =
            normalize_and_validate_group_scope(conn, project_id, item.group_id.as_deref())?;
        if let Ok(cat) = get_category_by_id(conn, &item.id) {
            if cat.project_id == project_id {
                let channel_dir = Path::new(&cat.vault_folder_path);
                ensure_write_targets_inside(&vault_root, &category_write_targets(channel_dir))?;
            }
        }
        validated.push((item.id.clone(), clean_gid, item.sort_order));
    }

    let now_ms = Utc::now().timestamp_millis();
    let tx = conn.transaction()?;
    for (cid, clean_gid, sort_order) in &validated {
        tx.execute(
            "UPDATE categories
             SET group_id = ?1, sort_order = ?2, updated_at = ?3
             WHERE id = ?4 AND project_id = ?5",
            params![clean_gid, sort_order, now_ms, cid, project_id],
        )?;
    }
    tx.commit()?;

    for (cid, _, _) in &validated {
        if let Ok(cat) = get_category_by_id(conn, cid) {
            if cat.project_id == project_id {
                sync_category_to_vault(&vault_root, &cat)?;
            }
        }
    }

    list_categories_for_project(conn, project_id, false)
}

/// Deletes a category in two phases: its vault folder is staged in the vault trash first, then
/// the database transaction runs. A failed transaction moves the folder back; after the commit
/// the folder is purged and attachment blobs no other entry references are deleted. A stored
/// folder outside `<vault>\projects` is never touched; only the rows are deleted.
pub fn delete_category(
    conn: &mut Connection,
    vault_root: &Path,
    category_id: &str,
) -> Result<(), AppError> {
    let existing = get_category_by_id(conn, category_id)?;
    let staged = remove_category_from_vault(vault_root, Path::new(&existing.vault_folder_path))?;
    let orphaned_paths = match delete_category_rows_in_tx(conn, category_id) {
        Ok(paths) => paths,
        Err(err) => return Err(rollback_staged_removal(staged, err)),
    };

    if let Some(staged) = staged {
        staged.purge();
    }
    for path_str in orphaned_paths {
        let _ = delete_attachment_blob_if_exists(vault_root, Path::new(&path_str));
    }
    Ok(())
}

/* Deletes the category row and returns attachment blobs that lost their last reference */
fn delete_category_rows_in_tx(
    conn: &mut Connection,
    category_id: &str,
) -> Result<Vec<String>, AppError> {
    let tx = conn.transaction()?;
    let candidate_paths: Vec<String> = {
        let mut stmt = tx.prepare(
            "SELECT DISTINCT a.stored_vault_path
             FROM entry_attachments a
             INNER JOIN entries e ON e.id = a.entry_id
             WHERE e.category_id = ?1",
        )?;
        let mapped = stmt.query_map(params![category_id], |r| r.get(0))?;
        let mut paths = Vec::new();
        for p in mapped {
            paths.push(p?);
        }
        paths
    };

    tx.execute("DELETE FROM categories WHERE id = ?1", params![category_id])?;

    let mut orphaned_paths = Vec::new();
    for path_str in candidate_paths {
        let remaining: i64 = tx.query_row(
            "SELECT COUNT(*) FROM entry_attachments WHERE stored_vault_path = ?1",
            params![path_str],
            |r| r.get(0),
        )?;
        if remaining == 0 {
            orphaned_paths.push(path_str);
        }
    }
    tx.commit()?;
    Ok(orphaned_paths)
}

pub fn collapse_and_lowercase(raw: &str) -> String {
    let mut out = String::new();
    for word in raw.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&word.to_lowercase());
    }
    out
}

fn normalize_and_validate_group_scope(
    conn: &Connection,
    project_id: &str,
    raw_group_id: Option<&str>,
) -> Result<Option<String>, AppError> {
    let Some(gid) = raw_group_id else {
        return Ok(None);
    };
    let trimmed = gid.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let group = get_category_group_by_id(conn, trimmed)?;
    if group.project_id != project_id {
        return Err(AppError::Validation(
            "Selected category group belongs to a different project".to_string(),
        ));
    }
    Ok(Some(group.id))
}

fn allocate_unique_category_slug(
    conn: &Connection,
    project_id: &str,
    name: &str,
) -> Result<String, AppError> {
    let base = build_windows_safe_slug(name);
    let mut candidate = base.clone();
    let mut suffix: u32 = 2;

    loop {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM categories WHERE project_id = ?1 AND slug = ?2",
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

fn map_category_group_row(row: &Row<'_>) -> rusqlite::Result<CategoryGroup> {
    let collapsed_int: i64 = row.get(6)?;
    Ok(CategoryGroup {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        name_normalized: row.get(3)?,
        color_hex: row.get(4)?,
        sort_order: row.get(5)?,
        is_collapsed: collapsed_int != 0,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn map_category_row(row: &Row<'_>) -> rusqlite::Result<Category> {
    let highlighted_int: i64 = row.get(9)?;
    let archived_int: i64 = row.get(12)?;
    Ok(Category {
        id: row.get(0)?,
        project_id: row.get(1)?,
        group_id: row.get(2)?,
        name: row.get(3)?,
        name_normalized: row.get(4)?,
        slug: row.get(5)?,
        channel_symbol: row.get(6)?,
        description: row.get(7)?,
        color_hex: row.get(8)?,
        is_highlighted: highlighted_int != 0,
        vault_folder_path: row.get(10)?,
        sort_order: row.get(11)?,
        is_archived: archived_int != 0,
        entry_count: row.get(15)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_database;
    use crate::db::entries_repo::create_entry;
    use crate::db::projects_repo::create_project;
    use crate::domain::models::{Entry, NewEntryInput, NewProjectInput};
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn groups_reorders_collapses_and_ungroups_name_only_channels_cleanly() {
        let sandbox = env::temp_dir().join(format!("stp_cat_grp_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let db_path = vault_root.join("index").join("savetheplan.db");
        let mut conn = open_database(&db_path).unwrap();

        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Discord Folders Project".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let grp_eng = create_category_group(
            &mut conn,
            &NewCategoryGroupInput {
                project_id: proj.id.clone(),
                name: "Engineering".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let grp_ops = create_category_group(
            &mut conn,
            &NewCategoryGroupInput {
                project_id: proj.id.clone(),
                name: "Operations".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let ch_welcome = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "welcome".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(ch_welcome.channel_symbol, "#");
        assert_eq!(ch_welcome.description, "");
        assert!(ch_welcome.group_id.is_none());

        let ch_rust = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "rust core".to_string(),
                group_id: Some(grp_eng.id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(ch_rust.group_id.as_deref(), Some(grp_eng.id.as_str()));

        let collapsed = set_category_group_collapsed(&mut conn, &grp_eng.id, true).unwrap();
        assert!(collapsed.is_collapsed);

        /* Move ch_welcome into Operations and ch_rust to top level */
        let moved = move_and_reorder_categories(
            &mut conn,
            &proj.id,
            &[
                CategoryPlacementInput {
                    id: ch_rust.id.clone(),
                    group_id: None,
                    sort_order: 0,
                },
                CategoryPlacementInput {
                    id: ch_welcome.id.clone(),
                    group_id: Some(grp_ops.id.clone()),
                    sort_order: 0,
                },
            ],
        )
        .unwrap();

        let rust_after = moved.iter().find(|c| c.id == ch_rust.id).unwrap();
        let welcome_after = moved.iter().find(|c| c.id == ch_welcome.id).unwrap();
        assert!(rust_after.group_id.is_none());
        assert_eq!(welcome_after.group_id.as_deref(), Some(grp_ops.id.as_str()));

        /* Deleting grp_ops ungroups ch_welcome without deleting the channel */
        delete_category_group(&mut conn, &grp_ops.id).unwrap();
        let welcome_ungrouped = get_category_by_id(&conn, &ch_welcome.id).unwrap();
        assert!(welcome_ungrouped.group_id.is_none());

        let _ = fs::remove_dir_all(&sandbox);
    }

    fn sandbox_with_attached_entry(tag: &str) -> (PathBuf, PathBuf, Connection, Category, Entry) {
        let sandbox = env::temp_dir().join(format!("stp_cat_{tag}_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Channel Cleanup".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let channel = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "design notes".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let source = sandbox.join("incoming").join("wireframe.txt");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "wireframe v1").unwrap();
        let entry = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: channel.id.clone(),
                context_id: None,
                entry_type_id: None,
                body_markdown: "Wireframe draft".to_string(),
                attachment_source_paths: vec![source.to_string_lossy().to_string()],
            },
        )
        .unwrap();
        (sandbox, vault_root, conn, channel, entry)
    }

    #[test]
    fn deletes_category_folder_and_orphaned_blobs_only_after_the_commit() {
        let (sandbox, vault_root, mut conn, channel, entry) = sandbox_with_attached_entry("commit");
        let folder = PathBuf::from(&channel.vault_folder_path);
        let blob = PathBuf::from(&entry.attachments[0].stored_vault_path);
        assert!(blob.is_file());
        assert!(Path::new(&entry.vault_file_path).is_file());

        conn.execute_batch(
            "CREATE TEMP TRIGGER fail_category_delete BEFORE DELETE ON categories
             BEGIN SELECT RAISE(ABORT, 'simulated database failure'); END;",
        )
        .unwrap();
        let err = delete_category(&mut conn, &vault_root, &channel.id).unwrap_err();
        assert!(matches!(err, AppError::Database(_)), "{err}");
        assert!(get_category_by_id(&conn, &channel.id).is_ok());
        assert!(folder.join("category.json").is_file());
        assert!(Path::new(&entry.vault_file_path).is_file());
        assert!(blob.is_file());

        conn.execute_batch("DROP TRIGGER fail_category_delete;")
            .unwrap();
        delete_category(&mut conn, &vault_root, &channel.id).unwrap();
        assert!(get_category_by_id(&conn, &channel.id).is_err());
        assert!(!folder.exists());
        assert!(!blob.exists());
        assert!(sandbox.join("incoming").join("wireframe.txt").is_file());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn deletes_tampered_categories_without_touching_outside_files_or_blobs() {
        let (sandbox, vault_root, mut conn, channel, entry) = sandbox_with_attached_entry("tamper");
        let outside = sandbox.join("Documents");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("budget.xlsx"), "precious").unwrap();
        let folder = channel.vault_folder_path.clone();

        /* A tampered attachment path is never deleted, while the category itself still goes */
        conn.execute(
            "UPDATE entry_attachments SET stored_vault_path = ?1 WHERE entry_id = ?2",
            params![outside.join("budget.xlsx").to_string_lossy(), entry.id],
        )
        .unwrap();
        delete_category(&mut conn, &vault_root, &channel.id).unwrap();
        assert!(get_category_by_id(&conn, &channel.id).is_err());
        assert!(!Path::new(&folder).exists());

        /* A tampered category folder is never touched either: only the rows are deleted */
        for (idx, tampered) in [
            outside.clone(),
            vault_root.clone(),
            vault_root.join("projects"),
        ]
        .iter()
        .enumerate()
        {
            let doomed = create_category(
                &mut conn,
                &NewCategoryInput {
                    project_id: channel.project_id.clone(),
                    name: format!("tampered {idx}"),
                    ..Default::default()
                },
            )
            .unwrap();
            conn.execute(
                "UPDATE categories SET vault_folder_path = ?1 WHERE id = ?2",
                params![tampered.to_string_lossy(), doomed.id],
            )
            .unwrap();
            delete_category(&mut conn, &vault_root, &doomed.id).unwrap();
            assert!(get_category_by_id(&conn, &doomed.id).is_err());
            assert!(Path::new(&doomed.vault_folder_path)
                .join("category.json")
                .is_file());
        }
        assert_eq!(
            fs::read_to_string(outside.join("budget.xlsx")).unwrap(),
            "precious"
        );
        let project = get_project_by_id(&conn, &channel.project_id).unwrap();
        assert!(Path::new(&project.vault_folder_path)
            .join("project.json")
            .is_file());
        assert!(vault_root.join("index").join("savetheplan.db").is_file());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn refuses_channel_and_group_changes_in_folders_outside_the_vault() {
        let (sandbox, _vault_root, mut conn, channel, _entry) = sandbox_with_attached_entry("upd");
        let outside = sandbox.join("Documents");
        fs::create_dir_all(&outside).unwrap();
        let assert_refused = |result: Result<(), AppError>| match result {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused vault path"), "{msg}"),
            other => panic!("expected a refused vault path, got {other:?}"),
        };

        /* A channel whose own folder was tampered with can be neither edited nor moved */
        conn.execute(
            "UPDATE categories SET vault_folder_path = ?1 WHERE id = ?2",
            params![outside.to_string_lossy(), channel.id],
        )
        .unwrap();
        let before = get_category_by_id(&conn, &channel.id).unwrap();
        let edit = UpdateCategoryInput {
            id: channel.id.clone(),
            name: "renamed".to_string(),
            description: Some("changed".to_string()),
            sort_order: 7,
            is_archived: true,
            ..Default::default()
        };
        assert_refused(update_category(&mut conn, &edit).map(|_| ()));
        let placement = CategoryPlacementInput {
            id: channel.id.clone(),
            group_id: None,
            sort_order: 3,
        };
        assert_refused(
            move_and_reorder_categories(&mut conn, &channel.project_id, &[placement]).map(|_| ()),
        );
        assert_eq!(get_category_by_id(&conn, &channel.id).unwrap(), before);

        /* A tampered project folder refuses new channels and every group change */
        conn.execute(
            "UPDATE projects SET vault_folder_path = ?1 WHERE id = ?2",
            params![outside.to_string_lossy(), channel.project_id],
        )
        .unwrap();
        let new_channel = NewCategoryInput {
            project_id: channel.project_id.clone(),
            name: "fresh".to_string(),
            ..Default::default()
        };
        assert_refused(create_category(&mut conn, &new_channel).map(|_| ()));
        let new_group = NewCategoryGroupInput {
            project_id: channel.project_id.clone(),
            name: "Ops".to_string(),
            ..Default::default()
        };
        assert_refused(create_category_group(&mut conn, &new_group).map(|_| ()));
        assert_refused(reorder_category_groups(&mut conn, &channel.project_id, &[]).map(|_| ()));
        assert_eq!(
            list_categories_for_project(&conn, &channel.project_id, true)
                .unwrap()
                .len(),
            1
        );
        assert!(list_category_groups_for_project(&conn, &channel.project_id)
            .unwrap()
            .is_empty());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_new_channels_below_an_outward_categories_junction() {
        use crate::storage::vault_sync::make_test_junction;

        let sandbox = env::temp_dir().join(format!("stp_cat_jct_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Linked Channels".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let categories_dir = Path::new(&proj.vault_folder_path).join("categories");
        fs::remove_dir(&categories_dir).unwrap();
        if !make_test_junction(&categories_dir, &outside) {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            drop(conn);
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }
        let assert_refused = |result: Result<Category, AppError>| match result {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused vault path"), "{msg}"),
            other => panic!("expected a refused vault path, got {other:?}"),
        };

        /* The new channel folder would resolve outside, so every attempt is refused before the
        insert: a retry neither adds a row nor finds the name already taken */
        let new_channel = NewCategoryInput {
            project_id: proj.id.clone(),
            name: "notes".to_string(),
            ..Default::default()
        };
        for _attempt in 0..2 {
            assert_refused(create_category(&mut conn, &new_channel));
        }
        assert!(list_categories_for_project(&conn, &proj.id, true)
            .unwrap()
            .is_empty());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        /* Group changes only write category_groups.json in the project folder and keep working */
        let group = NewCategoryGroupInput {
            project_id: proj.id.clone(),
            name: "Ops".to_string(),
            ..Default::default()
        };
        create_category_group(&mut conn, &group).unwrap();
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        let _ = fs::remove_dir(&categories_dir);
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_channel_and_group_rewrites_through_linked_metadata_files() {
        use crate::storage::vault_sync::make_test_junction;

        let (sandbox, _vault_root, mut conn, channel, _entry) = sandbox_with_attached_entry("meta");
        let project_id = channel.project_id.clone();
        let new_group = |name: &str| NewCategoryGroupInput {
            project_id: project_id.clone(),
            name: name.to_string(),
            ..Default::default()
        };
        let placement = |group_id: Option<String>| CategoryPlacementInput {
            id: channel.id.clone(),
            group_id,
            sort_order: 0,
        };
        let group = create_category_group(&mut conn, &new_group("Design")).unwrap();
        let into_group = [placement(Some(group.id.clone()))];
        move_and_reorder_categories(&mut conn, &project_id, &into_group).unwrap();
        let grouped = get_category_by_id(&conn, &channel.id).unwrap();
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let channel_json = Path::new(&channel.vault_folder_path).join("category.json");
        fs::remove_file(&channel_json).unwrap();
        if !make_test_junction(&channel_json, &outside) {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            drop(conn);
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }
        let assert_refused = |result: Result<(), AppError>| match result {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused vault path"), "{msg}"),
            other => panic!("expected a refused vault path, got {other:?}"),
        };

        /* Each of these rewrites category.json of the channel, which now resolves outside, so
        each is refused before the database changes rather than after the commit */
        let edit = UpdateCategoryInput {
            id: channel.id.clone(),
            name: "renamed".to_string(),
            group_id: Some(group.id.clone()),
            description: Some("changed".to_string()),
            sort_order: 5,
            ..Default::default()
        };
        assert_refused(update_category(&mut conn, &edit).map(|_| ()));
        let ungroup = [placement(None)];
        assert_refused(move_and_reorder_categories(&mut conn, &project_id, &ungroup).map(|_| ()));
        assert_refused(delete_category_group(&mut conn, &group.id));
        assert_eq!(get_category_by_id(&conn, &channel.id).unwrap(), grouped);

        /* Every group change rewrites category_groups.json, so a link there refuses them all */
        let project = get_project_by_id(&conn, &project_id).unwrap();
        let groups_json = Path::new(&project.vault_folder_path).join("category_groups.json");
        fs::remove_file(&groups_json).unwrap();
        let made_link = make_test_junction(&groups_json, &outside);
        assert!(made_link, "no junction at {}", groups_json.display());
        let rename = UpdateCategoryGroupInput {
            id: group.id.clone(),
            name: "Renamed".to_string(),
            is_collapsed: true,
            sort_order: 3,
            ..Default::default()
        };
        assert_refused(create_category_group(&mut conn, &new_group("Ops")).map(|_| ()));
        assert_refused(update_category_group(&mut conn, &rename).map(|_| ()));
        assert_refused(set_category_group_collapsed(&mut conn, &group.id, true).map(|_| ()));
        let order = [group.id.clone()];
        assert_refused(reorder_category_groups(&mut conn, &project_id, &order).map(|_| ()));
        let groups = list_category_groups_for_project(&conn, &project_id).unwrap();
        assert_eq!(groups, vec![group]);
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        let _ = fs::remove_dir(&channel_json);
        let _ = fs::remove_dir(&groups_json);
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn keeps_channel_moves_working_beside_a_linked_entries_folder() {
        use crate::storage::vault_sync::make_test_junction;

        let (sandbox, _vault_root, mut conn, channel, _entry) = sandbox_with_attached_entry("sub");
        let project_id = channel.project_id.clone();
        let new_channel = NewCategoryInput {
            project_id: project_id.clone(),
            name: "ops".to_string(),
            ..Default::default()
        };
        let other = create_category(&mut conn, &new_channel).unwrap();
        let new_group = NewCategoryGroupInput {
            project_id: project_id.clone(),
            name: "Design".to_string(),
            ..Default::default()
        };
        let group = create_category_group(&mut conn, &new_group).unwrap();
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let entries_dir = Path::new(&channel.vault_folder_path).join("entries");
        fs::remove_dir_all(&entries_dir).unwrap();
        if !make_test_junction(&entries_dir, &outside) {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            drop(conn);
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }

        /* The channel sync writes nothing below the entries folder, so a link there refuses no
        drag and drop of the project's channels, no archiving and no deletion of the group */
        let placements: Vec<CategoryPlacementInput> = [&channel, &other]
            .iter()
            .enumerate()
            .map(|(idx, cat)| CategoryPlacementInput {
                id: cat.id.clone(),
                group_id: Some(group.id.clone()),
                sort_order: idx as i64,
            })
            .collect();
        move_and_reorder_categories(&mut conn, &project_id, &placements).unwrap();
        let archive = UpdateCategoryInput {
            id: channel.id.clone(),
            name: channel.name.clone(),
            group_id: Some(group.id.clone()),
            is_archived: true,
            ..Default::default()
        };
        assert!(update_category(&mut conn, &archive).unwrap().is_archived);
        delete_category_group(&mut conn, &group.id).unwrap();
        assert_eq!(get_category_by_id(&conn, &other.id).unwrap().group_id, None);
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        let _ = fs::remove_dir(&entries_dir);
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn toggles_channel_highlighting_and_persists_category_and_group_colors() {
        let sandbox = env::temp_dir().join(format!("stp_cat_color_hl_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();

        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Color Studio".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let grp = create_category_group(
            &mut conn,
            &NewCategoryGroupInput {
                project_id: proj.id.clone(),
                name: "Frontend".to_string(),
                color_hex: Some("#10b981".to_string()),
            },
        )
        .unwrap();
        assert_eq!(grp.color_hex.as_deref(), Some("#10B981"));

        let grp_cleared = set_category_group_color(&mut conn, &grp.id, None).unwrap();
        assert!(grp_cleared.color_hex.is_none());

        let chan = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "announcements".to_string(),
                group_id: Some(grp.id),
                color_hex: Some("#f43f5e".to_string()),
                is_highlighted: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(chan.is_highlighted);
        assert_eq!(chan.color_hex.as_deref(), Some("#F43F5E"));

        let unhighlighted = set_category_highlighted(&mut conn, &chan.id, false).unwrap();
        assert!(!unhighlighted.is_highlighted);
        assert_eq!(unhighlighted.color_hex.as_deref(), Some("#F43F5E"));

        let rehighlighted = set_category_highlighted(&mut conn, &chan.id, true).unwrap();
        assert!(rehighlighted.is_highlighted);

        let color_cleared = set_category_color(&mut conn, &chan.id, None).unwrap();
        assert!(color_cleared.color_hex.is_none());
        assert!(color_cleared.is_highlighted);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

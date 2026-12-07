// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository for optional Entry Contexts and Entry Types (channel-scoped with project lookup for Kanban).

use crate::db::categories_repo::get_category_by_id;
use crate::domain::models::{
    validate_hex_color, validate_non_empty_trimmed, EntryContext, EntryType, NewContextInput,
    NewEntryTypeInput, UpdateContextInput, UpdateEntryTypeInput,
};
use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use uuid::Uuid;

pub fn list_contexts_for_category(
    conn: &Connection,
    category_id: &str,
) -> Result<Vec<EntryContext>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, category_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
         FROM contexts
         WHERE category_id = ?1
         ORDER BY sort_order ASC, lower(name) ASC",
    )?;
    let rows = stmt.query_map(params![category_id], map_context_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn list_contexts_for_project(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<EntryContext>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, category_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
         FROM contexts
         WHERE project_id = ?1
            OR (
                project_id IS NULL
                AND EXISTS (
                    SELECT 1 FROM kanban_tasks k
                    WHERE k.project_id = ?1 AND k.context_id = contexts.id
                )
            )
         ORDER BY sort_order ASC, lower(name) ASC",
    )?;
    let rows = stmt.query_map(params![project_id], map_context_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn get_context_by_id(conn: &Connection, context_id: &str) -> Result<EntryContext, AppError> {
    conn.query_row(
        "SELECT id, project_id, category_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
         FROM contexts
         WHERE id = ?1",
        params![context_id],
        map_context_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Context not found: {context_id}")))
}

pub fn create_context(
    conn: &Connection,
    input: &NewContextInput,
) -> Result<EntryContext, AppError> {
    let raw_category_id = input
        .category_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation("Channel (categoryId) is required to create a context".to_string())
        })?;
    let category = get_category_by_id(conn, raw_category_id)?;
    if let Some(raw_project_id) = input
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if raw_project_id != category.project_id {
            return Err(AppError::Validation(
                "Selected channel does not belong to the specified project".to_string(),
            ));
        }
    }

    let name = validate_non_empty_trimmed(&input.name, "Context name")?;
    let symbol = validate_non_empty_trimmed(&input.symbol, "Context symbol")?;
    let color_preset = validate_non_empty_trimmed(&input.color_preset, "Color preset")?;
    let color_hex = validate_hex_color(&input.color_hex)?;

    let duplicate_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM contexts WHERE category_id = ?1 AND lower(name) = lower(?2)",
        params![category.id, name],
        |r| r.get(0),
    )?;
    if duplicate_count > 0 {
        return Err(AppError::Validation(format!(
            "A context named {name} already exists in this channel"
        )));
    }

    let now_ms = Utc::now().timestamp_millis();
    let id = format!("ctx_{}", Uuid::new_v4().simple());

    let sort_order: i64 = conn.query_row(
        "SELECT CASE WHEN COUNT(*) = 0 THEN 0 ELSE MAX(sort_order) + 1 END
         FROM contexts WHERE category_id = ?1",
        params![category.id],
        |r| r.get(0),
    )?;

    conn.execute(
        "INSERT INTO contexts (
            id, project_id, category_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            category.project_id,
            category.id,
            name,
            symbol,
            color_preset,
            color_hex,
            sort_order,
            now_ms,
            now_ms,
        ],
    )?;

    get_context_by_id(conn, &id)
}

pub fn update_context(
    conn: &Connection,
    input: &UpdateContextInput,
) -> Result<EntryContext, AppError> {
    let existing = get_context_by_id(conn, &input.id)?;
    let name = validate_non_empty_trimmed(&input.name, "Context name")?;
    let symbol = validate_non_empty_trimmed(&input.symbol, "Context symbol")?;
    let color_preset = validate_non_empty_trimmed(&input.color_preset, "Color preset")?;
    let color_hex = validate_hex_color(&input.color_hex)?;

    if let Some(ref cat_id) = existing.category_id {
        let duplicate_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM contexts
             WHERE category_id = ?1 AND lower(name) = lower(?2) AND id != ?3",
            params![cat_id, name, input.id],
            |r| r.get(0),
        )?;
        if duplicate_count > 0 {
            return Err(AppError::Validation(format!(
                "Another context named {name} already exists in this channel"
            )));
        }
    }

    let now_ms = Utc::now().timestamp_millis();

    conn.execute(
        "UPDATE contexts
         SET name = ?1, symbol = ?2, color_preset = ?3, color_hex = ?4, sort_order = ?5, updated_at = ?6
         WHERE id = ?7",
        params![
            name,
            symbol,
            color_preset,
            color_hex,
            input.sort_order,
            now_ms,
            input.id,
        ],
    )?;

    get_context_by_id(conn, &input.id)
}

pub fn delete_context(conn: &Connection, context_id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM contexts WHERE id = ?1", params![context_id])?;
    Ok(())
}

pub fn list_entry_types_for_category(
    conn: &Connection,
    category_id: &str,
) -> Result<Vec<EntryType>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, category_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
         FROM entry_types
         WHERE category_id = ?1
         ORDER BY sort_order ASC, lower(name) ASC",
    )?;
    let rows = stmt.query_map(params![category_id], map_entry_type_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn get_entry_type_by_id(conn: &Connection, type_id: &str) -> Result<EntryType, AppError> {
    conn.query_row(
        "SELECT id, project_id, category_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
         FROM entry_types
         WHERE id = ?1",
        params![type_id],
        map_entry_type_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Entry type not found: {type_id}")))
}

pub fn create_entry_type(
    conn: &Connection,
    input: &NewEntryTypeInput,
) -> Result<EntryType, AppError> {
    let raw_category_id = input
        .category_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation(
                "Channel (categoryId) is required to create an entry type".to_string(),
            )
        })?;
    let category = get_category_by_id(conn, raw_category_id)?;
    if let Some(raw_project_id) = input
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if raw_project_id != category.project_id {
            return Err(AppError::Validation(
                "Selected channel does not belong to the specified project".to_string(),
            ));
        }
    }

    let name = validate_non_empty_trimmed(&input.name, "Entry type name")?;
    let symbol = validate_non_empty_trimmed(&input.symbol, "Entry type symbol")?;
    let color_preset = validate_non_empty_trimmed(&input.color_preset, "Color preset")?;
    let color_hex = validate_hex_color(&input.color_hex)?;

    let duplicate_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM entry_types WHERE category_id = ?1 AND lower(name) = lower(?2)",
        params![category.id, name],
        |r| r.get(0),
    )?;
    if duplicate_count > 0 {
        return Err(AppError::Validation(format!(
            "An entry type named {name} already exists in this channel"
        )));
    }

    let now_ms = Utc::now().timestamp_millis();
    let id = format!("type_{}", Uuid::new_v4().simple());

    let sort_order: i64 = conn.query_row(
        "SELECT CASE WHEN COUNT(*) = 0 THEN 0 ELSE MAX(sort_order) + 1 END
         FROM entry_types WHERE category_id = ?1",
        params![category.id],
        |r| r.get(0),
    )?;

    conn.execute(
        "INSERT INTO entry_types (
            id, project_id, category_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            category.project_id,
            category.id,
            name,
            symbol,
            color_preset,
            color_hex,
            sort_order,
            now_ms,
            now_ms,
        ],
    )?;

    get_entry_type_by_id(conn, &id)
}

pub fn update_entry_type(
    conn: &Connection,
    input: &UpdateEntryTypeInput,
) -> Result<EntryType, AppError> {
    let existing = get_entry_type_by_id(conn, &input.id)?;
    let name = validate_non_empty_trimmed(&input.name, "Entry type name")?;
    let symbol = validate_non_empty_trimmed(&input.symbol, "Entry type symbol")?;
    let color_preset = validate_non_empty_trimmed(&input.color_preset, "Color preset")?;
    let color_hex = validate_hex_color(&input.color_hex)?;

    if let Some(ref cat_id) = existing.category_id {
        let duplicate_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM entry_types
             WHERE category_id = ?1 AND lower(name) = lower(?2) AND id != ?3",
            params![cat_id, name, input.id],
            |r| r.get(0),
        )?;
        if duplicate_count > 0 {
            return Err(AppError::Validation(format!(
                "Another entry type named {name} already exists in this channel"
            )));
        }
    }

    let now_ms = Utc::now().timestamp_millis();

    conn.execute(
        "UPDATE entry_types
         SET name = ?1, symbol = ?2, color_preset = ?3, color_hex = ?4, sort_order = ?5, updated_at = ?6
         WHERE id = ?7",
        params![
            name,
            symbol,
            color_preset,
            color_hex,
            input.sort_order,
            now_ms,
            input.id,
        ],
    )?;

    get_entry_type_by_id(conn, &input.id)
}

pub fn delete_entry_type(conn: &Connection, type_id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM entry_types WHERE id = ?1", params![type_id])?;
    Ok(())
}

pub(crate) fn map_context_row(row: &Row<'_>) -> rusqlite::Result<EntryContext> {
    Ok(EntryContext {
        id: row.get(0)?,
        project_id: row.get(1)?,
        category_id: row.get(2)?,
        name: row.get(3)?,
        symbol: row.get(4)?,
        color_preset: row.get(5)?,
        color_hex: row.get(6)?,
        sort_order: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

pub(crate) fn map_entry_type_row(row: &Row<'_>) -> rusqlite::Result<EntryType> {
    Ok(EntryType {
        id: row.get(0)?,
        project_id: row.get(1)?,
        category_id: row.get(2)?,
        name: row.get(3)?,
        symbol: row.get(4)?,
        color_preset: row.get(5)?,
        color_hex: row.get(6)?,
        sort_order: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::categories_repo::create_category;
    use crate::db::connection::open_database;
    use crate::db::projects_repo::create_project;
    use crate::domain::models::{NewCategoryInput, NewProjectInput};
    use std::env;
    use std::fs;

    #[test]
    fn starts_empty_and_isolates_contexts_and_entry_types_per_channel() {
        let sandbox = env::temp_dir().join(format!("stp_meta_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("Vault");
        let db_path = vault_root.join("index").join("savetheplan.db");

        let mut conn = open_database(&db_path).unwrap();
        let proj_a = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Server Alpha".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let proj_b = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Server Beta".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        /* New servers start with zero project-level contexts */
        assert!(list_contexts_for_project(&conn, &proj_a.id).unwrap().is_empty());
        assert!(list_contexts_for_project(&conn, &proj_b.id).unwrap().is_empty());

        let ch_a1 = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj_a.id.clone(),
                name: "architecture".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let ch_a2 = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj_a.id.clone(),
                name: "operations".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let ch_b1 = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj_b.id.clone(),
                name: "general".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        /* Newly created channels start completely empty */
        assert!(list_contexts_for_category(&conn, &ch_a1.id).unwrap().is_empty());
        assert!(list_entry_types_for_category(&conn, &ch_a1.id).unwrap().is_empty());
        assert!(list_contexts_for_category(&conn, &ch_a2.id).unwrap().is_empty());
        assert!(list_entry_types_for_category(&conn, &ch_a2.id).unwrap().is_empty());

        /* Missing or mismatched category_id is rejected */
        assert!(create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj_a.id.clone()),
                category_id: None,
                name: "Orphan".to_string(),
                symbol: "@".to_string(),
                color_preset: "indigo".to_string(),
                color_hex: "#5865F2".to_string(),
            },
        )
        .is_err());
        assert!(create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj_b.id.clone()),
                category_id: Some(ch_a1.id.clone()),
                name: "Cross Project".to_string(),
                symbol: "@".to_string(),
                color_preset: "indigo".to_string(),
                color_hex: "#5865F2".to_string(),
            },
        )
        .is_err());

        /* Same name is allowed across different channels in the same server */
        let ctx_a1 = create_context(
            &conn,
            &NewContextInput {
                project_id: None,
                category_id: Some(ch_a1.id.clone()),
                name: "Architecture".to_string(),
                symbol: "@".to_string(),
                color_preset: "indigo".to_string(),
                color_hex: "#5865F2".to_string(),
            },
        )
        .unwrap();
        assert_eq!(ctx_a1.project_id.as_deref(), Some(proj_a.id.as_str()));
        assert_eq!(ctx_a1.category_id.as_deref(), Some(ch_a1.id.as_str()));

        let ctx_a2 = create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj_a.id.clone()),
                category_id: Some(ch_a2.id.clone()),
                name: "Architecture".to_string(),
                symbol: "!".to_string(),
                color_preset: "amber".to_string(),
                color_hex: "#F59E0B".to_string(),
            },
        )
        .unwrap();
        assert_ne!(ctx_a1.id, ctx_a2.id);

        /* Duplicate name (case-insensitive) within the same channel is rejected */
        assert!(create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj_a.id.clone()),
                category_id: Some(ch_a1.id.clone()),
                name: "architecture".to_string(),
                symbol: "#".to_string(),
                color_preset: "cyan".to_string(),
                color_hex: "#06B6D4".to_string(),
            },
        )
        .is_err());

        /* Updating and deleting in ch_a1 leaves ch_a2 untouched */
        let updated_a1 = update_context(
            &conn,
            &UpdateContextInput {
                id: ctx_a1.id.clone(),
                name: "Core Design".to_string(),
                symbol: "*".to_string(),
                color_preset: "custom".to_string(),
                color_hex: "#D8B252".to_string(),
                sort_order: ctx_a1.sort_order,
            },
        )
        .unwrap();
        assert_eq!(updated_a1.color_hex, "#D8B252");

        let list_a2 = list_contexts_for_category(&conn, &ch_a2.id).unwrap();
        assert_eq!(list_a2.len(), 1);
        assert_eq!(list_a2[0].name, "Architecture");
        assert_eq!(list_a2[0].color_hex, "#F59E0B");

        /* Entry types are also isolated per channel and allow duplicate names across channels */
        let type_a1 = create_entry_type(
            &conn,
            &NewEntryTypeInput {
                project_id: Some(proj_a.id.clone()),
                category_id: Some(ch_a1.id.clone()),
                name: "Decision".to_string(),
                symbol: "*".to_string(),
                color_preset: "emerald".to_string(),
                color_hex: "#4A9E73".to_string(),
            },
        )
        .unwrap();
        let type_a2 = create_entry_type(
            &conn,
            &NewEntryTypeInput {
                project_id: Some(proj_a.id.clone()),
                category_id: Some(ch_a2.id.clone()),
                name: "Decision".to_string(),
                symbol: "+".to_string(),
                color_preset: "violet".to_string(),
                color_hex: "#8B5CF6".to_string(),
            },
        )
        .unwrap();
        assert!(create_entry_type(
            &conn,
            &NewEntryTypeInput {
                project_id: None,
                category_id: Some(ch_a1.id.clone()),
                name: "DECISION".to_string(),
                symbol: "#".to_string(),
                color_preset: "slate".to_string(),
                color_hex: "#94A3B8".to_string(),
            },
        )
        .is_err());

        delete_entry_type(&conn, &type_a1.id).unwrap();
        assert!(list_entry_types_for_category(&conn, &ch_a1.id).unwrap().is_empty());
        assert_eq!(list_entry_types_for_category(&conn, &ch_a2.id).unwrap(), vec![type_a2]);

        /* Project-wide Kanban lookup returns all contexts across channels of proj_a only */
        let _ctx_b1 = create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj_b.id.clone()),
                category_id: Some(ch_b1.id.clone()),
                name: "Beta Only".to_string(),
                symbol: "?".to_string(),
                color_preset: "cyan".to_string(),
                color_hex: "#06B6D4".to_string(),
            },
        )
        .unwrap();
        let proj_a_contexts = list_contexts_for_project(&conn, &proj_a.id).unwrap();
        assert_eq!(proj_a_contexts.len(), 2);
        assert!(proj_a_contexts.iter().all(|c| c.project_id.as_deref() == Some(proj_a.id.as_str())));

        delete_context(&conn, &ctx_a1.id).unwrap();
        assert!(list_contexts_for_category(&conn, &ch_a1.id).unwrap().is_empty());
        assert_eq!(list_contexts_for_category(&conn, &ch_a2.id).unwrap().len(), 1);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

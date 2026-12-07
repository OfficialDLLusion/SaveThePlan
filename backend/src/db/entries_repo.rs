// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository for Category stream Entries, local Attachments, Pinned state, and linked Kanban status.

use crate::db::categories_repo::get_category_by_id;
use crate::db::links_repo::{
    list_outgoing_link_names_for_entry, list_topic_tags_for_entry,
    prune_orphaned_project_topics_in_tx, sync_entry_links_and_topics_in_tx,
};
use crate::db::metadata_repo::{get_context_by_id, get_entry_type_by_id};
use crate::db::projects_repo::get_project_by_id;
use crate::domain::message_parser::parse_entry_markdown;
use crate::domain::models::{
    Attachment, Entry, EntryLinkedTask, KanbanPriority, NewEntryInput, StagedAttachment,
    UpdateEntryInput,
};
use crate::error::AppError;
use crate::storage::attachment_store::{
    delete_attachment_blob_if_exists, store_project_attachment,
};
use crate::storage::path_safety::{ensure_inside_vault_projects, vault_root_of_index};
use crate::storage::vault_layout::entry_markdown_file_path;
use crate::storage::vault_sync::{
    ensure_write_targets_inside, entry_write_targets, remove_entry_from_vault, sync_entry_to_vault,
};
use crate::storage::vault_trash::rollback_staged_removal;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;
use uuid::Uuid;

pub fn create_entry(conn: &mut Connection, input: &NewEntryInput) -> Result<Entry, AppError> {
    if input.body_markdown.trim().is_empty() && input.attachment_source_paths.is_empty() {
        return Err(AppError::Validation(
            "Entry must include message text or at least one local file attachment".to_string(),
        ));
    }

    let body_markdown = input.body_markdown.trim_end().to_string();

    let project = get_project_by_id(conn, &input.project_id)?;
    let category = get_category_by_id(conn, &input.category_id)?;
    if category.project_id != project.id {
        return Err(AppError::Validation(
            "Selected channel does not belong to the active project".to_string(),
        ));
    }

    validate_optional_metadata_scope(
        conn,
        &project.id,
        &category.id,
        input.context_id.as_deref(),
        input.entry_type_id.as_deref(),
    )?;

    /* The entry file is built from the stored channel folder: a folder outside the vault, or a
    file that would land outside (an outward junction at <channel>\entries), is refused before any
    attachment is copied or the row is inserted */
    let vault_root = vault_root_of_index(conn)?;
    ensure_inside_vault_projects(&vault_root, Path::new(&category.vault_folder_path))?;
    let entry_id = format!("ent_{}", Uuid::new_v4().simple());
    let entry_vault_buf =
        entry_markdown_file_path(Path::new(&category.vault_folder_path), &entry_id);
    ensure_write_targets_inside(&vault_root, &entry_write_targets(&entry_vault_buf))?;

    let project_vault_dir = Path::new(&project.vault_folder_path);
    let mut staged_attachments: Vec<StagedAttachment> =
        Vec::with_capacity(input.attachment_source_paths.len());
    for raw_src in &input.attachment_source_paths {
        let trimmed = raw_src.trim();
        if !trimmed.is_empty() {
            let staged =
                store_project_attachment(&vault_root, project_vault_dir, Path::new(trimmed))?;
            staged_attachments.push(staged);
        }
    }

    let parsed = parse_entry_markdown(&body_markdown);
    let search_tags_cache = build_search_tags_cache(&parsed, &staged_attachments);

    let vault_file_path = entry_vault_buf.to_string_lossy().to_string();
    let now_ms = Utc::now().timestamp_millis();

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO entries (
            id, project_id, category_id, context_id, entry_type_id,
            body_markdown, search_tags_cache, vault_file_path,
            is_pinned, pinned_at, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, NULL, ?9, ?10)",
        params![
            entry_id,
            project.id,
            category.id,
            input.context_id,
            input.entry_type_id,
            body_markdown,
            search_tags_cache,
            vault_file_path,
            now_ms,
            now_ms,
        ],
    )?;

    for staged in &staged_attachments {
        let att_id = format!("att_{}", Uuid::new_v4().simple());
        tx.execute(
            "INSERT INTO entry_attachments (
                id, entry_id, project_id, original_file_name,
                stored_vault_path, extension, byte_size, blake3_hash, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                att_id,
                entry_id,
                project.id,
                staged.original_file_name,
                staged.stored_vault_path,
                staged.extension,
                staged.byte_size,
                staged.blake3_hash,
                now_ms,
            ],
        )?;
    }

    sync_entry_links_and_topics_in_tx(
        &tx,
        &project.id,
        &entry_id,
        &category.id,
        &parsed,
        now_ms,
    )?;
    tx.commit()?;

    let created = get_entry_by_id(conn, &entry_id)?;
    sync_entry_to_vault(&vault_root, &created, &category.name)?;
    Ok(created)
}

pub fn update_entry(conn: &mut Connection, input: &UpdateEntryInput) -> Result<Entry, AppError> {
    let existing = get_entry_by_id(conn, &input.id)?;
    if input.body_markdown.trim().is_empty() && existing.attachments.is_empty() {
        return Err(AppError::Validation(
            "Entry body cannot be empty when no local files are attached".to_string(),
        ));
    }

    let body_markdown = input.body_markdown.trim_end().to_string();

    validate_optional_metadata_scope(
        conn,
        &existing.project_id,
        &existing.category_id,
        input.context_id.as_deref(),
        input.entry_type_id.as_deref(),
    )?;

    /* The entry file is rewritten after the commit, so a stored path outside the vault refuses
    the edit before the database changes */
    let vault_root = vault_root_of_index(conn)?;
    let entry_file = Path::new(&existing.vault_file_path);
    ensure_write_targets_inside(&vault_root, &entry_write_targets(entry_file))?;

    let category = get_category_by_id(conn, &existing.category_id)?;
    let parsed = parse_entry_markdown(&body_markdown);
    let attachment_names: Vec<&str> = existing
        .attachments
        .iter()
        .map(|a| a.original_file_name.as_str())
        .collect();
    let search_tags_cache = build_search_tags_cache_from_names(&parsed, &attachment_names);
    let now_ms = Utc::now().timestamp_millis();

    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE entries
         SET context_id = ?1,
             entry_type_id = ?2,
             body_markdown = ?3,
             search_tags_cache = ?4,
             updated_at = ?5
         WHERE id = ?6",
        params![
            input.context_id,
            input.entry_type_id,
            body_markdown,
            search_tags_cache,
            now_ms,
            input.id,
        ],
    )?;

    sync_entry_links_and_topics_in_tx(
        &tx,
        &existing.project_id,
        &existing.id,
        &existing.category_id,
        &parsed,
        now_ms,
    )?;
    tx.commit()?;

    let updated = get_entry_by_id(conn, &input.id)?;
    sync_entry_to_vault(&vault_root, &updated, &category.name)?;
    Ok(updated)
}

pub fn set_entry_pinned(
    conn: &mut Connection,
    entry_id: &str,
    is_pinned: bool,
) -> Result<Entry, AppError> {
    let existing = get_entry_by_id(conn, entry_id)?;
    let vault_root = vault_root_of_index(conn)?;
    let entry_file = Path::new(&existing.vault_file_path);
    ensure_write_targets_inside(&vault_root, &entry_write_targets(entry_file))?;
    let category = get_category_by_id(conn, &existing.category_id)?;
    let now_ms = Utc::now().timestamp_millis();
    let pinned_at = if is_pinned { Some(now_ms) } else { None };

    conn.execute(
        "UPDATE entries
         SET is_pinned = ?1, pinned_at = ?2, updated_at = ?3
         WHERE id = ?4",
        params![i64::from(is_pinned), pinned_at, now_ms, entry_id],
    )?;

    let updated = get_entry_by_id(conn, entry_id)?;
    sync_entry_to_vault(&vault_root, &updated, &category.name)?;
    Ok(updated)
}

/// Deletes an entry in two phases: its Markdown file is staged in the vault trash first, then
/// the database transaction runs. A failed transaction moves the file back; after the commit
/// the file is purged and attachment blobs no other entry references are deleted. A stored path
/// outside `<vault>\projects` is never touched; only the rows are deleted.
pub fn delete_entry(
    conn: &mut Connection,
    vault_root: &Path,
    entry_id: &str,
) -> Result<(), AppError> {
    let existing = get_entry_by_id(conn, entry_id)?;
    let candidate_paths: Vec<String> = existing
        .attachments
        .iter()
        .map(|a| a.stored_vault_path.clone())
        .collect();

    let staged = remove_entry_from_vault(vault_root, Path::new(&existing.vault_file_path))?;
    let unreferenced_blobs =
        match delete_entry_rows_in_tx(conn, entry_id, &existing.project_id, candidate_paths) {
            Ok(blobs) => blobs,
            Err(err) => return Err(rollback_staged_removal(staged, err)),
        };

    if let Some(staged) = staged {
        staged.purge();
    }
    for blob_path in unreferenced_blobs {
        let _ = delete_attachment_blob_if_exists(vault_root, Path::new(&blob_path));
    }
    Ok(())
}

/* Deletes the entry row and returns attachment blobs that lost their last reference */
fn delete_entry_rows_in_tx(
    conn: &mut Connection,
    entry_id: &str,
    project_id: &str,
    candidate_paths: Vec<String>,
) -> Result<Vec<String>, AppError> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM entries WHERE id = ?1", params![entry_id])?;
    prune_orphaned_project_topics_in_tx(&tx, project_id)?;

    let mut unreferenced_blobs = Vec::new();
    for path_str in candidate_paths {
        let remaining: i64 = tx.query_row(
            "SELECT COUNT(*) FROM entry_attachments WHERE stored_vault_path = ?1",
            params![path_str],
            |r| r.get(0),
        )?;
        if remaining == 0 && !unreferenced_blobs.contains(&path_str) {
            unreferenced_blobs.push(path_str);
        }
    }
    tx.commit()?;
    Ok(unreferenced_blobs)
}

pub fn get_entry_by_id(conn: &Connection, entry_id: &str) -> Result<Entry, AppError> {
    let base = conn
        .query_row(
            "SELECT id, project_id, category_id, context_id, entry_type_id,
                    body_markdown, vault_file_path, is_pinned, pinned_at, created_at, updated_at
             FROM entries
             WHERE id = ?1",
            params![entry_id],
            map_base_entry_row,
        )
        .optional()?
        .ok_or_else(|| AppError::Validation(format!("Entry not found: {entry_id}")))?;

    hydrate_entry(conn, base)
}

pub fn list_entries_for_category(
    conn: &Connection,
    category_id: &str,
) -> Result<Vec<Entry>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, category_id, context_id, entry_type_id,
                body_markdown, vault_file_path, is_pinned, pinned_at, created_at, updated_at
         FROM entries
         WHERE category_id = ?1
         ORDER BY created_at ASC, rowid ASC",
    )?;
    let rows = stmt.query_map(params![category_id], map_base_entry_row)?;
    let mut bases = Vec::new();
    for r in rows {
        bases.push(r?);
    }

    let mut out = Vec::with_capacity(bases.len());
    for base in bases {
        out.push(hydrate_entry(conn, base)?);
    }
    Ok(out)
}

pub fn list_pinned_entries_for_category(
    conn: &Connection,
    category_id: &str,
) -> Result<Vec<Entry>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, category_id, context_id, entry_type_id,
                body_markdown, vault_file_path, is_pinned, pinned_at, created_at, updated_at
         FROM entries
         WHERE category_id = ?1 AND is_pinned = 1
         ORDER BY pinned_at DESC, created_at DESC",
    )?;
    let rows = stmt.query_map(params![category_id], map_base_entry_row)?;
    let mut bases = Vec::new();
    for r in rows {
        bases.push(r?);
    }

    let mut out = Vec::with_capacity(bases.len());
    for base in bases {
        out.push(hydrate_entry(conn, base)?);
    }
    Ok(out)
}

pub fn list_attachments_for_entry(
    conn: &Connection,
    entry_id: &str,
) -> Result<Vec<Attachment>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, entry_id, project_id, original_file_name,
                stored_vault_path, extension, byte_size, blake3_hash, created_at
         FROM entry_attachments
         WHERE entry_id = ?1
         ORDER BY created_at ASC, rowid ASC",
    )?;
    let rows = stmt.query_map(params![entry_id], |row| {
        Ok(Attachment {
            id: row.get(0)?,
            entry_id: row.get(1)?,
            project_id: row.get(2)?,
            original_file_name: row.get(3)?,
            stored_vault_path: row.get(4)?,
            extension: row.get(5)?,
            byte_size: row.get(6)?,
            blake3_hash: row.get(7)?,
            created_at: row.get(8)?,
        })
    })?;

    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

fn query_linked_task_for_entry(
    conn: &Connection,
    entry_id: &str,
) -> Result<Option<EntryLinkedTask>, AppError> {
    let found = conn
        .query_row(
            "SELECT k.id, k.title, kc.id, kc.slug, kc.name, kc.color_hex, kc.is_done_column, k.priority
             FROM kanban_tasks k
             INNER JOIN kanban_columns kc ON kc.id = k.column_id
             WHERE k.source_entry_id = ?1
             LIMIT 1",
            params![entry_id],
            |row| {
                let done_int: i64 = row.get(6)?;
                let prio_raw: String = row.get(7)?;
                let priority = KanbanPriority::from_str_checked(&prio_raw)
                    .unwrap_or(KanbanPriority::Normal);
                Ok(EntryLinkedTask {
                    task_id: row.get(0)?,
                    title: row.get(1)?,
                    column_id: row.get(2)?,
                    column_slug: row.get(3)?,
                    column_name: row.get(4)?,
                    column_color_hex: row.get(5)?,
                    is_done_column: done_int != 0,
                    priority,
                })
            },
        )
        .optional()?;
    Ok(found)
}

fn validate_optional_metadata_scope(
    conn: &Connection,
    project_id: &str,
    category_id: &str,
    context_id: Option<&str>,
    entry_type_id: Option<&str>,
) -> Result<(), AppError> {
    if let Some(cid) = context_id {
        let ctx = get_context_by_id(conn, cid)?;
        if ctx.project_id.as_deref() != Some(project_id)
            || ctx.category_id.as_deref() != Some(category_id)
        {
            return Err(AppError::Validation(
                "Selected context does not belong to this channel".to_string(),
            ));
        }
    }

    if let Some(tid) = entry_type_id {
        let et = get_entry_type_by_id(conn, tid)?;
        if et.project_id.as_deref() != Some(project_id)
            || et.category_id.as_deref() != Some(category_id)
        {
            return Err(AppError::Validation(
                "Selected entry type does not belong to this channel".to_string(),
            ));
        }
    }

    Ok(())
}

fn build_search_tags_cache(
    parsed: &crate::domain::message_parser::ParsedEntryMetadata,
    attachments: &[StagedAttachment],
) -> String {
    let names: Vec<&str> = attachments
        .iter()
        .map(|a| a.original_file_name.as_str())
        .collect();
    build_search_tags_cache_from_names(parsed, &names)
}

fn build_search_tags_cache_from_names(
    parsed: &crate::domain::message_parser::ParsedEntryMetadata,
    attachment_names: &[&str],
) -> String {
    let mut parts: Vec<String> = Vec::new();
    for topic in &parsed.topics {
        parts.push(topic.display_tag.clone());
    }
    for link in &parsed.backlinks {
        parts.push(link.target_name.clone());
    }
    for fname in attachment_names {
        parts.push((*fname).to_string());
    }
    parts.join(" ")
}

struct BaseEntryRow {
    id: String,
    project_id: String,
    category_id: String,
    context_id: Option<String>,
    entry_type_id: Option<String>,
    body_markdown: String,
    vault_file_path: String,
    is_pinned: bool,
    pinned_at: Option<i64>,
    created_at: i64,
    updated_at: i64,
}

fn map_base_entry_row(row: &Row<'_>) -> rusqlite::Result<BaseEntryRow> {
    let pinned_int: i64 = row.get(7)?;
    Ok(BaseEntryRow {
        id: row.get(0)?,
        project_id: row.get(1)?,
        category_id: row.get(2)?,
        context_id: row.get(3)?,
        entry_type_id: row.get(4)?,
        body_markdown: row.get(5)?,
        vault_file_path: row.get(6)?,
        is_pinned: pinned_int != 0,
        pinned_at: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

fn hydrate_entry(conn: &Connection, base: BaseEntryRow) -> Result<Entry, AppError> {
    let context = match &base.context_id {
        Some(cid) => Some(get_context_by_id(conn, cid)?),
        None => None,
    };
    let entry_type = match &base.entry_type_id {
        Some(tid) => Some(get_entry_type_by_id(conn, tid)?),
        None => None,
    };
    let attachments = list_attachments_for_entry(conn, &base.id)?;
    let topics = list_topic_tags_for_entry(conn, &base.id)?;
    let outgoing_links = list_outgoing_link_names_for_entry(conn, &base.id)?;
    let linked_task = query_linked_task_for_entry(conn, &base.id)?;

    Ok(Entry {
        id: base.id,
        project_id: base.project_id,
        category_id: base.category_id,
        context_id: base.context_id,
        context,
        entry_type_id: base.entry_type_id,
        entry_type,
        body_markdown: base.body_markdown,
        vault_file_path: base.vault_file_path,
        is_pinned: base.is_pinned,
        pinned_at: base.pinned_at,
        attachments,
        topics,
        outgoing_links,
        linked_task,
        created_at: base.created_at,
        updated_at: base.updated_at,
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
    use std::path::PathBuf;

    fn sandbox_with_entry(tag: &str) -> (PathBuf, PathBuf, Connection, Entry) {
        let sandbox = env::temp_dir().join(format!("stp_entry_{tag}_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Entry Cleanup".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let channel = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "standup".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let entry = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id,
                category_id: channel.id,
                context_id: None,
                entry_type_id: None,
                body_markdown: "Shipped the deletion fix #release".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .unwrap();
        (sandbox, vault_root, conn, entry)
    }

    #[test]
    fn restores_the_entry_file_when_the_database_delete_fails() {
        let (sandbox, vault_root, mut conn, entry) = sandbox_with_entry("rollback");
        let entry_file = PathBuf::from(&entry.vault_file_path);
        assert!(entry_file.is_file());

        conn.execute_batch(
            "CREATE TEMP TRIGGER fail_entry_delete BEFORE DELETE ON entries
             BEGIN SELECT RAISE(ABORT, 'simulated database failure'); END;",
        )
        .unwrap();
        let err = delete_entry(&mut conn, &vault_root, &entry.id).unwrap_err();
        assert!(matches!(err, AppError::Database(_)), "{err}");
        assert!(get_entry_by_id(&conn, &entry.id).is_ok());
        assert!(entry_file.is_file());

        conn.execute_batch("DROP TRIGGER fail_entry_delete;")
            .unwrap();
        delete_entry(&mut conn, &vault_root, &entry.id).unwrap();
        assert!(get_entry_by_id(&conn, &entry.id).is_err());
        assert!(!entry_file.exists());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    fn assert_refused<T: std::fmt::Debug>(result: Result<T, AppError>) {
        match result {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused vault path"), "{msg}"),
            other => panic!("expected a refused vault path, got {other:?}"),
        }
    }

    /* Points the entry row at <sandbox>\Documents\diary.md, a file outside the vault */
    fn tamper_entry_file(sandbox: &Path, conn: &Connection, entry_id: &str) -> PathBuf {
        let outside_file = sandbox.join("Documents").join("diary.md");
        fs::create_dir_all(outside_file.parent().unwrap()).unwrap();
        fs::write(&outside_file, "precious").unwrap();
        conn.execute(
            "UPDATE entries SET vault_file_path = ?1 WHERE id = ?2",
            params![outside_file.to_string_lossy(), entry_id],
        )
        .unwrap();
        outside_file
    }

    #[test]
    fn refuses_to_pin_or_edit_entries_whose_file_lies_outside_the_vault() {
        let (sandbox, _vault_root, mut conn, entry) = sandbox_with_entry("edit");
        let outside_file = tamper_entry_file(&sandbox, &conn, &entry.id);
        let before = get_entry_by_id(&conn, &entry.id).unwrap();

        let edit = UpdateEntryInput {
            id: entry.id.clone(),
            context_id: None,
            entry_type_id: None,
            body_markdown: "calc.exe".to_string(),
        };
        assert_refused(set_entry_pinned(&mut conn, &entry.id, true));
        assert_refused(update_entry(&mut conn, &edit));
        assert_eq!(get_entry_by_id(&conn, &entry.id).unwrap(), before);
        assert_eq!(fs::read_to_string(&outside_file).unwrap(), "precious");
        let documents = outside_file.parent().unwrap();
        assert_eq!(fs::read_dir(documents).unwrap().count(), 1);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn deletes_tampered_entry_rows_without_touching_the_outside_file() {
        let (sandbox, vault_root, mut conn, entry) = sandbox_with_entry("tampered");
        let real_file = PathBuf::from(&entry.vault_file_path);
        let outside_file = tamper_entry_file(&sandbox, &conn, &entry.id);

        delete_entry(&mut conn, &vault_root, &entry.id).unwrap();
        assert!(get_entry_by_id(&conn, &entry.id).is_err());
        assert_eq!(fs::read_to_string(&outside_file).unwrap(), "precious");
        assert!(real_file.is_file());
        assert!(vault_root.join("projects").is_dir());
        assert!(vault_root.join("index").join("savetheplan.db").is_file());
        assert!(!crate::storage::vault_trash::vault_trash_dir(&vault_root).exists());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn refuses_new_entries_whose_folders_lie_outside_the_vault() {
        let (sandbox, _vault_root, mut conn, entry) = sandbox_with_entry("create");
        let channel_folder = get_category_by_id(&conn, &entry.category_id)
            .unwrap()
            .vault_folder_path;
        let outside = sandbox.join("Documents");
        fs::create_dir_all(&outside).unwrap();
        let source = sandbox.join("incoming").join("notes.txt");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "draft").unwrap();
        let new_entry = NewEntryInput {
            project_id: entry.project_id.clone(),
            category_id: entry.category_id.clone(),
            context_id: None,
            entry_type_id: None,
            body_markdown: "calc.exe".to_string(),
            attachment_source_paths: vec![source.to_string_lossy().to_string()],
        };

        /* A tampered channel folder refuses the entry before anything is copied or inserted */
        conn.execute(
            "UPDATE categories SET vault_folder_path = ?1 WHERE id = ?2",
            params![outside.to_string_lossy(), entry.category_id],
        )
        .unwrap();
        assert_refused(create_entry(&mut conn, &new_entry));

        /* So does a tampered project folder, which would receive the attachment copy */
        conn.execute(
            "UPDATE categories SET vault_folder_path = ?1 WHERE id = ?2",
            params![channel_folder, entry.category_id],
        )
        .unwrap();
        conn.execute(
            "UPDATE projects SET vault_folder_path = ?1 WHERE id = ?2",
            params![outside.join("project").to_string_lossy(), entry.project_id],
        )
        .unwrap();
        assert_refused(create_entry(&mut conn, &new_entry));

        assert_eq!(
            list_entries_for_category(&conn, &entry.category_id)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_entries_below_an_outward_entries_junction() {
        use crate::db::categories_repo::update_category;
        use crate::domain::models::UpdateCategoryInput;
        use crate::storage::vault_sync::make_test_junction;

        let (sandbox, _vault_root, mut conn, entry) = sandbox_with_entry("jct");
        let channel = get_category_by_id(&conn, &entry.category_id).unwrap();
        let project = get_project_by_id(&conn, &entry.project_id).unwrap();
        let attachments_dir = Path::new(&project.vault_folder_path).join("attachments");
        let entries_dir = Path::new(&channel.vault_folder_path).join("entries");
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::remove_dir_all(&entries_dir).unwrap();
        if !make_test_junction(&entries_dir, &outside) {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            drop(conn);
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }
        let source = sandbox.join("incoming").join("notes.txt");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "draft").unwrap();

        /* The entry file is checked before the attachment copy and the insert, so a retried send
        adds neither a row nor a blob */
        let new_entry = NewEntryInput {
            project_id: entry.project_id.clone(),
            category_id: entry.category_id.clone(),
            context_id: None,
            entry_type_id: None,
            body_markdown: "Retried note".to_string(),
            attachment_source_paths: vec![source.to_string_lossy().to_string()],
        };
        for _attempt in 0..2 {
            assert_refused(create_entry(&mut conn, &new_entry));
        }
        assert_eq!(fs::read_dir(&attachments_dir).unwrap().count(), 0);

        /* The existing entry refuses its rewrite before the database changes as well, while the
        channel, whose sync only creates the entries folder when it is missing, can still be
        edited without writing anything outside */
        assert_refused(set_entry_pinned(&mut conn, &entry.id, true));
        let edit = UpdateCategoryInput {
            id: channel.id.clone(),
            name: "renamed".to_string(),
            ..Default::default()
        };
        assert_eq!(update_category(&mut conn, &edit).unwrap().name, "renamed");
        let entries = list_entries_for_category(&conn, &entry.category_id).unwrap();
        assert_eq!(entries, vec![entry]);
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        let _ = fs::remove_dir(&entries_dir);
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_entry_file_aborts_the_deletion_before_the_database_changes() {
        use std::os::windows::fs::OpenOptionsExt;

        let (sandbox, vault_root, mut conn, entry) = sandbox_with_entry("locked");
        let entry_file = PathBuf::from(&entry.vault_file_path);
        let exclusive = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&entry_file)
            .unwrap();

        match delete_entry(&mut conn, &vault_root, &entry.id) {
            Err(AppError::Storage(msg)) => {
                assert!(msg.contains("in use by another program"), "{msg}");
            }
            other => panic!("expected an in use storage error, got {other:?}"),
        }
        drop(exclusive);
        assert!(get_entry_by_id(&conn, &entry.id).is_ok());
        assert!(entry_file.is_file());

        delete_entry(&mut conn, &vault_root, &entry.id).unwrap();
        assert!(get_entry_by_id(&conn, &entry.id).is_err());
        assert!(!entry_file.exists());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn rejects_cross_channel_and_global_contexts_and_entry_types_on_create_and_update() {
        use crate::db::metadata_repo::{create_context, create_entry_type};
        use crate::domain::models::{NewContextInput, NewEntryTypeInput};

        let sandbox = env::temp_dir().join(format!("stp_entry_scope_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();

        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Scope Guard".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let ch_a = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "channel a".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let ch_b = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "channel b".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let ctx_a = create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj.id.clone()),
                category_id: Some(ch_a.id.clone()),
                name: "Design".to_string(),
                symbol: "@".to_string(),
                color_preset: "indigo".to_string(),
                color_hex: "#5865F2".to_string(),
            },
        )
        .unwrap();
        let ctx_b = create_context(
            &conn,
            &NewContextInput {
                project_id: Some(proj.id.clone()),
                category_id: Some(ch_b.id.clone()),
                name: "Ops".to_string(),
                symbol: "!".to_string(),
                color_preset: "amber".to_string(),
                color_hex: "#F59E0B".to_string(),
            },
        )
        .unwrap();
        let type_a = create_entry_type(
            &conn,
            &NewEntryTypeInput {
                project_id: Some(proj.id.clone()),
                category_id: Some(ch_a.id.clone()),
                name: "Decision".to_string(),
                symbol: "*".to_string(),
                color_preset: "emerald".to_string(),
                color_hex: "#4A9E73".to_string(),
            },
        )
        .unwrap();
        let type_b = create_entry_type(
            &conn,
            &NewEntryTypeInput {
                project_id: Some(proj.id.clone()),
                category_id: Some(ch_b.id.clone()),
                name: "Note".to_string(),
                symbol: "#".to_string(),
                color_preset: "slate".to_string(),
                color_hex: "#94A3B8".to_string(),
            },
        )
        .unwrap();

        /* Global fallback IDs must be rejected on channel entry creation */
        assert!(create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: ch_a.id.clone(),
                context_id: Some("ctx_architecture".to_string()),
                entry_type_id: None,
                body_markdown: "Global context attempt".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .is_err());
        assert!(create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: ch_a.id.clone(),
                context_id: None,
                entry_type_id: Some("type_decision".to_string()),
                body_markdown: "Global type attempt".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .is_err());

        /* Cross-channel context and type must be rejected on create */
        assert!(create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: ch_a.id.clone(),
                context_id: Some(ctx_b.id.clone()),
                entry_type_id: None,
                body_markdown: "Cross-channel context attempt".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .is_err());
        assert!(create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: ch_a.id.clone(),
                context_id: Some(ctx_a.id.clone()),
                entry_type_id: Some(type_b.id.clone()),
                body_markdown: "Cross-channel type attempt".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .is_err());

        /* Same-channel metadata succeeds */
        let created = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: ch_a.id.clone(),
                context_id: Some(ctx_a.id.clone()),
                entry_type_id: Some(type_a.id.clone()),
                body_markdown: "Valid channel-scoped entry".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .unwrap();

        /* Cross-channel and global metadata must also be rejected on update */
        assert!(update_entry(
            &mut conn,
            &UpdateEntryInput {
                id: created.id.clone(),
                context_id: Some(ctx_b.id),
                entry_type_id: Some(type_a.id.clone()),
                body_markdown: "Attempt cross-channel update".to_string(),
            },
        )
        .is_err());
        assert!(update_entry(
            &mut conn,
            &UpdateEntryInput {
                id: created.id.clone(),
                context_id: Some(ctx_a.id),
                entry_type_id: Some("type_note".to_string()),
                body_markdown: "Attempt global type update".to_string(),
            },
        )
        .is_err());
        assert!(update_entry(
            &mut conn,
            &UpdateEntryInput {
                id: created.id.clone(),
                context_id: None,
                entry_type_id: Some(type_b.id),
                body_markdown: "Attempt cross-channel type update".to_string(),
            },
        )
        .is_err());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn trims_trailing_whitespace_on_create_and_update_across_sqlite_fts5_and_vault() {
        use crate::db::search_repo::search_workspace;

        let sandbox = env::temp_dir().join(format!("stp_entry_trim_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();

        let proj = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Whitespace Trim".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let channel = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: proj.id.clone(),
                name: "notes".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        /* Exact R3 acceptance example */
        let created = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id.clone(),
                category_id: channel.id.clone(),
                context_id: None,
                entry_type_id: None,
                body_markdown: "Meine idee ist es diesen satz zu ende zu bringen.   ".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .unwrap();
        assert_eq!(
            created.body_markdown,
            "Meine idee ist es diesen satz zu ende zu bringen."
        );
        let raw_sqlite_body: String = conn
            .query_row(
                "SELECT body_markdown FROM entries WHERE id = ?1",
                params![created.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            raw_sqlite_body,
            "Meine idee ist es diesen satz zu ende zu bringen."
        );
        let fts_body: String = conn
            .query_row(
                "SELECT body_markdown FROM entries_fts WHERE entry_id = ?1",
                params![created.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            fts_body,
            "Meine idee ist es diesen satz zu ende zu bringen."
        );
        let vault_md = fs::read_to_string(&created.vault_file_path).unwrap();
        assert!(vault_md.ends_with("Meine idee ist es diesen satz zu ende zu bringen.\n"));
        assert!(!vault_md.contains("bringen.   "));

        /* Update preserves leading indentation & internal newlines while trimming trailing spaces/newlines */
        let updated = update_entry(
            &mut conn,
            &UpdateEntryInput {
                id: created.id.clone(),
                context_id: None,
                entry_type_id: None,
                body_markdown: "    indented header\n\nsecond line   \n  \t ".to_string(),
            },
        )
        .unwrap();
        assert_eq!(updated.body_markdown, "    indented header\n\nsecond line");
        let hits = search_workspace(&conn, "indented", Some(&proj.id), 10).unwrap();
        assert_eq!(hits.entry_hits.len(), 1);
        let updated_vault_md = fs::read_to_string(&updated.vault_file_path).unwrap();
        assert!(updated_vault_md.ends_with("    indented header\n\nsecond line\n"));

        /* Attachment-only entry with whitespace-only body trims cleanly to empty string */
        let attachment_src = sandbox.join("incoming").join("brief.txt");
        fs::create_dir_all(attachment_src.parent().unwrap()).unwrap();
        fs::write(&attachment_src, "payload").unwrap();
        let attach_only = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: proj.id,
                category_id: channel.id,
                context_id: None,
                entry_type_id: None,
                body_markdown: "   \t\n  ".to_string(),
                attachment_source_paths: vec![attachment_src.to_string_lossy().to_string()],
            },
        )
        .unwrap();
        assert_eq!(attach_only.body_markdown, "");

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

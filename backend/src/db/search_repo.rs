// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Instant offline FTS5 search repository across channel Entries and Kanban Tasks for Ctrl K.

use crate::domain::models::{GlobalSearchHit, GlobalSearchResults, SearchHitKind};
use crate::error::AppError;
use rusqlite::{params, Connection};

pub fn build_fts5_prefix_query(raw_query: &str) -> Option<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();

    for ch in raw_query.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            current.push(ch);
        } else if !current.is_empty() {
            tokens.push(format!("\"{current}\"*"));
            current.clear();
        }
    }

    if !current.is_empty() {
        tokens.push(format!("\"{current}\"*"));
    }

    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

pub fn search_workspace(
    conn: &Connection,
    raw_query: &str,
    project_filter: Option<&str>,
    limit_per_section: usize,
) -> Result<GlobalSearchResults, AppError> {
    let trimmed_query = raw_query.trim().to_string();
    let Some(fts_expr) = build_fts5_prefix_query(&trimmed_query) else {
        return Ok(GlobalSearchResults {
            query: trimmed_query,
            entry_hits: Vec::new(),
            kanban_hits: Vec::new(),
            total_count: 0,
        });
    };

    let capped_limit = limit_per_section.clamp(1, 100) as i64;
    let entry_hits = query_entry_fts_hits(conn, &fts_expr, project_filter, capped_limit)?;
    let kanban_hits = query_kanban_fts_hits(conn, &fts_expr, project_filter, capped_limit)?;
    let total_count = entry_hits.len() + kanban_hits.len();

    Ok(GlobalSearchResults {
        query: trimmed_query,
        entry_hits,
        kanban_hits,
        total_count,
    })
}

fn query_entry_fts_hits(
    conn: &Connection,
    fts_expr: &str,
    project_filter: Option<&str>,
    limit: i64,
) -> Result<Vec<GlobalSearchHit>, AppError> {
    let mut hits = Vec::new();

    if let Some(pid) = project_filter {
        let mut stmt = conn.prepare(
            "SELECT e.id, e.project_id, p.name, e.category_id, c.name,
                    e.body_markdown,
                    snippet(entries_fts, 3, char(2), char(3), ' ... ', 18),
                    bm25(entries_fts),
                    e.created_at
             FROM entries_fts
             INNER JOIN entries e ON e.id = entries_fts.entry_id
             INNER JOIN projects p ON p.id = e.project_id
             INNER JOIN categories c ON c.id = e.category_id
             WHERE entries_fts MATCH ?1 AND e.project_id = ?2
             ORDER BY bm25(entries_fts) ASC, e.created_at DESC
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![fts_expr, pid, limit], map_entry_hit_row)?;
        for r in rows {
            hits.push(r?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT e.id, e.project_id, p.name, e.category_id, c.name,
                    e.body_markdown,
                    snippet(entries_fts, 3, char(2), char(3), ' ... ', 18),
                    bm25(entries_fts),
                    e.created_at
             FROM entries_fts
             INNER JOIN entries e ON e.id = entries_fts.entry_id
             INNER JOIN projects p ON p.id = e.project_id
             INNER JOIN categories c ON c.id = e.category_id
             WHERE entries_fts MATCH ?1 AND p.is_archived = 0
             ORDER BY bm25(entries_fts) ASC, e.created_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![fts_expr, limit], map_entry_hit_row)?;
        for r in rows {
            hits.push(r?);
        }
    }

    Ok(hits)
}

fn query_kanban_fts_hits(
    conn: &Connection,
    fts_expr: &str,
    project_filter: Option<&str>,
    limit: i64,
) -> Result<Vec<GlobalSearchHit>, AppError> {
    let mut hits = Vec::new();

    if let Some(pid) = project_filter {
        let mut stmt = conn.prepare(
            "SELECT k.id, k.project_id, p.name, k.category_id, c.name,
                    k.title,
                    snippet(kanban_tasks_fts, 4, char(2), char(3), ' ... ', 18),
                    bm25(kanban_tasks_fts),
                    k.created_at
             FROM kanban_tasks_fts
             INNER JOIN kanban_tasks k ON k.id = kanban_tasks_fts.task_id
             INNER JOIN projects p ON p.id = k.project_id
             LEFT JOIN categories c ON c.id = k.category_id
             WHERE kanban_tasks_fts MATCH ?1 AND k.project_id = ?2
             ORDER BY bm25(kanban_tasks_fts) ASC, k.created_at DESC
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![fts_expr, pid, limit], map_kanban_hit_row)?;
        for r in rows {
            hits.push(r?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT k.id, k.project_id, p.name, k.category_id, c.name,
                    k.title,
                    snippet(kanban_tasks_fts, 4, char(2), char(3), ' ... ', 18),
                    bm25(kanban_tasks_fts),
                    k.created_at
             FROM kanban_tasks_fts
             INNER JOIN kanban_tasks k ON k.id = kanban_tasks_fts.task_id
             INNER JOIN projects p ON p.id = k.project_id
             LEFT JOIN categories c ON c.id = k.category_id
             WHERE kanban_tasks_fts MATCH ?1 AND p.is_archived = 0
             ORDER BY bm25(kanban_tasks_fts) ASC, k.created_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![fts_expr, limit], map_kanban_hit_row)?;
        for r in rows {
            hits.push(r?);
        }
    }

    Ok(hits)
}

fn map_entry_hit_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GlobalSearchHit> {
    let body: String = row.get(5)?;
    let preview: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let short_preview = if preview.chars().count() > 80 {
        let head: String = preview.chars().take(80).collect();
        format!("{head}...")
    } else {
        preview
    };

    Ok(GlobalSearchHit {
        kind: SearchHitKind::Entry,
        item_id: row.get(0)?,
        project_id: row.get(1)?,
        project_name: row.get(2)?,
        category_id: Some(row.get(3)?),
        category_name: Some(row.get(4)?),
        title_or_preview: short_preview,
        snippet: row.get(6)?,
        rank_score: row.get(7)?,
        created_at: row.get(8)?,
    })
}

fn map_kanban_hit_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GlobalSearchHit> {
    Ok(GlobalSearchHit {
        kind: SearchHitKind::KanbanTask,
        item_id: row.get(0)?,
        project_id: row.get(1)?,
        project_name: row.get(2)?,
        category_id: row.get(3)?,
        category_name: row.get(4)?,
        title_or_preview: row.get(5)?,
        snippet: row.get(6)?,
        rank_score: row.get(7)?,
        created_at: row.get(8)?,
    })
}

pub fn list_recent_activity(
    conn: &Connection,
    project_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<GlobalSearchHit>, AppError> {
    let capped_limit = limit.clamp(1, 100) as i64;
    let mut items = Vec::new();

    if let Some(pid) = project_filter {
        let mut stmt = conn.prepare(
            "SELECT kind_tag, item_id, project_id, project_name, category_id, category_name,
                    raw_title, detail_text, activity_ts
             FROM (
                 SELECT 'entry' AS kind_tag,
                        e.id AS item_id,
                        e.project_id AS project_id,
                        p.name AS project_name,
                        e.category_id AS category_id,
                        c.name AS category_name,
                        e.body_markdown AS raw_title,
                        COALESCE(ctx.symbol || ' ' || ctx.name, 'Channel Entry') AS detail_text,
                        e.updated_at AS activity_ts
                 FROM entries e
                 INNER JOIN projects p ON p.id = e.project_id
                 INNER JOIN categories c ON c.id = e.category_id
                 LEFT JOIN contexts ctx ON ctx.id = e.context_id
                 WHERE e.project_id = ?1
                 UNION ALL
                 SELECT 'kanban_task' AS kind_tag,
                        k.id AS item_id,
                        k.project_id AS project_id,
                        p.name AS project_name,
                        k.category_id AS category_id,
                        c.name AS category_name,
                        k.title AS raw_title,
                        kc.name || ' Task · ' || upper(k.priority) AS detail_text,
                        k.updated_at AS activity_ts
                 FROM kanban_tasks k
                 INNER JOIN projects p ON p.id = k.project_id
                 INNER JOIN kanban_columns kc ON kc.id = k.column_id
                 LEFT JOIN categories c ON c.id = k.category_id
                 WHERE k.project_id = ?1
             )
             ORDER BY activity_ts DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pid, capped_limit], map_activity_row)?;
        for r in rows {
            items.push(r?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT kind_tag, item_id, project_id, project_name, category_id, category_name,
                    raw_title, detail_text, activity_ts
             FROM (
                 SELECT 'entry' AS kind_tag,
                        e.id AS item_id,
                        e.project_id AS project_id,
                        p.name AS project_name,
                        e.category_id AS category_id,
                        c.name AS category_name,
                        e.body_markdown AS raw_title,
                        COALESCE(ctx.symbol || ' ' || ctx.name, 'Channel Entry') AS detail_text,
                        e.updated_at AS activity_ts
                 FROM entries e
                 INNER JOIN projects p ON p.id = e.project_id
                 INNER JOIN categories c ON c.id = e.category_id
                 LEFT JOIN contexts ctx ON ctx.id = e.context_id
                 WHERE p.is_archived = 0
                 UNION ALL
                 SELECT 'kanban_task' AS kind_tag,
                        k.id AS item_id,
                        k.project_id AS project_id,
                        p.name AS project_name,
                        k.category_id AS category_id,
                        c.name AS category_name,
                        k.title AS raw_title,
                        kc.name || ' Task · ' || upper(k.priority) AS detail_text,
                        k.updated_at AS activity_ts
                 FROM kanban_tasks k
                 INNER JOIN projects p ON p.id = k.project_id
                 INNER JOIN kanban_columns kc ON kc.id = k.column_id
                 LEFT JOIN categories c ON c.id = k.category_id
                 WHERE p.is_archived = 0
             )
             ORDER BY activity_ts DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![capped_limit], map_activity_row)?;
        for r in rows {
            items.push(r?);
        }
    }

    Ok(items)
}

fn map_activity_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GlobalSearchHit> {
    let kind_str: String = row.get(0)?;
    let kind = if kind_str == "kanban_task" {
        SearchHitKind::KanbanTask
    } else {
        SearchHitKind::Entry
    };
    let raw_title: String = row.get(6)?;
    let compact: String = raw_title.split_whitespace().collect::<Vec<_>>().join(" ");
    let title_or_preview = if compact.is_empty() {
        "File Attachment Entry".to_string()
    } else if compact.chars().count() > 92 {
        let head: String = compact.chars().take(92).collect();
        format!("{head}...")
    } else {
        compact
    };

    Ok(GlobalSearchHit {
        kind,
        item_id: row.get(1)?,
        project_id: row.get(2)?,
        project_name: row.get(3)?,
        category_id: row.get(4)?,
        category_name: row.get(5)?,
        title_or_preview,
        snippet: row.get(7)?,
        rank_score: 0.0,
        created_at: row.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::categories_repo::create_category;
    use crate::db::connection::open_database;
    use crate::db::entries_repo::{
        create_entry, delete_entry, get_entry_by_id, list_pinned_entries_for_category,
        set_entry_pinned, update_entry,
    };
    use crate::db::kanban_repo::{create_kanban_task, list_kanban_tasks, move_kanban_task};
    use crate::db::links_repo::{list_incoming_backlinks_for_category, list_topics_for_project};
    use crate::db::metadata_repo::{create_context, create_entry_type, list_contexts_for_project};
    use crate::db::projects_repo::{create_project, get_project_overview_stats};
    use crate::domain::models::{
        KanbanPriority, NewCategoryInput, NewContextInput, NewEntryInput, NewEntryTypeInput,
        NewKanbanTaskInput, NewProjectInput, UpdateEntryInput,
    };
    use crate::storage::atomic_io::write_string_atomically;
    use std::env;
    use std::fs;
    use std::path::Path;
    use uuid::Uuid;

    #[test]
    fn executes_full_transactional_workspace_vault_and_fts5_roundtrip() {
        let sandbox = env::temp_dir().join(format!("stp_step2_e2e_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let db_path = vault_root.join("index").join("savetheplan.db");
        let sample_attachment = sandbox.join("incoming").join("threat_model.txt");
        write_string_atomically(
            &sample_attachment,
            "Zero cloud dependencies and local Win32 affinity protection.",
        )
        .unwrap();

        let mut conn = open_database(&db_path).unwrap();

        let project = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Save The Plan".to_string(),
                icon_bg_hex: Some("#1E1F22".to_string()),
                overview_markdown: Some("# Save The Plan Overview\nOffline workspace.".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(project.initials, "STP");
        assert!(Path::new(&project.vault_folder_path).join("project.json").exists());
        assert!(Path::new(&project.vault_folder_path).join("overview.md").exists());

        let cat_general = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: project.id.clone(),
                name: "General".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let cat_security = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: project.id.clone(),
                name: "Security Design".to_string(),
                ..Default::default()
            },
        )
        .unwrap();

        let custom_ctx = create_context(
            &conn,
            &NewContextInput {
                project_id: Some(project.id.clone()),
                category_id: Some(cat_general.id.clone()),
                name: "Hardening".to_string(),
                symbol: "@".to_string(),
                color_preset: "gold".to_string(),
                color_hex: "#D8BF6B".to_string(),
            },
        )
        .unwrap();
        let all_contexts = list_contexts_for_project(&conn, &project.id).unwrap();
        assert_eq!(all_contexts.len(), 1);

        let custom_type = create_entry_type(
            &conn,
            &NewEntryTypeInput {
                project_id: Some(project.id.clone()),
                category_id: Some(cat_general.id.clone()),
                name: "Decision".to_string(),
                symbol: "*".to_string(),
                color_preset: "emerald".to_string(),
                color_hex: "#4A9E73".to_string(),
            },
        )
        .unwrap();

        let entry_one = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: project.id.clone(),
                category_id: cat_general.id.clone(),
                context_id: Some(custom_ctx.id.clone()),
                entry_type_id: Some(custom_type.id.clone()),
                body_markdown:
                    "Finalized [[Security Design]] blueprint and [[Future Roadmap]] for #encryption #offline_vault"
                        .to_string(),
                attachment_source_paths: vec![sample_attachment.to_string_lossy().to_string()],
            },
        )
        .unwrap();

        assert!(Path::new(&entry_one.vault_file_path).exists());
        let on_disk_md = fs::read_to_string(&entry_one.vault_file_path).unwrap();
        assert!(on_disk_md.contains("Hardening"));
        assert!(on_disk_md.contains("threat_model.txt"));
        assert_eq!(entry_one.attachments.len(), 1);

        let incoming_sec = list_incoming_backlinks_for_category(&conn, &cat_security.id).unwrap();
        assert_eq!(incoming_sec.len(), 1);
        assert_eq!(
            incoming_sec[0].source_category_name.as_deref(),
            Some("General")
        );

        let cat_roadmap = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: project.id.clone(),
                name: "Future Roadmap".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let incoming_roadmap =
            list_incoming_backlinks_for_category(&conn, &cat_roadmap.id).unwrap();
        assert_eq!(incoming_roadmap.len(), 1);

        let topics = list_topics_for_project(&conn, &project.id).unwrap();
        assert_eq!(topics.len(), 2);

        let pinned = set_entry_pinned(&mut conn, &entry_one.id, true).unwrap();
        assert!(pinned.is_pinned);
        assert_eq!(
            list_pinned_entries_for_category(&conn, &cat_general.id)
                .unwrap()
                .len(),
            1
        );

        let updated_entry = update_entry(
            &mut conn,
            &UpdateEntryInput {
                id: entry_one.id.clone(),
                context_id: Some(custom_ctx.id.clone()),
                entry_type_id: Some(custom_type.id.clone()),
                body_markdown:
                    "Updated [[Security Design]] specification with BLAKE3 snapshot verification #blake3_verified"
                        .to_string(),
            },
        )
        .unwrap();
        assert_eq!(updated_entry.topics, vec!["blake3_verified".to_string()]);
        assert!(list_incoming_backlinks_for_category(&conn, &cat_roadmap.id)
            .unwrap()
            .is_empty());

        let task_a = create_kanban_task(
            &mut conn,
            &NewKanbanTaskInput {
                project_id: project.id.clone(),
                column_id: None,
                category_id: Some(cat_security.id.clone()),
                source_entry_id: Some(entry_one.id.clone()),
                context_id: Some(custom_ctx.id.clone()),
                title: "Implement BLAKE3 multi drive snapshot verifier".to_string(),
                description: Some("Verify every copied vault file hash on target drives".to_string()),
                status: Some("planned".to_string()),
                priority: Some(KanbanPriority::High),
            },
        )
        .unwrap();
        assert!(Path::new(&task_a.vault_file_path).exists());

        /* Entry now directly reflects its promoted Kanban task */
        let hydrated_entry = get_entry_by_id(&conn, &entry_one.id).unwrap();
        assert_eq!(
            hydrated_entry.linked_task.as_ref().unwrap().task_id,
            task_a.id
        );

        let task_b = create_kanban_task(
            &mut conn,
            &NewKanbanTaskInput {
                project_id: project.id.clone(),
                column_id: None,
                category_id: Some(cat_general.id.clone()),
                source_entry_id: None,
                context_id: None,
                title: "Build Discord style left project rail".to_string(),
                description: Some("Render custom icon or uppercase initials".to_string()),
                status: Some("planned".to_string()),
                priority: Some(KanbanPriority::Normal),
            },
        )
        .unwrap();

        let sec_filtered =
            list_kanban_tasks(&conn, &project.id, Some(&cat_security.id)).unwrap();
        assert_eq!(sec_filtered.len(), 1);
        assert_eq!(sec_filtered[0].id, task_a.id);

        let moved_board =
            move_kanban_task(&mut conn, &task_b.id, "in_progress", 0).unwrap();
        let moved_b = moved_board.iter().find(|t| t.id == task_b.id).unwrap();
        assert_eq!(moved_b.status, "in_progress");
        assert_eq!(moved_b.position, 0);

        let search_res = search_workspace(&conn, "[[BLAKE3]]", Some(&project.id), 20).unwrap();
        assert_eq!(search_res.entry_hits.len(), 1);
        assert_eq!(search_res.kanban_hits.len(), 1);
        assert_eq!(search_res.total_count, 2);

        let attach_search =
            search_workspace(&conn, "threat_model", Some(&project.id), 20).unwrap();
        assert_eq!(attach_search.entry_hits.len(), 1);

        let overview_stats = get_project_overview_stats(&conn, &project.id).unwrap();
        assert_eq!(overview_stats.categories_count, 3);
        assert_eq!(overview_stats.total_entries_count, 1);
        assert_eq!(overview_stats.planned_tasks_count, 1);
        assert_eq!(overview_stats.in_progress_tasks_count, 1);
        assert_eq!(overview_stats.done_tasks_count, 0);
        assert_eq!(overview_stats.pinned_entries_count, 1);
        assert_eq!(overview_stats.local_attachments_count, 1);

        let recent = list_recent_activity(&conn, Some(&project.id), 20).unwrap();
        assert_eq!(recent.len(), 3);

        let stored_blob_path = entry_one.attachments[0].stored_vault_path.clone();
        assert!(Path::new(&stored_blob_path).exists());

        delete_entry(&mut conn, &vault_root, &entry_one.id).unwrap();
        assert!(!Path::new(&entry_one.vault_file_path).exists());
        assert!(!Path::new(&stored_blob_path).exists());

        let _ = fs::remove_dir_all(&sandbox);
    }
}

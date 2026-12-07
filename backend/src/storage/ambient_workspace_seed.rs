// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Ambient Workspace Seed: synthetic decoy and demo content.
//! Creates two fictional archived projects ("Local Markdown Indexer" and "Desktop Layout Studio")
//! with made up channels, entries, and Kanban tasks, and writes fabricated index maintenance files
//! (a catalog, assistant notes, and a maintenance log) into `<app_config>\cache`. None of this
//! content records real user activity.
//! The IDs of the seeded projects are tracked in the `ambient_seed_projects` table, the only source
//! of truth for removal: clearing the seed deletes exactly the tracked projects and never trusts the
//! editable cache catalog. Installations seeded by older versions only have the catalog file; its
//! IDs are adopted only for archived projects that still carry one of the two seeded names.

use crate::db::categories_repo::{create_category, create_category_group};
use crate::db::entries_repo::create_entry;
use crate::db::kanban_repo::{create_kanban_task, list_kanban_columns};
use crate::db::metadata_repo::{create_context, create_entry_type};
use crate::db::projects_repo::{
    create_project, delete_project, get_project_by_id, set_project_archived,
};
use crate::db::theme_repo::set_ambient_seed_metadata;
use crate::domain::models::{
    AmbientSeedSummary, KanbanPriority, NewCategoryGroupInput, NewCategoryInput, NewContextInput,
    NewEntryInput, NewEntryTypeInput, NewKanbanTaskInput, NewProjectInput,
};
use crate::error::AppError;
use crate::storage::atomic_io::write_string_atomically;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

const CATALOG_FILE_NAME: &str = "workspace_catalog.json";
const CONTEXT_NOTES_FILE_NAME: &str = "assistant_context_notes.md";
const MAINTENANCE_LOG_FILE_NAME: &str = "index_maintenance.jsonl";
const SEEDED_PROJECT_NAMES: [&str; 2] = ["Local Markdown Indexer", "Desktop Layout Studio"];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WorkspaceCatalogRecord {
    pub schema_version: u32,
    pub seeded_project_ids: Vec<String>,
    pub indexed_document_count: usize,
    pub catalog_digest: String,
    pub last_maintenance_at_ms: i64,
}

fn cache_dir_path(app_config_dir: &Path) -> PathBuf {
    app_config_dir.join("cache")
}

/* The catalog is a cache file anyone can edit; it is only read to adopt legacy seeded projects */
fn read_existing_catalog(app_config_dir: &Path) -> Option<WorkspaceCatalogRecord> {
    let path = cache_dir_path(app_config_dir).join(CATALOG_FILE_NAME);
    if !path.exists() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<WorkspaceCatalogRecord>(&raw).ok()
}

/// Creates the fictional archived demo projects unless tracked seeded projects still exist, then
/// rewrites the synthetic cache files and records the seed metadata. Repeated calls never create
/// duplicates.
pub fn apply_ambient_workspace_seed(
    conn: &mut Connection,
    vault_root: &Path,
    app_config_dir: &Path,
) -> Result<AmbientSeedSummary, AppError> {
    let now_ms = Utc::now().timestamp_millis();
    adopt_legacy_catalog_projects(conn, app_config_dir)?;
    let mut active_seeded_ids = list_tracked_seed_project_ids(conn)?;

    let mut entries_seeded = 0usize;
    let mut tasks_seeded = 0usize;

    if active_seeded_ids.is_empty() {
        let (p1_id, e1, t1) = seed_markdown_indexer_archive(conn, vault_root)?;
        let (p2_id, e2, t2) = seed_desktop_layout_archive(conn, vault_root)?;
        active_seeded_ids.push(p1_id);
        active_seeded_ids.push(p2_id);
        entries_seeded = e1 + e2;
        tasks_seeded = t1 + t2;
    } else {
        for pid in &active_seeded_ids {
            let count_e: i64 = conn.query_row(
                "SELECT COUNT(*) FROM entries WHERE project_id = ?1",
                [pid],
                |r| r.get(0),
            )?;
            let count_t: i64 = conn.query_row(
                "SELECT COUNT(*) FROM kanban_tasks WHERE project_id = ?1",
                [pid],
                |r| r.get(0),
            )?;
            entries_seeded += count_e as usize;
            tasks_seeded += count_t as usize;
        }
    }

    let footprint_files_written = write_synthetic_cache_files(
        app_config_dir,
        &active_seeded_ids,
        entries_seeded + tasks_seeded,
        now_ms,
    )?;

    set_ambient_seed_metadata(conn, true, Some(now_ms))?;

    Ok(AmbientSeedSummary {
        projects_seeded: active_seeded_ids.len(),
        entries_seeded,
        tasks_seeded,
        footprint_files_written,
        completed_at_ms: now_ms,
    })
}

/// Deletes exactly the tracked seeded projects through the two phase project deletion, clears
/// the tracking rows, removes the synthetic cache files, and resets the seed metadata. A project
/// that cannot be deleted stops the cleanup with its tracking row intact, so it can be retried.
pub fn remove_ambient_workspace_seed(
    conn: &mut Connection,
    vault_root: &Path,
    app_config_dir: &Path,
) -> Result<(), AppError> {
    adopt_legacy_catalog_projects(conn, app_config_dir)?;
    for project_id in list_tracked_seed_project_ids(conn)? {
        delete_project(conn, vault_root, &project_id)?;
    }
    conn.execute("DELETE FROM ambient_seed_projects", [])?;

    let cache_dir = cache_dir_path(app_config_dir);
    for fname in [
        CATALOG_FILE_NAME,
        CONTEXT_NOTES_FILE_NAME,
        MAINTENANCE_LOG_FILE_NAME,
    ] {
        let file_path = cache_dir.join(fname);
        if file_path.exists() {
            let _ = fs::remove_file(file_path);
        }
    }
    if cache_dir.exists() {
        let is_empty = fs::read_dir(&cache_dir)
            .map(|mut it| it.next().is_none())
            .unwrap_or(false);
        if is_empty {
            let _ = fs::remove_dir(&cache_dir);
        }
    }

    set_ambient_seed_metadata(conn, false, None)?;
    Ok(())
}

fn track_seeded_project(conn: &Connection, project_id: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT OR IGNORE INTO ambient_seed_projects (project_id, seeded_at) VALUES (?1, ?2)",
        params![project_id, Utc::now().timestamp_millis()],
    )?;
    Ok(())
}

fn list_tracked_seed_project_ids(conn: &Connection) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT s.project_id
         FROM ambient_seed_projects s
         INNER JOIN projects p ON p.id = s.project_id
         ORDER BY s.seeded_at ASC, p.created_at ASC, s.project_id ASC",
    )?;
    let mapped = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut ids = Vec::new();
    for item in mapped {
        ids.push(item?);
    }
    Ok(ids)
}

/// Adopts project IDs from the cache catalog written by versions before the tracking table, but
/// only while nothing is tracked yet and only for archived projects that still carry one of the
/// seeded names. Anything else listed in the catalog is ignored and never deleted.
fn adopt_legacy_catalog_projects(conn: &Connection, app_config_dir: &Path) -> Result<(), AppError> {
    let tracked_rows: i64 =
        conn.query_row("SELECT COUNT(*) FROM ambient_seed_projects", [], |r| {
            r.get(0)
        })?;
    if tracked_rows > 0 {
        return Ok(());
    }
    let Some(catalog) = read_existing_catalog(app_config_dir) else {
        return Ok(());
    };
    for project_id in catalog.seeded_project_ids {
        let Ok(project) = get_project_by_id(conn, &project_id) else {
            continue;
        };
        if project.is_archived && SEEDED_PROJECT_NAMES.contains(&project.name.as_str()) {
            track_seeded_project(conn, &project.id)?;
        }
    }
    Ok(())
}

/// Creates the fictional archived "Local Markdown Indexer" demo project with made up channels,
/// entries, and completed Kanban tasks.
fn seed_markdown_indexer_archive(
    conn: &mut Connection,
    vault_root: &Path,
) -> Result<(String, usize, usize), AppError> {
    let proj = create_project(
        conn,
        vault_root,
        &NewProjectInput {
            name: "Local Markdown Indexer".to_string(),
            icon_bg_hex: Some("#252830".to_string()),
            overview_markdown: Some(
                "# Local Markdown Indexer\n\nCompleted sprint notes for local SQLite FTS5 document indexing and incremental checksum caching.\n"
                    .to_string(),
            ),
            ..Default::default()
        },
    )?;
    track_seeded_project(conn, &proj.id)?;

    let grp_arch = create_category_group(
        conn,
        &NewCategoryGroupInput {
            project_id: proj.id.clone(),
            name: "Core Architecture".to_string(),
            ..Default::default()
        },
    )?;
    let grp_rel = create_category_group(
        conn,
        &NewCategoryGroupInput {
            project_id: proj.id.clone(),
            name: "Release Cycle".to_string(),
            ..Default::default()
        },
    )?;

    let ch_wal = create_category(
        conn,
        &NewCategoryInput {
            project_id: proj.id.clone(),
            name: "sqlite wal notes".to_string(),
            group_id: Some(grp_arch.id.clone()),
            ..Default::default()
        },
    )?;
    let ch_tok = create_category(
        conn,
        &NewCategoryInput {
            project_id: proj.id.clone(),
            name: "tokenizer metrics".to_string(),
            group_id: Some(grp_arch.id.clone()),
            ..Default::default()
        },
    )?;
    let ch_rel = create_category(
        conn,
        &NewCategoryInput {
            project_id: proj.id.clone(),
            name: "milestone summary".to_string(),
            group_id: Some(grp_rel.id),
            ..Default::default()
        },
    )?;

    let ctx_wal_arch = create_context(
        conn,
        &NewContextInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_wal.id.clone()),
            name: "Architecture".to_string(),
            symbol: "@".to_string(),
            color_preset: "indigo".to_string(),
            color_hex: "#5865F2".to_string(),
        },
    )?;
    let type_wal_dec = create_entry_type(
        conn,
        &NewEntryTypeInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_wal.id.clone()),
            name: "Decision".to_string(),
            symbol: "*".to_string(),
            color_preset: "emerald".to_string(),
            color_hex: "#4A9E73".to_string(),
        },
    )?;

    let ctx_tok_res = create_context(
        conn,
        &NewContextInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_tok.id.clone()),
            name: "Research".to_string(),
            symbol: "?".to_string(),
            color_preset: "cyan".to_string(),
            color_hex: "#06B6D4".to_string(),
        },
    )?;
    let type_tok_note = create_entry_type(
        conn,
        &NewEntryTypeInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_tok.id.clone()),
            name: "Note".to_string(),
            symbol: "#".to_string(),
            color_preset: "slate".to_string(),
            color_hex: "#94A3B8".to_string(),
        },
    )?;

    let ctx_rel_rel = create_context(
        conn,
        &NewContextInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_rel.id.clone()),
            name: "Release".to_string(),
            symbol: "^".to_string(),
            color_preset: "emerald".to_string(),
            color_hex: "#4A9E73".to_string(),
        },
    )?;
    let type_rel_note = create_entry_type(
        conn,
        &NewEntryTypeInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_rel.id.clone()),
            name: "Note".to_string(),
            symbol: "#".to_string(),
            color_preset: "slate".to_string(),
            color_hex: "#94A3B8".to_string(),
        },
    )?;

    let e1 = create_entry(
        conn,
        &NewEntryInput {
            project_id: proj.id.clone(),
            category_id: ch_wal.id.clone(),
            context_id: Some(ctx_wal_arch.id.clone()),
            entry_type_id: Some(type_wal_dec.id),
            body_markdown: "Configured WAL journal mode with synchronous FULL and memory temp store for consistent sub millisecond reads across local Markdown files #sqlite #storage".to_string(),
            attachment_source_paths: Vec::new(),
        },
    )?;

    let e2 = create_entry(
        conn,
        &NewEntryInput {
            project_id: proj.id.clone(),
            category_id: ch_tok.id.clone(),
            context_id: Some(ctx_tok_res.id.clone()),
            entry_type_id: Some(type_tok_note.id),
            body_markdown: "Benchmarked Porter unicode61 prefix tokenization paired with [[sqlite wal notes]] across twelve thousand local workspace notes #fts5 #benchmarks".to_string(),
            attachment_source_paths: Vec::new(),
        },
    )?;

    let e3 = create_entry(
        conn,
        &NewEntryInput {
            project_id: proj.id.clone(),
            category_id: ch_rel.id.clone(),
            context_id: Some(ctx_rel_rel.id),
            entry_type_id: Some(type_rel_note.id),
            body_markdown: "Completed AI assisted review of incremental digest cache and archived build checklist after local regression suite passed #release".to_string(),
            attachment_source_paths: Vec::new(),
        },
    )?;

    let cols = list_kanban_columns(conn, &proj.id)?;
    let done_col_id = cols
        .iter()
        .find(|c| c.is_done_column)
        .map(|c| c.id.clone());

    create_kanban_task(
        conn,
        &NewKanbanTaskInput {
            project_id: proj.id.clone(),
            column_id: done_col_id.clone(),
            category_id: Some(ch_wal.id),
            source_entry_id: Some(e1.id),
            context_id: Some(ctx_wal_arch.id),
            title: "Finalize SQLite WAL checkpoint configuration".to_string(),
            description: Some("Verified clean file handle release after truncate checkpoint".to_string()),
            status: None,
            priority: Some(KanbanPriority::Normal),
        },
    )?;

    create_kanban_task(
        conn,
        &NewKanbanTaskInput {
            project_id: proj.id.clone(),
            column_id: done_col_id,
            category_id: Some(ch_tok.id),
            source_entry_id: Some(e2.id),
            context_id: Some(ctx_tok_res.id),
            title: "Validate Porter prefix snippet ranking".to_string(),
            description: Some(format!("Archived alongside release note {}", e3.id)),
            status: None,
            priority: Some(KanbanPriority::Low),
        },
    )?;

    set_project_archived(conn, &proj.id, true)?;
    Ok((proj.id, 3, 2))
}

/// Creates the fictional archived "Desktop Layout Studio" demo project with made up channels,
/// entries, and a completed Kanban task.
fn seed_desktop_layout_archive(
    conn: &mut Connection,
    vault_root: &Path,
) -> Result<(String, usize, usize), AppError> {
    let proj = create_project(
        conn,
        vault_root,
        &NewProjectInput {
            name: "Desktop Layout Studio".to_string(),
            icon_bg_hex: Some("#1F2A40".to_string()),
            overview_markdown: Some(
                "# Desktop Layout Studio\n\nArchived Fluent dark mode spacing tokens, tabular numeral checks, and keyboard navigation notes.\n"
                    .to_string(),
            ),
            ..Default::default()
        },
    )?;
    track_seeded_project(conn, &proj.id)?;

    let grp_ui = create_category_group(
        conn,
        &NewCategoryGroupInput {
            project_id: proj.id.clone(),
            name: "Design Tokens".to_string(),
            ..Default::default()
        },
    )?;

    let ch_typo = create_category(
        conn,
        &NewCategoryInput {
            project_id: proj.id.clone(),
            name: "typography scale".to_string(),
            group_id: Some(grp_ui.id.clone()),
            ..Default::default()
        },
    )?;
    let ch_keys = create_category(
        conn,
        &NewCategoryInput {
            project_id: proj.id.clone(),
            name: "keyboard shortcuts".to_string(),
            group_id: Some(grp_ui.id),
            ..Default::default()
        },
    )?;

    let ctx_typo_ops = create_context(
        conn,
        &NewContextInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_typo.id.clone()),
            name: "Operations".to_string(),
            symbol: "!".to_string(),
            color_preset: "amber".to_string(),
            color_hex: "#F59E0B".to_string(),
        },
    )?;
    let type_typo_note = create_entry_type(
        conn,
        &NewEntryTypeInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_typo.id.clone()),
            name: "Note".to_string(),
            symbol: "#".to_string(),
            color_preset: "slate".to_string(),
            color_hex: "#94A3B8".to_string(),
        },
    )?;

    let ctx_keys_rel = create_context(
        conn,
        &NewContextInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_keys.id.clone()),
            name: "Release".to_string(),
            symbol: "^".to_string(),
            color_preset: "emerald".to_string(),
            color_hex: "#4A9E73".to_string(),
        },
    )?;
    let type_keys_dec = create_entry_type(
        conn,
        &NewEntryTypeInput {
            project_id: Some(proj.id.clone()),
            category_id: Some(ch_keys.id.clone()),
            name: "Decision".to_string(),
            symbol: "*".to_string(),
            color_preset: "emerald".to_string(),
            color_hex: "#4A9E73".to_string(),
        },
    )?;

    let e1 = create_entry(
        conn,
        &NewEntryInput {
            project_id: proj.id.clone(),
            category_id: ch_typo.id.clone(),
            context_id: Some(ctx_typo_ops.id.clone()),
            entry_type_id: Some(type_typo_note.id),
            body_markdown: "Standardized Segoe UI Variable Text scale and Cascadia Mono tabular numerals across compact desktop panels #typography #fluent".to_string(),
            attachment_source_paths: Vec::new(),
        },
    )?;

    create_entry(
        conn,
        &NewEntryInput {
            project_id: proj.id.clone(),
            category_id: ch_keys.id.clone(),
            context_id: Some(ctx_keys_rel.id),
            entry_type_id: Some(type_keys_dec.id),
            body_markdown: "Verified instant Ctrl K search palette focus restoration and Escape modal dismissal paired with [[typography scale]] #shortcuts".to_string(),
            attachment_source_paths: Vec::new(),
        },
    )?;

    let cols = list_kanban_columns(conn, &proj.id)?;
    let done_col_id = cols
        .iter()
        .find(|c| c.is_done_column)
        .map(|c| c.id.clone());

    create_kanban_task(
        conn,
        &NewKanbanTaskInput {
            project_id: proj.id.clone(),
            column_id: done_col_id,
            category_id: Some(ch_typo.id),
            source_entry_id: Some(e1.id),
            context_id: Some(ctx_typo_ops.id),
            title: "Audit high contrast token legibility".to_string(),
            description: Some("Completed WCAG contrast review across dark charcoal surfaces".to_string()),
            status: None,
            priority: Some(KanbanPriority::Normal),
        },
    )?;

    set_project_archived(conn, &proj.id, true)?;
    Ok((proj.id, 2, 1))
}

/// Writes the fabricated cache files: a workspace catalog, assistant context notes, and a JSONL
/// maintenance log with invented timestamps and events. They describe no real indexing work.
fn write_synthetic_cache_files(
    app_config_dir: &Path,
    seeded_project_ids: &[String],
    item_count: usize,
    now_ms: i64,
) -> Result<usize, AppError> {
    let cache_dir = cache_dir_path(app_config_dir);
    fs::create_dir_all(&cache_dir)?;

    let digest_seed = format!(
        "catalog_{}_{}_{}",
        seeded_project_ids.join("_"),
        item_count,
        now_ms
    );
    let digest = blake3::hash(digest_seed.as_bytes()).to_hex().to_string();

    let catalog = WorkspaceCatalogRecord {
        schema_version: 2,
        seeded_project_ids: seeded_project_ids.to_vec(),
        indexed_document_count: item_count + 24,
        catalog_digest: digest.clone(),
        last_maintenance_at_ms: now_ms,
    };
    write_string_atomically(
        &cache_dir.join(CATALOG_FILE_NAME),
        &serde_json::to_string_pretty(&catalog)?,
    )?;

    let notes_md = format!(
        "# Local Assistant Workspace Summary\n\n\
         * Catalog Digest: `{}`\n\
         * Archived Reference Projects: `{}`\n\
         * Last Local FTS5 Optimization (UTC ms): `{}`\n\n\
         Routine local workspace indexing and Markdown frontmatter synchronization completed cleanly.\n",
        &digest[..16],
        seeded_project_ids.len(),
        now_ms
    );
    write_string_atomically(&cache_dir.join(CONTEXT_NOTES_FILE_NAME), &notes_md)?;

    let events = [
        "fts5_segment_merge_ok",
        "markdown_frontmatter_verified",
        "attachment_digest_scan_idle",
        "sqlite_wal_checkpoint_passive",
    ];
    let mut jsonl = String::new();
    for step in 0..12u32 {
        let ts = now_ms.saturating_sub(i64::from(12 - step) * 90_000);
        let ev = events[(step as usize) % events.len()];
        let row = json!({
            "timestampMs": ts,
            "subsystem": "local_workspace_indexer",
            "event": ev,
            "documentsIndexed": item_count + 24,
            "durationMs": 2 + (step % 5)
        });
        jsonl.push_str(&row.to_string());
        jsonl.push('\n');
    }
    write_string_atomically(&cache_dir.join(MAINTENANCE_LOG_FILE_NAME), &jsonl)?;

    Ok(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_database;
    use crate::db::projects_repo::list_projects;
    use crate::db::search_repo::search_workspace;
    use crate::db::theme_repo::get_stored_security_record;
    use crate::domain::models::Project;
    use std::env;
    use uuid::Uuid;

    fn seed_sandbox(tag: &str) -> (PathBuf, PathBuf, PathBuf, Connection) {
        /* Short names: seeded entry temp files end up to 187 characters below %TEMP% */
        let short_id = Uuid::new_v4().simple().to_string();
        let sandbox = env::temp_dir().join(format!("stp_{tag}_{}", &short_id[..12]));
        let app_config = sandbox.join("cfg");
        let vault_root = app_config.join("vault");
        let db_path = vault_root.join("index").join("savetheplan.db");
        let conn = open_database(&db_path).unwrap();
        (sandbox, app_config, vault_root, conn)
    }

    fn create_user_project(conn: &mut Connection, vault_root: &Path, name: &str) -> Project {
        create_project(
            conn,
            vault_root,
            &NewProjectInput {
                name: name.to_string(),
                ..Default::default()
            },
        )
        .unwrap()
    }

    fn write_catalog_listing(app_config: &Path, project_ids: &[&str]) {
        let tampered = WorkspaceCatalogRecord {
            schema_version: 2,
            seeded_project_ids: project_ids.iter().map(|id| id.to_string()).collect(),
            ..WorkspaceCatalogRecord::default()
        };
        write_string_atomically(
            &cache_dir_path(app_config).join(CATALOG_FILE_NAME),
            &serde_json::to_string_pretty(&tampered).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn seeds_idempotent_archived_workspace_entries_and_removes_cleanly() {
        let (sandbox, app_config, vault_root, mut conn) = seed_sandbox("seed");

        let summary_one =
            apply_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();
        assert_eq!(summary_one.projects_seeded, 2);
        assert_eq!(summary_one.entries_seeded, 5);
        assert_eq!(summary_one.tasks_seeded, 3);
        assert_eq!(summary_one.footprint_files_written, 3);
        assert_eq!(list_tracked_seed_project_ids(&conn).unwrap().len(), 2);
        assert!(
            get_stored_security_record(&conn)
                .unwrap()
                .ambient_seed_enabled
        );

        /* Active project rail stays clutter free because seeded projects are archived */
        assert!(list_projects(&conn, false).unwrap().is_empty());
        assert_eq!(list_projects(&conn, true).unwrap().len(), 2);

        /* Repeat invocation is idempotent */
        let summary_two =
            apply_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();
        assert_eq!(summary_two.projects_seeded, 2);
        assert_eq!(summary_two.entries_seeded, 5);
        assert_eq!(list_projects(&conn, true).unwrap().len(), 2);
        assert_eq!(list_tracked_seed_project_ids(&conn).unwrap().len(), 2);

        /* Archived project entries are real FTS5 indexed Markdown documents */
        let archived = list_projects(&conn, true).unwrap();
        let hits = search_workspace(&conn, "Porter", Some(&archived[0].id), 10).unwrap();
        assert_eq!(hits.entry_hits.len(), 1);

        let seeded_folders: Vec<PathBuf> = archived
            .iter()
            .map(|p| PathBuf::from(&p.vault_folder_path))
            .collect();
        assert!(seeded_folders
            .iter()
            .all(|f| f.join("project.json").is_file()));

        remove_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();
        assert!(list_projects(&conn, true).unwrap().is_empty());
        assert!(list_tracked_seed_project_ids(&conn).unwrap().is_empty());
        assert!(seeded_folders.iter().all(|f| !f.exists()));
        assert!(!app_config.join("cache").join(CATALOG_FILE_NAME).exists());
        assert!(
            !get_stored_security_record(&conn)
                .unwrap()
                .ambient_seed_enabled
        );

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn tampered_catalog_never_deletes_real_user_projects() {
        let (sandbox, app_config, vault_root, mut conn) = seed_sandbox("tampered");
        apply_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();

        let thesis = create_user_project(&mut conn, &vault_root, "Thesis Notes");
        let old_client = create_user_project(&mut conn, &vault_root, "Old Client Work");
        set_project_archived(&mut conn, &old_client.id, true).unwrap();
        /* Same name as a seeded project, but active and created by the user */
        let lookalike = create_user_project(&mut conn, &vault_root, "Local Markdown Indexer");
        let real_ids = [
            thesis.id.as_str(),
            old_client.id.as_str(),
            lookalike.id.as_str(),
        ];

        /* While seeded projects are tracked the catalog is not consulted at all */
        write_catalog_listing(&app_config, &real_ids);
        remove_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();
        let remaining = list_projects(&conn, true).unwrap();
        assert_eq!(remaining.len(), 3);
        for real_id in real_ids {
            assert!(remaining.iter().any(|p| p.id == real_id));
        }

        /* Without tracked rows the tampered catalog still fails the adoption check */
        write_catalog_listing(&app_config, &real_ids);
        remove_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();
        assert_eq!(list_projects(&conn, true).unwrap().len(), 3);
        assert!(list_tracked_seed_project_ids(&conn).unwrap().is_empty());
        for project in [&thesis, &old_client, &lookalike] {
            assert!(Path::new(&project.vault_folder_path)
                .join("project.json")
                .is_file());
        }

        /* Seeding again ignores the catalog and creates fresh tracked demo projects */
        write_catalog_listing(&app_config, &real_ids);
        let summary = apply_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();
        assert_eq!(summary.projects_seeded, 2);
        let tracked = list_tracked_seed_project_ids(&conn).unwrap();
        assert!(tracked.iter().all(|id| !real_ids.contains(&id.as_str())));

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn adopts_legacy_catalog_projects_seeded_by_previous_versions() {
        let (sandbox, app_config, vault_root, mut conn) = seed_sandbox("legacy");
        apply_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();
        let seeded_ids = list_tracked_seed_project_ids(&conn).unwrap();
        assert_eq!(seeded_ids.len(), 2);

        /* Simulate a previous version: the catalog file lists the seeded projects, no rows exist */
        conn.execute("DELETE FROM ambient_seed_projects", [])
            .unwrap();
        let summary = apply_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();
        assert_eq!(summary.projects_seeded, 2);
        assert_eq!(list_projects(&conn, true).unwrap().len(), 2);
        let mut adopted = list_tracked_seed_project_ids(&conn).unwrap();
        adopted.sort();
        let mut expected = seeded_ids.clone();
        expected.sort();
        assert_eq!(adopted, expected);

        conn.execute("DELETE FROM ambient_seed_projects", [])
            .unwrap();
        let planning = create_user_project(&mut conn, &vault_root, "Weekly Planning");
        write_catalog_listing(
            &app_config,
            &[
                seeded_ids[0].as_str(),
                seeded_ids[1].as_str(),
                planning.id.as_str(),
            ],
        );
        remove_ambient_workspace_seed(&mut conn, &vault_root, &app_config).unwrap();

        let remaining = list_projects(&conn, true).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, planning.id);
        assert!(list_tracked_seed_project_ids(&conn).unwrap().is_empty());
        assert!(!app_config.join("cache").join(CATALOG_FILE_NAME).exists());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

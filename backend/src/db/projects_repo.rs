// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository for Local Projects, custom icons, overview Markdown, and ordering.

use crate::db::connection::seed_default_kanban_columns_for_project;
use crate::db::kanban_repo::list_kanban_columns;
use crate::db::theme_repo::get_theme_preset_by_id;
use crate::domain::initials::generate_project_initials;
use crate::domain::models::{
    validate_hex_color, validate_non_empty_trimmed, CornerStyle, GradientMode, NewProjectInput,
    Project, ProjectOverviewStats, UpdateProjectInput, UpdateProjectThemeInput,
};
use crate::error::AppError;
use crate::storage::attachment_store::{
    delete_attachment_blob_if_exists, store_project_icon_image,
};
use crate::storage::path_safety::vault_root_of_index;
use crate::storage::vault_layout::{build_windows_safe_slug, project_vault_dir};
use crate::storage::vault_sync::{
    ensure_write_targets_inside, kanban_columns_write_targets, project_write_targets,
    remove_project_from_vault, sync_kanban_columns_to_vault, sync_project_to_vault,
};
use crate::storage::vault_trash::rollback_staged_removal;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const DEFAULT_PROJECT_BG_HEX: &str = "#313338";

fn normalize_optional_preset_id(
    conn: &Connection,
    raw: Option<&str>,
) -> Result<Option<String>, AppError> {
    let Some(val) = raw else {
        return Ok(None);
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let preset = get_theme_preset_by_id(conn, trimmed)?;
    Ok(Some(preset.id))
}

fn normalize_optional_hex_color(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(val) = raw else {
        return Ok(None);
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    Ok(Some(validate_hex_color(trimmed)?))
}

fn resolve_project_initials(name: &str, custom_initials: Option<&str>) -> String {
    if let Some(custom) = custom_initials {
        let cleaned: String = custom
            .trim()
            .chars()
            .filter(|c| !c.is_whitespace())
            /* Upper case first, then cut: 'ß' becomes "SS", and four letters could otherwise
            grow past the four the schema allows, the way the frontend preview counts them */
            .flat_map(char::to_uppercase)
            .take(4)
            .collect();
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    generate_project_initials(name)
}

pub fn create_project(
    conn: &mut Connection,
    vault_root: &Path,
    input: &NewProjectInput,
) -> Result<Project, AppError> {
    let name = validate_non_empty_trimmed(&input.name, "Project name")?;
    let icon_bg_hex = match &input.icon_bg_hex {
        Some(hex) => validate_hex_color(hex)?,
        None => DEFAULT_PROJECT_BG_HEX.to_string(),
    };
    let initials = resolve_project_initials(&name, input.initials.as_deref());
    let theme_preset_id = normalize_optional_preset_id(conn, input.theme_preset_id.as_deref())?;
    let theme_accent_hex = normalize_optional_hex_color(input.theme_accent_hex.as_deref())?;
    let theme_corner_style = input.theme_corner_style.map(CornerStyle::as_str);
    let theme_gradient_mode = input.theme_gradient_mode.map(GradientMode::as_str);

    let slug = allocate_unique_project_slug(conn, vault_root, &name)?;
    let folder_buf = project_vault_dir(vault_root, &slug);
    let vault_folder_path = folder_buf.to_string_lossy().to_string();
    /* Everything the project and column syncs write after the commit is checked before the icon
    copy and the insert, so a junction planted under the new folder name, or at a file or the
    kanban folder of a leftover folder of that name, refuses the project before anything is
    written */
    ensure_write_targets_inside(vault_root, &project_write_targets(&folder_buf))?;
    ensure_write_targets_inside(vault_root, &kanban_columns_write_targets(&folder_buf))?;

    let icon_image_path = match &input.icon_image_source_path {
        Some(src) if !src.trim().is_empty() => {
            let stored = store_project_icon_image(vault_root, &folder_buf, Path::new(src.trim()))?;
            Some(stored.to_string_lossy().to_string())
        }
        _ => None,
    };

    let overview_markdown = input.overview_markdown.clone().unwrap_or_default();
    let now_ms = Utc::now().timestamp_millis();
    let id = format!("proj_{}", Uuid::new_v4().simple());

    let tx = conn.transaction()?;
    let sort_order: i64 = tx.query_row(
        "SELECT CASE WHEN COUNT(*) = 0 THEN 0 ELSE MAX(sort_order) + 1 END FROM projects",
        [],
        |row| row.get(0),
    )?;

    tx.execute(
        "INSERT INTO projects (
            id, name, slug, initials, icon_image_path, icon_bg_hex,
            theme_preset_id, theme_accent_hex, theme_corner_style, theme_gradient_mode,
            overview_markdown, vault_folder_path, sort_order, is_archived, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 0, ?14, ?15)",
        params![
            id,
            name,
            slug,
            initials,
            icon_image_path,
            icon_bg_hex,
            theme_preset_id,
            theme_accent_hex,
            theme_corner_style,
            theme_gradient_mode,
            overview_markdown,
            vault_folder_path,
            sort_order,
            now_ms,
            now_ms,
        ],
    )?;
    seed_default_kanban_columns_for_project(&tx, &id, now_ms)?;
    tx.commit()?;

    let created = get_project_by_id(conn, &id)?;
    let seeded_cols = list_kanban_columns(conn, &id)?;
    sync_project_to_vault(vault_root, &created)?;
    sync_kanban_columns_to_vault(vault_root, &folder_buf, &seeded_cols)?;
    Ok(created)
}

pub fn get_project_by_id(conn: &Connection, project_id: &str) -> Result<Project, AppError> {
    conn.query_row(
        "SELECT id, name, slug, initials, icon_image_path, icon_bg_hex,
                theme_preset_id, theme_accent_hex, theme_corner_style, theme_gradient_mode,
                overview_markdown, vault_folder_path, sort_order, is_archived, created_at, updated_at
         FROM projects
         WHERE id = ?1",
        params![project_id],
        map_project_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Project not found: {project_id}")))
}

pub fn list_projects(conn: &Connection, include_archived: bool) -> Result<Vec<Project>, AppError> {
    let sql = if include_archived {
        "SELECT id, name, slug, initials, icon_image_path, icon_bg_hex,
                theme_preset_id, theme_accent_hex, theme_corner_style, theme_gradient_mode,
                overview_markdown, vault_folder_path, sort_order, is_archived, created_at, updated_at
         FROM projects
         ORDER BY is_archived ASC, sort_order ASC, created_at ASC"
    } else {
        "SELECT id, name, slug, initials, icon_image_path, icon_bg_hex,
                theme_preset_id, theme_accent_hex, theme_corner_style, theme_gradient_mode,
                overview_markdown, vault_folder_path, sort_order, is_archived, created_at, updated_at
         FROM projects
         WHERE is_archived = 0
         ORDER BY sort_order ASC, created_at ASC"
    };

    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], map_project_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn update_project(
    conn: &mut Connection,
    vault_root: &Path,
    input: &UpdateProjectInput,
) -> Result<Project, AppError> {
    let existing = get_project_by_id(conn, &input.id)?;
    let name = validate_non_empty_trimmed(&input.name, "Project name")?;
    let icon_bg_hex = validate_hex_color(&input.icon_bg_hex)?;
    let initials = resolve_project_initials(&name, input.initials.as_deref());

    let (theme_preset_id, theme_accent_hex, theme_corner_style, theme_gradient_mode) =
        if input.update_theme_fields {
            (
                normalize_optional_preset_id(conn, input.theme_preset_id.as_deref())?,
                normalize_optional_hex_color(input.theme_accent_hex.as_deref())?,
                input.theme_corner_style,
                input.theme_gradient_mode,
            )
        } else {
            (
                existing.theme_preset_id.clone(),
                existing.theme_accent_hex.clone(),
                existing.theme_corner_style,
                existing.theme_gradient_mode,
            )
        };

    /* The project files are rewritten after the update, so a stored folder outside the vault, or
    a link at one of those files, refuses the change before anything is written or committed */
    let project_dir = PathBuf::from(&existing.vault_folder_path);
    ensure_write_targets_inside(vault_root, &project_write_targets(&project_dir))?;
    let icon_image_path = if input.clear_custom_icon {
        None
    } else if let Some(src) = &input.icon_image_source_path {
        if !src.trim().is_empty() {
            let stored = store_project_icon_image(vault_root, &project_dir, Path::new(src.trim()))?;
            Some(stored.to_string_lossy().to_string())
        } else {
            existing.icon_image_path.clone()
        }
    } else {
        existing.icon_image_path.clone()
    };

    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE projects
         SET name = ?1,
             initials = ?2,
             icon_image_path = ?3,
             icon_bg_hex = ?4,
             theme_preset_id = ?5,
             theme_accent_hex = ?6,
             theme_corner_style = ?7,
             theme_gradient_mode = ?8,
             overview_markdown = ?9,
             sort_order = ?10,
             is_archived = ?11,
             updated_at = ?12
         WHERE id = ?13",
        params![
            name,
            initials,
            icon_image_path,
            icon_bg_hex,
            theme_preset_id,
            theme_accent_hex,
            theme_corner_style.map(CornerStyle::as_str),
            theme_gradient_mode.map(GradientMode::as_str),
            input.overview_markdown,
            input.sort_order,
            i64::from(input.is_archived),
            now_ms,
            input.id,
        ],
    )?;

    /* Best effort removal of the cleared icon once the database no longer references it */
    if input.clear_custom_icon {
        if let Some(old_icon) = &existing.icon_image_path {
            let _ = delete_attachment_blob_if_exists(vault_root, Path::new(old_icon));
        }
    }

    let updated = get_project_by_id(conn, &input.id)?;
    sync_project_to_vault(vault_root, &updated)?;
    Ok(updated)
}

pub fn update_project_theme(
    conn: &mut Connection,
    vault_root: &Path,
    input: &UpdateProjectThemeInput,
) -> Result<Project, AppError> {
    let existing = get_project_by_id(conn, &input.project_id)?;
    let theme_preset_id = normalize_optional_preset_id(conn, input.theme_preset_id.as_deref())?;
    let theme_accent_hex = normalize_optional_hex_color(input.theme_accent_hex.as_deref())?;

    let project_dir = PathBuf::from(&existing.vault_folder_path);
    ensure_write_targets_inside(vault_root, &project_write_targets(&project_dir))?;

    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE projects
         SET theme_preset_id = ?1,
             theme_accent_hex = ?2,
             theme_corner_style = ?3,
             theme_gradient_mode = ?4,
             updated_at = ?5
         WHERE id = ?6",
        params![
            theme_preset_id,
            theme_accent_hex,
            input.theme_corner_style.map(CornerStyle::as_str),
            input.theme_gradient_mode.map(GradientMode::as_str),
            now_ms,
            existing.id,
        ],
    )?;

    let updated = get_project_by_id(conn, &existing.id)?;
    sync_project_to_vault(vault_root, &updated)?;
    Ok(updated)
}

pub fn update_project_overview(
    conn: &mut Connection,
    project_id: &str,
    overview_markdown: &str,
) -> Result<Project, AppError> {
    let existing = get_project_by_id(conn, project_id)?;
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&existing.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &project_write_targets(project_dir))?;
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE projects SET overview_markdown = ?1, updated_at = ?2 WHERE id = ?3",
        params![overview_markdown, now_ms, project_id],
    )?;

    let updated = get_project_by_id(conn, project_id)?;
    sync_project_to_vault(&vault_root, &updated)?;
    Ok(updated)
}

pub fn set_project_archived(
    conn: &mut Connection,
    project_id: &str,
    is_archived: bool,
) -> Result<Project, AppError> {
    let existing = get_project_by_id(conn, project_id)?;
    let vault_root = vault_root_of_index(conn)?;
    let project_dir = Path::new(&existing.vault_folder_path);
    ensure_write_targets_inside(&vault_root, &project_write_targets(project_dir))?;
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE projects SET is_archived = ?1, updated_at = ?2 WHERE id = ?3",
        params![i64::from(is_archived), now_ms, project_id],
    )?;

    let updated = get_project_by_id(conn, project_id)?;
    sync_project_to_vault(&vault_root, &updated)?;
    Ok(updated)
}

pub fn reorder_projects(conn: &mut Connection, ordered_ids: &[String]) -> Result<(), AppError> {
    let now_ms = Utc::now().timestamp_millis();
    let tx = conn.transaction()?;
    for (idx, project_id) in ordered_ids.iter().enumerate() {
        tx.execute(
            "UPDATE projects SET sort_order = ?1, updated_at = ?2 WHERE id = ?3",
            params![idx as i64, now_ms, project_id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Deletes a project in two phases: its vault folder is staged in the vault trash first, then
/// the database row is deleted (foreign keys cascade to all children). A failed database delete
/// moves the folder back; a successful one purges it. A stored folder outside
/// `<vault>\projects` is never touched; only the rows are deleted.
pub fn delete_project(
    conn: &mut Connection,
    vault_root: &Path,
    project_id: &str,
) -> Result<(), AppError> {
    let existing = get_project_by_id(conn, project_id)?;
    let staged = remove_project_from_vault(vault_root, Path::new(&existing.vault_folder_path))?;
    if let Err(err) = conn.execute("DELETE FROM projects WHERE id = ?1", params![project_id]) {
        return Err(rollback_staged_removal(staged, err.into()));
    }
    if let Some(staged) = staged {
        staged.purge();
    }
    Ok(())
}

pub fn get_project_overview_stats(
    conn: &Connection,
    project_id: &str,
) -> Result<ProjectOverviewStats, AppError> {
    let _existing = get_project_by_id(conn, project_id)?;
    let first_open_col_id: Option<String> = conn
        .query_row(
            "SELECT id FROM kanban_columns
             WHERE project_id = ?1 AND is_done_column = 0
             ORDER BY position ASC, created_at ASC
             LIMIT 1",
            params![project_id],
            |r| r.get(0),
        )
        .optional()?;

    conn.query_row(
        "SELECT
            (SELECT COUNT(*) FROM categories WHERE project_id = ?1 AND is_archived = 0),
            (SELECT COUNT(*) FROM entries WHERE project_id = ?1),
            (SELECT COUNT(*)
             FROM kanban_tasks k
             INNER JOIN kanban_columns kc ON kc.id = k.column_id
             WHERE k.project_id = ?1 AND kc.is_done_column = 0 AND (?2 IS NOT NULL AND kc.id = ?2)),
            (SELECT COUNT(*)
             FROM kanban_tasks k
             INNER JOIN kanban_columns kc ON kc.id = k.column_id
             WHERE k.project_id = ?1 AND kc.is_done_column = 0 AND (?2 IS NULL OR kc.id != ?2)),
            (SELECT COUNT(*)
             FROM kanban_tasks k
             INNER JOIN kanban_columns kc ON kc.id = k.column_id
             WHERE k.project_id = ?1 AND kc.is_done_column = 1),
            (SELECT COUNT(*) FROM entries WHERE project_id = ?1 AND is_pinned = 1),
            (SELECT COUNT(*) FROM entry_attachments WHERE project_id = ?1)",
        params![project_id, first_open_col_id],
        |row| {
            Ok(ProjectOverviewStats {
                project_id: project_id.to_string(),
                categories_count: row.get(0)?,
                total_entries_count: row.get(1)?,
                planned_tasks_count: row.get(2)?,
                in_progress_tasks_count: row.get(3)?,
                done_tasks_count: row.get(4)?,
                pinned_entries_count: row.get(5)?,
                local_attachments_count: row.get(6)?,
            })
        },
    )
    .map_err(AppError::from)
}

/// Picks a slug that neither a project row nor anything on disk below `<vault>\projects` uses
/// yet. A folder whose row is gone (an index that was lost, reset or restored from an older copy)
/// still holds that project's files: reusing its name would overwrite its project.json,
/// overview.md and kanban columns, so such a name counts as taken and the next suffix is tried.
fn allocate_unique_project_slug(
    conn: &Connection,
    vault_root: &Path,
    name: &str,
) -> Result<String, AppError> {
    let base = build_windows_safe_slug(name);
    let mut candidate = base.clone();
    let mut suffix: u32 = 2;

    loop {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE slug = ?1",
            params![candidate],
            |r| r.get(0),
        )?;
        if count == 0 && !project_folder_name_taken_on_disk(vault_root, &candidate)? {
            return Ok(candidate);
        }
        if suffix > MAX_PROJECT_SLUG_SUFFIX {
            return Err(AppError::Validation(format!(
                "No free project folder name could be found for {name}. Please choose another project name"
            )));
        }
        candidate = format!("{base}_{suffix}");
        suffix += 1;
    }
}

const MAX_PROJECT_SLUG_SUFFIX: u32 = 10_000;

/* symlink_metadata: a file, folder, junction or link of that name all count as taken, and a
link is never followed. NTFS compares names without case, which the lowercase slugs match */
fn project_folder_name_taken_on_disk(vault_root: &Path, slug: &str) -> Result<bool, AppError> {
    let candidate = project_vault_dir(vault_root, slug);
    match fs::symlink_metadata(&candidate) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(AppError::Storage(format!(
            "Could not check whether the project folder {} already exists: {err}",
            candidate.display()
        ))),
    }
}

fn map_project_row(row: &Row<'_>) -> rusqlite::Result<Project> {
    let corner_raw: Option<String> = row.get(8)?;
    let grad_raw: Option<String> = row.get(9)?;
    let archived_int: i64 = row.get(13)?;

    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        slug: row.get(2)?,
        initials: row.get(3)?,
        icon_image_path: row.get(4)?,
        icon_bg_hex: row.get(5)?,
        theme_preset_id: row.get(6)?,
        theme_accent_hex: row.get(7)?,
        theme_corner_style: corner_raw
            .as_deref()
            .and_then(|s| CornerStyle::from_str_checked(s).ok()),
        theme_gradient_mode: grad_raw
            .as_deref()
            .and_then(|s| GradientMode::from_str_checked(s).ok()),
        overview_markdown: row.get(10)?,
        vault_folder_path: row.get(11)?,
        sort_order: row.get(12)?,
        is_archived: archived_int != 0,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_database;
    use crate::storage::vault_trash::vault_trash_dir;
    use std::env;
    use std::fs;

    #[test]
    fn custom_initials_stay_within_four_characters_after_upper_casing() {
        assert_eq!(resolve_project_initials("x", Some("ma\u{df}\u{df}")), "MASS");
        assert_eq!(resolve_project_initials("x", Some(" a b ")), "AB");
        assert!(resolve_project_initials("x", Some("\u{df}\u{df}\u{df}")).chars().count() <= 4);
    }

    fn sandbox_with_project(tag: &str) -> (PathBuf, PathBuf, Connection, Project) {
        let sandbox = env::temp_dir().join(format!("stp_proj_{tag}_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let project = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Deletion Target".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        (sandbox, vault_root, conn, project)
    }

    fn trash_entry_count(vault_root: &Path) -> usize {
        fs::read_dir(vault_trash_dir(vault_root))
            .map(|it| it.count())
            .unwrap_or(0)
    }

    #[test]
    fn deletes_project_folder_only_after_the_database_commit() {
        let (sandbox, vault_root, mut conn, project) = sandbox_with_project("two_phase");
        let folder = PathBuf::from(&project.vault_folder_path);
        assert!(folder.join("project.json").is_file());

        conn.execute_batch(
            "CREATE TEMP TRIGGER fail_project_delete BEFORE DELETE ON projects
             BEGIN SELECT RAISE(ABORT, 'simulated database failure'); END;",
        )
        .unwrap();
        let err = delete_project(&mut conn, &vault_root, &project.id).unwrap_err();
        assert!(matches!(err, AppError::Database(_)), "{err}");
        assert!(get_project_by_id(&conn, &project.id).is_ok());
        assert!(folder.join("project.json").is_file());
        assert!(folder.join("overview.md").is_file());
        assert_eq!(trash_entry_count(&vault_root), 0);

        conn.execute_batch("DROP TRIGGER fail_project_delete;")
            .unwrap();
        delete_project(&mut conn, &vault_root, &project.id).unwrap();
        assert!(get_project_by_id(&conn, &project.id).is_err());
        assert!(list_kanban_columns(&conn, &project.id).unwrap().is_empty());
        assert!(!folder.exists());
        assert_eq!(trash_entry_count(&vault_root), 0);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn deletes_tampered_project_rows_but_never_folders_outside_the_vault() {
        let (sandbox, vault_root, mut conn, project) = sandbox_with_project("tampered");
        let outside = sandbox.join("Documents");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("thesis.md"), "precious").unwrap();

        for tampered in [
            outside.clone(),
            vault_root.clone(),
            vault_root.join("projects"),
        ] {
            let doomed = create_project(
                &mut conn,
                &vault_root,
                &NewProjectInput {
                    name: "Tampered Copy".to_string(),
                    ..Default::default()
                },
            )
            .unwrap();
            conn.execute(
                "UPDATE projects SET vault_folder_path = ?1 WHERE id = ?2",
                params![tampered.to_string_lossy(), doomed.id],
            )
            .unwrap();
            delete_project(&mut conn, &vault_root, &doomed.id).unwrap();
            assert!(get_project_by_id(&conn, &doomed.id).is_err());
            /* Nothing on disk is touched, not even the folder the row used to name */
            assert!(Path::new(&doomed.vault_folder_path)
                .join("project.json")
                .is_file());
        }
        assert_eq!(
            fs::read_to_string(outside.join("thesis.md")).unwrap(),
            "precious"
        );
        assert!(vault_root.join("projects").is_dir());
        assert!(vault_root.join("index").join("savetheplan.db").is_file());
        assert!(Path::new(&project.vault_folder_path)
            .join("project.json")
            .is_file());
        assert!(get_project_by_id(&conn, &project.id).is_ok());
        assert_eq!(trash_entry_count(&vault_root), 0);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn refuses_project_updates_whose_folder_lies_outside_the_vault() {
        let (sandbox, vault_root, mut conn, project) = sandbox_with_project("upd");
        let outside = sandbox.join("Documents");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("overview.md"), "precious").unwrap();
        let source_icon = sandbox.join("incoming").join("logo.png");
        fs::create_dir_all(source_icon.parent().unwrap()).unwrap();
        fs::write(&source_icon, b"not really a png").unwrap();
        conn.execute(
            "UPDATE projects SET vault_folder_path = ?1 WHERE id = ?2",
            params![outside.to_string_lossy(), project.id],
        )
        .unwrap();

        let input = UpdateProjectInput {
            id: project.id.clone(),
            name: "Renamed Target".to_string(),
            icon_image_source_path: Some(source_icon.to_string_lossy().to_string()),
            icon_bg_hex: project.icon_bg_hex.clone(),
            overview_markdown: "# Overwritten".to_string(),
            ..Default::default()
        };
        for result in [
            update_project(&mut conn, &vault_root, &input),
            update_project_overview(&mut conn, &project.id, "# Overwritten"),
            set_project_archived(&mut conn, &project.id, true),
        ] {
            match result {
                Err(AppError::Validation(msg)) => assert!(msg.contains("Refused"), "{msg}"),
                other => panic!("expected a refused vault path, got {other:?}"),
            }
        }

        let unchanged = get_project_by_id(&conn, &project.id).unwrap();
        assert_eq!(unchanged.name, project.name);
        assert_eq!(unchanged.overview_markdown, project.overview_markdown);
        assert!(!unchanged.is_archived);
        assert!(unchanged.icon_image_path.is_none());
        assert_eq!(unchanged.updated_at, project.updated_at);
        assert_eq!(
            fs::read_to_string(outside.join("overview.md")).unwrap(),
            "precious"
        );
        assert!(!outside.join("project.json").exists());
        assert!(!outside.join("assets").exists());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn clearing_a_custom_icon_only_deletes_icons_inside_the_vault() {
        let (sandbox, vault_root, mut conn, project) = sandbox_with_project("icon");
        let source_icon = sandbox.join("incoming").join("logo.png");
        fs::create_dir_all(source_icon.parent().unwrap()).unwrap();
        fs::write(&source_icon, b"not really a png").unwrap();

        let mut input = UpdateProjectInput {
            id: project.id.clone(),
            name: project.name.clone(),
            icon_image_source_path: Some(source_icon.to_string_lossy().to_string()),
            icon_bg_hex: project.icon_bg_hex.clone(),
            ..Default::default()
        };
        let with_icon = update_project(&mut conn, &vault_root, &input).unwrap();
        let stored_icon = PathBuf::from(with_icon.icon_image_path.clone().unwrap());
        assert!(stored_icon.is_file());

        input.icon_image_source_path = None;
        input.clear_custom_icon = true;
        let cleared = update_project(&mut conn, &vault_root, &input).unwrap();
        assert!(cleared.icon_image_path.is_none());
        assert!(!stored_icon.exists());

        /* A tampered icon path outside the vault is left alone while the icon is still cleared */
        conn.execute(
            "UPDATE projects SET icon_image_path = ?1 WHERE id = ?2",
            params![source_icon.to_string_lossy(), project.id],
        )
        .unwrap();
        let cleared_again = update_project(&mut conn, &vault_root, &input).unwrap();
        assert!(cleared_again.icon_image_path.is_none());
        assert!(source_icon.is_file());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_project_writes_through_outward_junctions_before_the_database_changes() {
        use crate::storage::vault_sync::make_test_junction;

        let (sandbox, vault_root, mut conn, project) = sandbox_with_project("jct");
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let project_dir = Path::new(&project.vault_folder_path);
        let overview = project_dir.join("overview.md");
        fs::remove_file(&overview).unwrap();
        let leftover_kanban = vault_root.join("projects").join("leftover").join("kanban");
        fs::create_dir_all(leftover_kanban.parent().unwrap()).unwrap();
        let made_links = [&overview, &leftover_kanban]
            .iter()
            .all(|link| make_test_junction(link, &outside));
        if !made_links {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            drop(conn);
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }
        let source_icon = sandbox.join("incoming").join("logo.png");
        fs::create_dir_all(source_icon.parent().unwrap()).unwrap();
        fs::write(&source_icon, b"not really a png").unwrap();
        let assert_refused = |result: Result<Project, AppError>| match result {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused vault path"), "{msg}"),
            other => panic!("expected a refused vault path, got {other:?}"),
        };

        /* overview.md now resolves outside, so every project edit is refused before the icon
        copy or the update rather than after the commit */
        let input = UpdateProjectInput {
            id: project.id.clone(),
            name: "Renamed Target".to_string(),
            icon_image_source_path: Some(source_icon.to_string_lossy().to_string()),
            icon_bg_hex: project.icon_bg_hex.clone(),
            overview_markdown: "# Changed".to_string(),
            ..Default::default()
        };
        assert_refused(update_project(&mut conn, &vault_root, &input));
        assert_refused(update_project_overview(&mut conn, &project.id, "# Changed"));
        assert_refused(set_project_archived(&mut conn, &project.id, true));
        assert_eq!(get_project_by_id(&conn, &project.id).unwrap(), project);
        assert_eq!(fs::read_dir(project_dir.join("assets")).unwrap().count(), 0);

        /* A leftover folder of the new name (here one whose kanban folder links outside) is
        never reused: the new project gets the next free folder name and nothing is written
        into the leftover folder or through its link */
        let leftover = NewProjectInput {
            name: "Leftover".to_string(),
            ..Default::default()
        };
        let created = create_project(&mut conn, &vault_root, &leftover).unwrap();
        assert_eq!(created.slug, "leftover_2");
        assert_eq!(list_projects(&conn, true).unwrap().len(), 2);
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        let _ = fs::remove_dir(&overview);
        let _ = fs::remove_dir(&leftover_kanban);
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn keeps_project_edits_working_beside_linked_subfolders() {
        use crate::storage::vault_sync::make_test_junction;

        let (sandbox, vault_root, mut conn, project) = sandbox_with_project("sub");
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let project_dir = Path::new(&project.vault_folder_path);
        let links = ["assets", "attachments", "kanban", "categories"].map(|n| project_dir.join(n));
        for link in &links {
            fs::remove_dir_all(link).unwrap();
        }
        if !links.iter().all(|link| make_test_junction(link, &outside)) {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            drop(conn);
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }
        let source_icon = sandbox.join("incoming").join("logo.png");
        fs::create_dir_all(source_icon.parent().unwrap()).unwrap();
        fs::write(&source_icon, b"not really a png").unwrap();
        let mut input = UpdateProjectInput {
            id: project.id.clone(),
            name: "Renamed Target".to_string(),
            icon_image_source_path: Some(source_icon.to_string_lossy().to_string()),
            icon_bg_hex: project.icon_bg_hex.clone(),
            overview_markdown: "# Changed".to_string(),
            ..Default::default()
        };

        /* The icon would be copied into the linked assets folder, and that copy checks its own
        path before the update */
        match update_project(&mut conn, &vault_root, &input) {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused vault path"), "{msg}"),
            other => panic!("expected a refused vault path, got {other:?}"),
        }
        assert_eq!(get_project_by_id(&conn, &project.id).unwrap(), project);

        /* The project sync writes nothing below its subfolders, so links there, such as a user's
        own redirect to another drive, refuse neither a rename nor an overview edit nor archiving */
        input.icon_image_source_path = None;
        let renamed = update_project(&mut conn, &vault_root, &input).unwrap();
        assert_eq!(renamed.name, "Renamed Target");
        update_project_overview(&mut conn, &project.id, "# Changed again").unwrap();
        let archived = set_project_archived(&mut conn, &project.id, true).unwrap();
        assert!(archived.is_archived);
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

        for link in &links {
            let _ = fs::remove_dir(link);
        }
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn persists_and_resets_per_project_theme_and_custom_initials() {
        let sandbox = env::temp_dir().join(format!("stp_proj_theme_{}", Uuid::new_v4()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();

        let created = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Nebula Server".to_string(),
                initials: Some("nblx".to_string()),
                icon_bg_hex: Some("#8B5CF6".to_string()),
                theme_preset_id: Some("tokyo_storm".to_string()),
                theme_accent_hex: Some("#f43f5e".to_string()),
                theme_corner_style: Some(CornerStyle::Round),
                theme_gradient_mode: Some(GradientMode::Rich),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(created.initials, "NBLX");
        assert_eq!(created.theme_preset_id.as_deref(), Some("tokyo_storm"));
        assert_eq!(created.theme_accent_hex.as_deref(), Some("#F43F5E"));
        assert_eq!(created.theme_corner_style, Some(CornerStyle::Round));
        assert_eq!(created.theme_gradient_mode, Some(GradientMode::Rich));

        /* Invalid theme preset id is rejected */
        let bad_theme = update_project_theme(
            &mut conn,
            &vault_root,
            &UpdateProjectThemeInput {
                project_id: created.id.clone(),
                theme_preset_id: Some("non_existent_preset".to_string()),
                theme_accent_hex: None,
                theme_corner_style: None,
                theme_gradient_mode: None,
            },
        );
        assert!(bad_theme.is_err());

        /* Resetting per-project theme fields returns project to global inheritance */
        let reset = update_project_theme(
            &mut conn,
            &vault_root,
            &UpdateProjectThemeInput {
                project_id: created.id.clone(),
                theme_preset_id: None,
                theme_accent_hex: None,
                theme_corner_style: None,
                theme_gradient_mode: None,
            },
        )
        .unwrap();
        assert!(reset.theme_preset_id.is_none());
        assert!(reset.theme_accent_hex.is_none());
        assert!(reset.theme_corner_style.is_none());
        assert!(reset.theme_gradient_mode.is_none());

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

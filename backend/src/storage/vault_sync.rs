// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Synchronizes SQLite workspace entities with human readable Markdown and JSON files in the Local Vault.
//! Folder and file paths come from SQLite and are never trusted: every folder a sync writes into
//! and every file it writes must lie strictly inside `<vault_root>\projects`, and nothing on the
//! way to it may be a file or a link that leads nowhere, checked before the disk is touched. The `*_write_targets` functions
//! list exactly those folders and files for each sync. The repositories check the same lists before
//! their database transaction, so a refused path stops a change before anything is committed; each
//! sync checks its list again as the backstop for a link planted in between. The subfolders a sync
//! only provides for later writes (`assets`, `attachments`, `kanban` and `categories` for the
//! project sync, `entries` for the channel sync) are not write targets of that sync: they are
//! created when missing and otherwise left alone, and every later write below one checks its own
//! path. Removals skip refused paths instead, so the record itself can still be deleted.

use crate::domain::models::{Category, CategoryGroup, Entry, KanbanColumn, KanbanTask, Project};
use crate::error::AppError;
use crate::storage::atomic_io::write_string_atomically;
use crate::storage::path_safety::ensure_inside_vault_projects;
use crate::storage::vault_layout::{
    category_entries_dir, category_metadata_path, project_assets_dir, project_attachments_dir,
    project_category_groups_path, project_kanban_columns_path, project_kanban_dir,
    project_metadata_path, project_overview_path,
};
use crate::storage::vault_trash::{stage_file_removal, stage_removal, StagedRemoval};
use std::fs;
use std::path::{Path, PathBuf};

pub fn sync_project_to_vault(vault_root: &Path, project: &Project) -> Result<(), AppError> {
    let project_dir = Path::new(&project.vault_folder_path);
    let metadata_path = project_metadata_path(project_dir);
    let overview_path = project_overview_path(project_dir);
    ensure_write_targets_inside(vault_root, &project_write_targets(project_dir))?;
    fs::create_dir_all(project_dir)?;
    create_missing_folders(&project_created_folders(project_dir))?;

    let metadata_json = serde_json::to_string_pretty(project)?;
    write_string_atomically(&metadata_path, &metadata_json)?;

    let overview_doc = if project.overview_markdown.trim().is_empty() {
        format!("# {}\n", project.name)
    } else {
        project.overview_markdown.clone()
    };
    write_string_atomically(&overview_path, &overview_doc)?;
    Ok(())
}

/// The project folder [`sync_project_to_vault`] creates and the files it writes into it,
/// `project.json` and `overview.md`. Its `assets`, `attachments`, `kanban` and `categories`
/// subfolders are not write targets, see the module documentation: a link there (a user's own
/// redirect to another drive, say) refuses no project edit, because this sync writes nothing
/// below them.
pub fn project_write_targets(project_dir: &Path) -> Vec<PathBuf> {
    vec![
        project_dir.to_path_buf(),
        project_metadata_path(project_dir),
        project_overview_path(project_dir),
    ]
}

/* The subfolders the project sync only creates when they are missing */
fn project_created_folders(project_dir: &Path) -> Vec<PathBuf> {
    vec![
        project_assets_dir(project_dir),
        project_attachments_dir(project_dir),
        project_kanban_dir(project_dir),
        project_dir.join("categories"),
    ]
}

/// Stages the project folder for removal inside the vault trash. A folder that does not lie
/// below `<vault_root>\projects` (a tampered or foreign database path) is never touched and
/// reported as `Ok(None)`, so the caller still deletes the record. The caller purges the staged
/// folder after the database commit or restores it when the database step fails.
pub fn remove_project_from_vault(
    vault_root: &Path,
    project_vault_folder: &Path,
) -> Result<Option<StagedRemoval>, AppError> {
    if !is_removable_vault_item(vault_root, project_vault_folder) {
        return Ok(None);
    }
    stage_removal(vault_root, project_vault_folder)
}

pub fn sync_category_groups_to_vault(
    vault_root: &Path,
    project_dir: &Path,
    groups: &[CategoryGroup],
) -> Result<(), AppError> {
    let groups_path = project_category_groups_path(project_dir);
    ensure_write_targets_inside(vault_root, &category_groups_write_targets(project_dir))?;
    fs::create_dir_all(project_dir)?;
    let groups_json = serde_json::to_string_pretty(groups)?;
    write_string_atomically(&groups_path, &groups_json)
}

/// The project folder [`sync_category_groups_to_vault`] creates and its `category_groups.json`.
pub fn category_groups_write_targets(project_dir: &Path) -> Vec<PathBuf> {
    vec![
        project_dir.to_path_buf(),
        project_category_groups_path(project_dir),
    ]
}

pub fn sync_kanban_columns_to_vault(
    vault_root: &Path,
    project_dir: &Path,
    columns: &[KanbanColumn],
) -> Result<(), AppError> {
    let columns_path = project_kanban_columns_path(project_dir);
    ensure_write_targets_inside(vault_root, &kanban_columns_write_targets(project_dir))?;
    fs::create_dir_all(project_kanban_dir(project_dir))?;
    let cols_json = serde_json::to_string_pretty(columns)?;
    write_string_atomically(&columns_path, &cols_json)
}

/// The folders [`sync_kanban_columns_to_vault`] creates and the file it writes: the project
/// folder, its `kanban` folder and `kanban\columns.json`.
pub fn kanban_columns_write_targets(project_dir: &Path) -> Vec<PathBuf> {
    vec![
        project_dir.to_path_buf(),
        project_kanban_dir(project_dir),
        project_kanban_columns_path(project_dir),
    ]
}

pub fn sync_category_to_vault(vault_root: &Path, category: &Category) -> Result<(), AppError> {
    let category_dir = Path::new(&category.vault_folder_path);
    let metadata_path = category_metadata_path(category_dir);
    ensure_write_targets_inside(vault_root, &category_write_targets(category_dir))?;
    fs::create_dir_all(category_dir)?;
    create_missing_folders(&category_created_folders(category_dir))?;

    let category_json = serde_json::to_string_pretty(category)?;
    write_string_atomically(&metadata_path, &category_json)?;
    Ok(())
}

/// The channel folder [`sync_category_to_vault`] creates and its `category.json`. The `entries`
/// subfolder is not a write target for the reason given at [`project_write_targets`], so a link
/// there refuses no edit, move or archive of the channel, while every entry file below it is
/// still checked through [`entry_write_targets`].
pub fn category_write_targets(category_dir: &Path) -> Vec<PathBuf> {
    vec![
        category_dir.to_path_buf(),
        category_metadata_path(category_dir),
    ]
}

/* The subfolder the channel sync only creates when it is missing */
fn category_created_folders(category_dir: &Path) -> Vec<PathBuf> {
    vec![category_entries_dir(category_dir)]
}

/// Stages the category folder in the vault trash, see [`remove_project_from_vault`].
pub fn remove_category_from_vault(
    vault_root: &Path,
    category_vault_folder: &Path,
) -> Result<Option<StagedRemoval>, AppError> {
    if !is_removable_vault_item(vault_root, category_vault_folder) {
        return Ok(None);
    }
    stage_removal(vault_root, category_vault_folder)
}

pub fn sync_entry_to_vault(
    vault_root: &Path,
    entry: &Entry,
    category_name: &str,
) -> Result<(), AppError> {
    let entry_path = Path::new(&entry.vault_file_path);
    ensure_write_targets_inside(vault_root, &entry_write_targets(entry_path))?;
    let markdown_doc = render_human_readable_entry_markdown(entry, category_name);
    write_string_atomically(entry_path, &markdown_doc)
}

/// The Markdown file [`sync_entry_to_vault`] writes. The `entries` folder the atomic write creates
/// when it is missing needs no line of its own: [`ensure_write_targets_inside`] judges the file
/// through the folders above it, so a link there that leads outside or nowhere refuses the file,
/// and a missing folder is created below the deepest existing ancestor the check resolved.
pub fn entry_write_targets(entry_file: &Path) -> Vec<PathBuf> {
    vec![entry_file.to_path_buf()]
}

/// Stages the entry Markdown file in the vault trash, see [`remove_project_from_vault`].
pub fn remove_entry_from_vault(
    vault_root: &Path,
    entry_vault_file: &Path,
) -> Result<Option<StagedRemoval>, AppError> {
    if !is_removable_vault_item(vault_root, entry_vault_file) {
        return Ok(None);
    }
    stage_file_removal(vault_root, entry_vault_file)
}

pub fn sync_kanban_task_to_vault(vault_root: &Path, task: &KanbanTask) -> Result<(), AppError> {
    let task_path = Path::new(&task.vault_file_path);
    ensure_write_targets_inside(vault_root, &kanban_task_write_targets(task_path))?;
    let task_json = serde_json::to_string_pretty(task)?;
    write_string_atomically(task_path, &task_json)
}

/// The JSON file [`sync_kanban_task_to_vault`] writes. Its `kanban` folder is covered by the file
/// the same way as the `entries` folder at [`entry_write_targets`].
pub fn kanban_task_write_targets(task_file: &Path) -> Vec<PathBuf> {
    vec![task_file.to_path_buf()]
}

/// Stages the Kanban task JSON file in the vault trash, see [`remove_project_from_vault`].
pub fn remove_kanban_task_from_vault(
    vault_root: &Path,
    task_vault_file: &Path,
) -> Result<Option<StagedRemoval>, AppError> {
    if !is_removable_vault_item(vault_root, task_vault_file) {
        return Ok(None);
    }
    stage_file_removal(vault_root, task_vault_file)
}

/// Fails with [`AppError::Validation`] unless every target lies strictly inside
/// `<vault_root>\projects` and nothing on the way to it is a file or a link that leads nowhere.
/// Each sync passes its `*_write_targets` list before any folder is created, and the repositories
/// pass the same lists before their database transaction, so the two checks cannot drift apart.
/// Checking the final files as well as their folders catches a junction planted below a valid
/// folder.
pub fn ensure_write_targets_inside(vault_root: &Path, targets: &[PathBuf]) -> Result<(), AppError> {
    for target in targets {
        ensure_inside_vault_projects(vault_root, target)?;
        ensure_nothing_blocks_the_way(target)?;
    }
    Ok(())
}

/* The containment check judges an entry that does not resolve by its parent folder and name, so
a link at a target or at a folder above it whose own target is gone (a deleted folder, an
unplugged drive) passes it, and so does a file where a folder above the target belongs. Creating
the folder or writing the file would then fail only after the commit. The walk stops at the first
path that resolves: a folder there proves every folder above it. The target itself may be a file
or a folder, so only the paths above it must be folders. Every list names a file inside each of
its folders, which covers a file at a folder target as well */
fn ensure_nothing_blocks_the_way(target: &Path) -> Result<(), AppError> {
    for (depth, path) in target.ancestors().enumerate() {
        if let Ok(meta) = fs::metadata(path) {
            if depth > 0 && !meta.is_dir() {
                return Err(AppError::Validation(format!(
                    "Refused vault path {}: {} is a file, but a folder belongs there",
                    target.display(),
                    path.display()
                )));
            }
            return Ok(());
        }
        let is_link = fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink());
        if is_link {
            return Err(AppError::Validation(format!(
                "Refused vault path {}: the link {} leads to a location that does not exist or \
                 cannot be reached",
                target.display(),
                path.display()
            )));
        }
    }
    Ok(())
}

/* Creates each folder that is missing. Whatever already exists at one of the paths is left
alone, a link that leads outside the vault or nowhere included: nothing is written into these
folders here, and creating a folder over an existing link either does nothing or fails, which
would only report an error for a change that is already committed */
fn create_missing_folders(folders: &[PathBuf]) -> Result<(), AppError> {
    for folder in folders {
        let missing = fs::symlink_metadata(folder)
            .is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound);
        if missing {
            fs::create_dir_all(folder)?;
        }
    }
    Ok(())
}

/* A stored path outside <vault_root>\projects is skipped rather than refused, so deleting the
record of a tampered or foreign path still works while nothing outside is ever touched */
fn is_removable_vault_item(vault_root: &Path, item: &Path) -> bool {
    ensure_inside_vault_projects(vault_root, item).is_ok()
}

fn render_human_readable_entry_markdown(entry: &Entry, category_name: &str) -> String {
    let mut doc = String::new();
    doc.push_str(&format!("# Entry · {category_name}\n\n"));
    doc.push_str(&format!("* Entry ID: `{}`\n", entry.id));
    doc.push_str(&format!("* Created At (UTC ms): `{}`\n", entry.created_at));
    doc.push_str(&format!("* Updated At (UTC ms): `{}`\n", entry.updated_at));
    doc.push_str(&format!(
        "* Pinned: {}\n",
        if entry.is_pinned { "Yes" } else { "No" }
    ));

    if let Some(ctx) = &entry.context {
        doc.push_str(&format!("* Context: {} {}\n", ctx.symbol, ctx.name));
    }
    if let Some(kind) = &entry.entry_type {
        doc.push_str(&format!("* Type: {} {}\n", kind.symbol, kind.name));
    }
    if let Some(linked) = &entry.linked_task {
        doc.push_str(&format!(
            "* Project Plan Task: {} ({})\n",
            linked.title, linked.column_name
        ));
    }
    if !entry.topics.is_empty() {
        let joined_topics = entry
            .topics
            .iter()
            .map(|t| format!("#{t}"))
            .collect::<Vec<_>>()
            .join(" · ");
        doc.push_str(&format!("* Topics: {joined_topics}\n"));
    }
    if !entry.outgoing_links.is_empty() {
        let joined_links = entry
            .outgoing_links
            .iter()
            .map(|l| format!("[[{l}]]"))
            .collect::<Vec<_>>()
            .join(" · ");
        doc.push_str(&format!("* Linked Categories: {joined_links}\n"));
    }
    if !entry.attachments.is_empty() {
        let joined_files = entry
            .attachments
            .iter()
            .map(|a| a.original_file_name.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        doc.push_str(&format!("* Attachments: {joined_files}\n"));
    }

    doc.push_str("\n***\n\n");
    doc.push_str(&entry.body_markdown);
    if !entry.body_markdown.ends_with('\n') {
        doc.push('\n');
    }
    doc
}

/// Test support: turns `link` into a directory junction that points at `target`, made with
/// `cmd /C mklink /J` like the junction test in `path_safety`. Returns false when junctions
/// cannot be created on this machine, so the caller can skip its junction checks.
#[cfg(all(test, windows))]
pub(crate) fn make_test_junction(link: &Path, target: &Path) -> bool {
    std::process::Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(link.as_os_str())
        .arg(target.as_os_str())
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::categories_repo::{create_category, create_category_group};
    use crate::db::connection::open_database;
    use crate::db::entries_repo::create_entry;
    use crate::db::kanban_repo::create_kanban_task;
    use crate::db::projects_repo::create_project;
    use crate::domain::models::{
        NewCategoryGroupInput, NewCategoryInput, NewEntryInput, NewKanbanTaskInput, NewProjectInput,
    };
    use std::env;
    use uuid::Uuid;

    fn tree_below(root: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for item in fs::read_dir(&dir).unwrap() {
                let path = item.unwrap().path();
                if path.is_dir() {
                    pending.push(path.clone());
                }
                found.push(path);
            }
        }
        found
    }

    /* Every listed path exists after the step, and everything the step added is listed */
    fn assert_step_wrote(projects: &Path, before: &[PathBuf], listed: &[PathBuf]) -> Vec<PathBuf> {
        let after = tree_below(projects);
        for path in listed {
            let shown = path.display();
            assert!(after.contains(path), "listed but missing: {shown}");
        }
        for path in after.iter().filter(|path| !before.contains(path)) {
            let shown = path.display();
            assert!(listed.contains(path), "written but not listed: {shown}");
        }
        after
    }

    #[test]
    fn write_target_lists_name_everything_the_syncs_create() {
        let sandbox = env::temp_dir().join(format!("stp_targets_{}", Uuid::new_v4().simple()));
        let vault_root = sandbox.join("vault");
        let projects = vault_root.join("projects");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();

        let project = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Target Lists".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let project_dir = Path::new(&project.vault_folder_path);
        let mut listed = project_write_targets(project_dir);
        listed.extend(kanban_columns_write_targets(project_dir));
        listed.extend(project_created_folders(project_dir));
        let tree = assert_step_wrote(&projects, &[], &listed);

        let group = NewCategoryGroupInput {
            project_id: project.id.clone(),
            name: "Ops".to_string(),
            ..Default::default()
        };
        create_category_group(&mut conn, &group).unwrap();
        let listed = category_groups_write_targets(project_dir);
        let tree = assert_step_wrote(&projects, &tree, &listed);

        let channel = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: project.id.clone(),
                name: "notes".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let channel_dir = Path::new(&channel.vault_folder_path);
        let mut listed = category_write_targets(channel_dir);
        listed.extend(category_created_folders(channel_dir));
        let tree = assert_step_wrote(&projects, &tree, &listed);

        let entry = create_entry(
            &mut conn,
            &NewEntryInput {
                project_id: project.id.clone(),
                category_id: channel.id.clone(),
                context_id: None,
                entry_type_id: None,
                body_markdown: "First note".to_string(),
                attachment_source_paths: Vec::new(),
            },
        )
        .unwrap();
        let listed = entry_write_targets(Path::new(&entry.vault_file_path));
        let tree = assert_step_wrote(&projects, &tree, &listed);

        let task = create_kanban_task(
            &mut conn,
            &NewKanbanTaskInput {
                project_id: project.id.clone(),
                column_id: None,
                category_id: None,
                source_entry_id: None,
                context_id: None,
                title: "First task".to_string(),
                description: None,
                status: None,
                priority: None,
            },
        )
        .unwrap();
        let listed = kanban_task_write_targets(Path::new(&task.vault_file_path));
        assert_step_wrote(&projects, &tree, &listed);

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_writes_below_dangling_links_before_the_database_changes() {
        use crate::db::categories_repo::{list_categories_for_project, update_category};
        use crate::db::entries_repo::list_entries_for_category;
        use crate::db::kanban_repo::{
            create_kanban_column, list_kanban_columns, list_kanban_tasks,
        };
        use crate::db::projects_repo::set_project_archived;
        use crate::domain::models::{NewKanbanColumnInput, UpdateCategoryInput};

        let sandbox = env::temp_dir().join(format!("stp_dangle_{}", Uuid::new_v4().simple()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let new_project = |name: &str| NewProjectInput {
            name: name.to_string(),
            ..Default::default()
        };
        let project = create_project(&mut conn, &vault_root, &new_project("Dangling")).unwrap();
        let bare = create_project(&mut conn, &vault_root, &new_project("Bare")).unwrap();
        let new_channel = |project_id: &str| NewCategoryInput {
            project_id: project_id.to_string(),
            name: "notes".to_string(),
            ..Default::default()
        };
        let channel = create_category(&mut conn, &new_channel(&project.id)).unwrap();
        let links = [
            Path::new(&channel.vault_folder_path).join("entries"),
            Path::new(&project.vault_folder_path).join("kanban"),
            Path::new(&bare.vault_folder_path).join("categories"),
        ];
        let gone = sandbox.join("gone");
        fs::create_dir_all(&gone).unwrap();
        for link in &links {
            fs::remove_dir_all(link).unwrap();
        }
        if !links.iter().all(|link| make_test_junction(link, &gone)) {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            drop(conn);
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }
        fs::remove_dir(&gone).unwrap();
        let columns = list_kanban_columns(&conn, &project.id).unwrap();
        let assert_refused = |result: Result<(), AppError>| match result {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused vault path"), "{msg}"),
            other => panic!("expected a refused vault path, got {other:?}"),
        };

        /* Each link leads nowhere now, so creating the folder below it would fail after the
        commit. Every create is refused before the insert instead, and a retry adds no row */
        let entry = NewEntryInput {
            project_id: project.id.clone(),
            category_id: channel.id.clone(),
            context_id: None,
            entry_type_id: None,
            body_markdown: "Lost note".to_string(),
            attachment_source_paths: Vec::new(),
        };
        let task = NewKanbanTaskInput {
            project_id: project.id.clone(),
            column_id: None,
            category_id: None,
            source_entry_id: None,
            context_id: None,
            title: "Lost task".to_string(),
            description: None,
            status: None,
            priority: None,
        };
        let column = NewKanbanColumnInput {
            project_id: project.id.clone(),
            name: "QA".to_string(),
            color_hex: None,
            is_done_column: None,
        };
        for _attempt in 0..2 {
            assert_refused(create_entry(&mut conn, &entry).map(|_| ()));
            assert_refused(create_kanban_task(&mut conn, &task).map(|_| ()));
            assert_refused(create_kanban_column(&mut conn, &column).map(|_| ()));
            assert_refused(create_category(&mut conn, &new_channel(&bare.id)).map(|_| ()));
        }
        let entries = list_entries_for_category(&conn, &channel.id).unwrap();
        let tasks = list_kanban_tasks(&conn, &project.id, None).unwrap();
        let bare_channels = list_categories_for_project(&conn, &bare.id, true).unwrap();
        assert!(entries.is_empty() && tasks.is_empty() && bare_channels.is_empty());
        assert_eq!(list_kanban_columns(&conn, &project.id).unwrap(), columns);

        /* The channel and project syncs only create these folders when nothing is there, so the
        links refuse no edit of the channel or of either project */
        let rename = UpdateCategoryInput {
            id: channel.id.clone(),
            name: "renamed".to_string(),
            ..Default::default()
        };
        update_category(&mut conn, &rename).unwrap();
        set_project_archived(&mut conn, &project.id, true).unwrap();
        set_project_archived(&mut conn, &bare.id, true).unwrap();

        for link in &links {
            let _ = fs::remove_dir(link);
        }
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn refuses_writes_below_a_file_before_the_database_changes() {
        use crate::db::entries_repo::list_entries_for_category;
        use crate::db::kanban_repo::{
            create_kanban_column, list_kanban_columns, list_kanban_tasks,
        };
        use crate::domain::models::NewKanbanColumnInput;

        let sandbox = env::temp_dir().join(format!("stp_blocked_{}", Uuid::new_v4().simple()));
        let vault_root = sandbox.join("vault");
        let mut conn = open_database(&vault_root.join("index").join("savetheplan.db")).unwrap();
        let project = create_project(
            &mut conn,
            &vault_root,
            &NewProjectInput {
                name: "Blocked".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let channel = create_category(
            &mut conn,
            &NewCategoryInput {
                project_id: project.id.clone(),
                name: "notes".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        /* A file where the kanban and entries folders belong: nothing can be created below them */
        let blockers = [
            Path::new(&project.vault_folder_path).join("kanban"),
            Path::new(&channel.vault_folder_path).join("entries"),
        ];
        for blocker in &blockers {
            fs::remove_dir_all(blocker).unwrap();
            fs::write(blocker, b"not a folder").unwrap();
        }
        let columns = list_kanban_columns(&conn, &project.id).unwrap();
        let assert_refused = |result: Result<(), AppError>| match result {
            Err(AppError::Validation(msg)) => {
                assert!(msg.starts_with("Refused vault path"), "{msg}");
                assert!(
                    msg.contains("is a file, but a folder belongs there"),
                    "{msg}"
                );
            }
            other => panic!("expected a refused vault path, got {other:?}"),
        };

        let entry = NewEntryInput {
            project_id: project.id.clone(),
            category_id: channel.id.clone(),
            context_id: None,
            entry_type_id: None,
            body_markdown: "Blocked note".to_string(),
            attachment_source_paths: Vec::new(),
        };
        let task = NewKanbanTaskInput {
            project_id: project.id.clone(),
            column_id: None,
            category_id: None,
            source_entry_id: None,
            context_id: None,
            title: "Blocked task".to_string(),
            description: None,
            status: None,
            priority: None,
        };
        let column = NewKanbanColumnInput {
            project_id: project.id.clone(),
            name: "QA".to_string(),
            color_hex: None,
            is_done_column: None,
        };
        /* Refused before the insert, so a retry adds no row either */
        for _attempt in 0..2 {
            assert_refused(create_entry(&mut conn, &entry).map(|_| ()));
            assert_refused(create_kanban_task(&mut conn, &task).map(|_| ()));
            assert_refused(create_kanban_column(&mut conn, &column).map(|_| ()));
        }
        assert!(list_entries_for_category(&conn, &channel.id)
            .unwrap()
            .is_empty());
        assert!(list_kanban_tasks(&conn, &project.id, None)
            .unwrap()
            .is_empty());
        assert_eq!(list_kanban_columns(&conn, &project.id).unwrap(), columns);
        for blocker in &blockers {
            assert_eq!(fs::read(blocker).unwrap(), b"not a folder");
        }

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

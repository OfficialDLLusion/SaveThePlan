// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Two phase deletion of Local Vault folders and files through `<vault>\.savetheplan-trash`.
//! A doomed item is validated against the active vault root and renamed into the trash folder,
//! which lives inside the vault so the rename stays on the same volume. Before the rename a small
//! `<id>.origin` marker records where the item came from. The SQLite change is the commit point:
//! when it fails the item is moved back with [`StagedRemoval::restore`], when it succeeds
//! [`StagedRemoval::purge`] drops the marker first and then deletes the staged item.
//! After a crash, a forced shutdown or a failed cleanup [`recover_vault_trash`] runs at startup,
//! once the database is open, and lets the database decide: an item is moved back only while a
//! row still references the origin its marker names, otherwise its deletion committed and it is
//! purged. The folder name is app specific because tools that open the vault keep their own
//! `.trash` folder there (Obsidian does), and recovery only touches names this module writes.
//! Backup snapshots and vault relocation only walk `projects` and `attachments`, so the trash
//! folder is never copied.

use crate::error::AppError;
use crate::storage::path_safety::{ensure_strictly_inside, is_same_or_inside};
use rusqlite::Connection;
use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use uuid::Uuid;

pub const VAULT_TRASH_DIR_NAME: &str = ".savetheplan-trash";

/* Short retries ride out handles that indexers or antivirus scanners hold for a moment */
const RENAME_ATTEMPTS: u64 = 5;
const RENAME_RETRY_STEP_MS: u64 = 40;

/* Win32 error codes reported when another process holds the item open */
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SHARING_VIOLATION: i32 = 32;
const ERROR_LOCK_VIOLATION: i32 = 33;

/* Staged items are named `<id>_<leaf>`, their origin markers `<id>.origin`, where <id> is a
simple UUID (32 lowercase hex digits) */
const STAGE_ID_LEN: usize = 32;
const ORIGIN_MARKER_SUFFIX: &str = ".origin";

/// A vault item that was moved into the trash and still waits for the database outcome.
#[derive(Debug)]
#[must_use = "a staged removal must be restored or purged"]
pub struct StagedRemoval {
    original_path: PathBuf,
    staged_path: PathBuf,
    origin_marker: PathBuf,
}

impl StagedRemoval {
    pub fn original_path(&self) -> &Path {
        &self.original_path
    }

    pub fn staged_path(&self) -> &Path {
        &self.staged_path
    }

    /// Moves the staged item back to its original location after the database step failed.
    pub fn restore(self) -> Result<(), AppError> {
        rename_with_retry(&self.staged_path, &self.original_path).map_err(|err| {
            AppError::Storage(format!(
                "Unable to move {} back from the Local Vault trash to {}: {err}. Move it back manually before restarting SaveThePlan.",
                self.staged_path.display(),
                self.original_path.display()
            ))
        })?;
        let _ = fs::remove_file(&self.origin_marker);
        remove_trash_dir_if_empty(&self.staged_path);
        Ok(())
    }

    /// Deletes the staged item once the database change is committed. The origin marker goes
    /// first, so the next startup can purge a leftover without asking the database. Best effort:
    /// whatever cannot be deleted now, the marker included, is removed by the next startup
    /// recovery, which finds no row referencing the origin any more.
    pub fn purge(self) {
        let _ = fs::remove_file(&self.origin_marker);
        remove_path_best_effort(&self.staged_path);
        remove_trash_dir_if_empty(&self.staged_path);
    }
}

pub fn vault_trash_dir(vault_root: &Path) -> PathBuf {
    vault_root.join(VAULT_TRASH_DIR_NAME)
}

/// Validates `target` against the vault root and renames it into the vault trash folder.
/// Returns `Ok(None)` when the target does not exist. The trash folder itself and anything
/// inside it are refused.
pub fn stage_removal(vault_root: &Path, target: &Path) -> Result<Option<StagedRemoval>, AppError> {
    ensure_stageable(vault_root, target)?;
    if !entry_exists(target)? {
        return Ok(None);
    }
    stage_validated(vault_root, target).map(Some)
}

/// Same as [`stage_removal`] for an item that is expected to be a regular file: anything that
/// is not a file is left untouched and reported as `Ok(None)`.
pub fn stage_file_removal(
    vault_root: &Path,
    target: &Path,
) -> Result<Option<StagedRemoval>, AppError> {
    ensure_stageable(vault_root, target)?;
    if !target.is_file() {
        return Ok(None);
    }
    stage_validated(vault_root, target).map(Some)
}

/// Restores `staged` after the database step failed and returns the error to report.
pub fn rollback_staged_removal(staged: Option<StagedRemoval>, cause: AppError) -> AppError {
    match staged.map(StagedRemoval::restore) {
        Some(Err(restore_err)) => AppError::Storage(format!(
            "{cause}. Restoring the vault files also failed: {restore_err}"
        )),
        _ => cause,
    }
}

/// Finishes deletions that a crash, a forced shutdown or a failed cleanup left in the trash,
/// best effort. Called once at startup, right after the database is opened and before anything
/// else touches the vault. The database is the commit record: a staged item whose marker names
/// an origin that a project, category, entry or Kanban task row still references never reached
/// its commit, and it is moved back when that location is free and its parent is a plain folder.
/// When no row references the origin any more the deletion committed and the item is purged,
/// just like an item whose marker is gone. Items that cannot be judged or moved back safely stay
/// in the trash, untouched, for a later start. Entries with names this module never writes are
/// always left alone, so the folder itself only goes once it is empty.
pub fn recover_vault_trash(vault_root: &Path, conn: &Connection) {
    let trash_dir = vault_trash_dir(vault_root);
    if ensure_plain_trash_dir(vault_root, &trash_dir).is_err() {
        return;
    }
    let Ok(entries) = fs::read_dir(&trash_dir) else {
        return;
    };

    let mut staged_items = Vec::new();
    let mut marker_ids = Vec::new();
    for entry in entries.flatten() {
        /* Names this module writes are valid Unicode; anything else belongs to someone else */
        match entry.file_name().to_str().and_then(parse_trash_entry_name) {
            Some(TrashEntryName::Marker(id)) => marker_ids.push(id),
            Some(TrashEntryName::Staged(id)) => staged_items.push((id, entry.path())),
            None => {}
        }
    }

    let mut judged = Vec::new();
    for (id, staged_path) in &staged_items {
        let marker = origin_marker_path(&trash_dir, id);
        if !marker_ids.contains(id) {
            /* The purge drops the marker first, so this deletion committed */
            remove_path_best_effort(staged_path);
        } else if let Some(origin) = read_recorded_origin(vault_root, &trash_dir, &marker) {
            judged.push((staged_path, marker, origin));
        }
    }

    if !judged.is_empty() {
        let origin_keys: Vec<String> = judged
            .iter()
            .map(|(_, _, origin)| path_match_key(&origin.to_string_lossy()))
            .collect();
        /* Without an answer from the database nothing is restored or purged */
        if let Ok(referenced) = referenced_path_keys(conn, &origin_keys) {
            for ((staged_path, marker, origin), key) in judged.iter().zip(&origin_keys) {
                if referenced.contains(key) {
                    restore_uncommitted_item(staged_path, marker, origin);
                } else {
                    let _ = fs::remove_file(marker);
                    remove_path_best_effort(staged_path);
                }
            }
        }
    }

    /* A marker without its item belongs to a staging attempt whose rename never happened, or to
    an item that was moved back or purged before the marker could be removed */
    for id in &marker_ids {
        if !staged_items.iter().any(|(staged_id, _)| staged_id == id) {
            let _ = fs::remove_file(origin_marker_path(&trash_dir, id));
        }
    }
    let _ = fs::remove_dir(&trash_dir);
}

enum TrashEntryName {
    Staged(String),
    Marker(String),
}

fn parse_trash_entry_name(name: &str) -> Option<TrashEntryName> {
    /* get() instead of slicing: a name with multi byte characters must not panic */
    let id = name.get(..STAGE_ID_LEN)?;
    if !id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let rest = &name[STAGE_ID_LEN..];
    if rest == ORIGIN_MARKER_SUFFIX {
        Some(TrashEntryName::Marker(id.to_string()))
    } else if rest.len() > 1 && rest.starts_with('_') {
        Some(TrashEntryName::Staged(id.to_string()))
    } else {
        None
    }
}

fn origin_marker_path(trash_dir: &Path, id: &str) -> PathBuf {
    trash_dir.join(format!("{id}{ORIGIN_MARKER_SUFFIX}"))
}

/* The marker is a file inside the vault, so its content is validated like any stored path. Only
an absolute origin strictly inside the vault and outside the trash is ever recorded: anything
else, like a marker that cannot be read right now, leaves the item for a later start */
fn read_recorded_origin(vault_root: &Path, trash_dir: &Path, marker: &Path) -> Option<PathBuf> {
    let origin = PathBuf::from(fs::read_to_string(marker).ok()?);
    let is_recordable = origin.is_absolute()
        && ensure_strictly_inside(vault_root, &origin).is_ok()
        && !is_same_or_inside(trash_dir, &origin).unwrap_or(true);
    is_recordable.then_some(origin)
}

/* Moves the item back only into a free location whose parent is a plain folder */
fn restore_uncommitted_item(staged_path: &Path, marker: &Path, origin: &Path) {
    let location_is_free = matches!(
        fs::symlink_metadata(origin),
        Err(err) if err.kind() == io::ErrorKind::NotFound
    );
    let parent_is_plain_dir = origin
        .parent()
        .and_then(|parent| fs::symlink_metadata(parent).ok())
        .is_some_and(|meta| meta.is_dir());
    if location_is_free && parent_is_plain_dir && rename_with_retry(staged_path, origin).is_ok() {
        let _ = fs::remove_file(marker);
    }
}

/* The subset of `keys` that a project, category, entry or Kanban task row still references */
fn referenced_path_keys(conn: &Connection, keys: &[String]) -> rusqlite::Result<HashSet<String>> {
    let mut stmt = conn.prepare(
        "SELECT vault_folder_path FROM projects
         UNION ALL SELECT vault_folder_path FROM categories
         UNION ALL SELECT vault_file_path FROM entries
         UNION ALL SELECT vault_file_path FROM kanban_tasks",
    )?;
    let mut rows = stmt.query([])?;
    let mut referenced = HashSet::new();
    while let Some(row) = rows.next()? {
        let key = path_match_key(&row.get::<_, String>(0)?);
        if keys.contains(&key) {
            referenced.insert(key);
        }
    }
    Ok(referenced)
}

/* Stored paths and marker texts match regardless of letter case, separator style, a verbatim
`\\?\` prefix and trailing separators */
fn path_match_key(raw: &str) -> String {
    let unified = raw.replace('/', r"\");
    let body = match unified.get(..8) {
        Some(head) if head.eq_ignore_ascii_case(r"\\?\UNC\") => format!(r"\\{}", &unified[8..]),
        _ => unified.strip_prefix(r"\\?\").unwrap_or(&unified).to_string(),
    };
    body.trim_end_matches('\\')
        .chars()
        .flat_map(char::to_lowercase)
        .collect()
}

fn ensure_stageable(vault_root: &Path, target: &Path) -> Result<(), AppError> {
    ensure_strictly_inside(vault_root, target)?;
    if is_same_or_inside(&vault_trash_dir(vault_root), target)? {
        return Err(AppError::Validation(format!(
            "Refused vault path {}: the Local Vault trash folder and its contents cannot be staged for removal",
            target.display()
        )));
    }
    Ok(())
}

/* symlink_metadata so a dangling link still counts as an entry that can be staged */
fn entry_exists(target: &Path) -> Result<bool, AppError> {
    match fs::symlink_metadata(target) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(AppError::Storage(format!(
            "Unable to inspect {}: {err}",
            target.display()
        ))),
    }
}

fn stage_validated(vault_root: &Path, target: &Path) -> Result<StagedRemoval, AppError> {
    let trash_dir = prepare_trash_dir(vault_root)?;
    let leaf = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "item".to_string());
    let id = Uuid::new_v4().simple().to_string();
    let staged_path = trash_dir.join(format!("{id}_{leaf}"));
    let origin_marker = origin_marker_path(&trash_dir, &id);

    /* The marker must exist before the item moves, so a crash right after the rename can still
    be undone by the startup recovery */
    write_origin_marker(&origin_marker, target).map_err(|err| {
        let _ = fs::remove_file(&origin_marker);
        remove_trash_dir_if_empty(&origin_marker);
        AppError::Storage(format!(
            "Unable to prepare the removal of {} in the Local Vault trash: {err}",
            target.display()
        ))
    })?;

    rename_with_retry(target, &staged_path).map_err(|err| {
        let _ = fs::remove_file(&origin_marker);
        remove_trash_dir_if_empty(&origin_marker);
        if is_in_use_error(&err) {
            AppError::Storage(in_use_message(target, &err))
        } else {
            AppError::Storage(format!(
                "Unable to move {} into the Local Vault trash: {err}",
                target.display()
            ))
        }
    })?;

    Ok(StagedRemoval {
        original_path: target.to_path_buf(),
        staged_path,
        origin_marker,
    })
}

fn write_origin_marker(marker: &Path, original: &Path) -> io::Result<()> {
    let original_text = original.to_str().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "the path is not valid Unicode")
    })?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(marker)?;
    file.write_all(original_text.as_bytes())?;
    file.sync_all()
}

fn prepare_trash_dir(vault_root: &Path) -> Result<PathBuf, AppError> {
    let trash_dir = vault_trash_dir(vault_root);
    fs::create_dir_all(&trash_dir).map_err(|err| {
        AppError::Storage(format!(
            "Unable to create the Local Vault trash folder {}: {err}",
            trash_dir.display()
        ))
    })?;
    ensure_plain_trash_dir(vault_root, &trash_dir)?;
    Ok(trash_dir)
}

/// The trash must be a real folder inside the vault, never a junction or symlink that could
/// redirect staged items or the startup purge somewhere else.
fn ensure_plain_trash_dir(vault_root: &Path, trash_dir: &Path) -> Result<(), AppError> {
    let is_plain_dir = fs::symlink_metadata(trash_dir)
        .map(|meta| meta.is_dir())
        .unwrap_or(false);
    if !is_plain_dir {
        return Err(AppError::Validation(format!(
            "Local Vault trash {} is not a plain folder",
            trash_dir.display()
        )));
    }
    ensure_strictly_inside(vault_root, trash_dir)
}

fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let mut attempt: u64 = 1;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) if attempt < RENAME_ATTEMPTS && is_in_use_error(&err) => {
                thread::sleep(Duration::from_millis(RENAME_RETRY_STEP_MS * attempt));
                attempt += 1;
            }
            Err(err) => return Err(err),
        }
    }
}

fn is_in_use_error(err: &io::Error) -> bool {
    matches!(
        err.raw_os_error(),
        Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)
    )
}

/* A running backup snapshot reads the live vault outside the session lock. It opens files with
File::open, which shares delete access, so it never blocks moving a file it reads, but Windows
refuses to move a folder while anything below it is open */
fn in_use_message(target: &Path, err: &io::Error) -> String {
    if fs::symlink_metadata(target).is_ok_and(|meta| meta.is_dir()) {
        format!(
            "{} is in use: another program, or a running SaveThePlan backup, has a file in it open ({err}). Close that program or wait for the backup to finish, then try again.",
            target.display()
        )
    } else {
        format!(
            "{} is in use by another program ({err}). Close it and try again.",
            target.display()
        )
    }
}

fn remove_path_best_effort(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.is_dir() {
        let _ = fs::remove_dir_all(path);
    } else if fs::remove_file(path).is_err() {
        /* Junctions and directory symlinks are removed as links, never followed */
        let _ = fs::remove_dir(path);
    }
}

/* Keeps the vault tidy; fails harmlessly while the trash still holds something */
fn remove_trash_dir_if_empty(staged_path: &Path) {
    if let Some(trash_dir) = staged_path.parent() {
        let _ = fs::remove_dir(trash_dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_memory_database;
    use rusqlite::params;
    use std::env;

    fn sandbox_vault(tag: &str) -> (PathBuf, PathBuf) {
        let sandbox = env::temp_dir().join(format!("stp_vault_trash_{tag}_{}", Uuid::new_v4()));
        let vault = sandbox.join("vault");
        fs::create_dir_all(vault.join("projects")).unwrap();
        (sandbox, vault)
    }

    fn trash_entry_count(vault: &Path) -> usize {
        fs::read_dir(vault_trash_dir(vault))
            .map(|it| it.count())
            .unwrap_or(0)
    }

    fn assert_validation_error(result: Result<Option<StagedRemoval>, AppError>) {
        match result {
            Err(AppError::Validation(msg)) => assert!(msg.contains("Refused"), "{msg}"),
            other => panic!("expected a validation refusal, got {other:?}"),
        }
    }

    /* An index whose project, category, entry and Kanban task rows reference the given paths,
    next to parent rows whose own paths lie elsewhere */
    fn index_with(
        projects: &[&str],
        categories: &[&str],
        entries: &[&str],
        tasks: &[&str],
    ) -> Connection {
        let conn = open_memory_database().unwrap();
        conn.execute_batch(
            r"INSERT INTO projects (id, name, slug, initials, vault_folder_path, created_at, updated_at)
                  VALUES ('p0', 'Parent', 'parent', 'P', 'Z:\parent', 1, 1);
              INSERT INTO categories (id, project_id, name, name_normalized, slug, vault_folder_path, created_at, updated_at)
                  VALUES ('c0', 'p0', 'Parent', 'parent', 'parent', 'Z:\parent\general', 1, 1);
              INSERT INTO kanban_columns (id, project_id, slug, name, created_at, updated_at)
                  VALUES ('k0', 'p0', 'planned', 'Planned', 1, 1);",
        )
        .unwrap();
        for (n, path) in projects.iter().enumerate() {
            conn.execute(
                "INSERT INTO projects (id, name, slug, initials, vault_folder_path, created_at, updated_at)
                 VALUES (?1, ?1, ?1, 'P', ?2, 1, 1)",
                params![format!("p{}", n + 1), path],
            )
            .unwrap();
        }
        for (n, path) in categories.iter().enumerate() {
            conn.execute(
                "INSERT INTO categories (id, project_id, name, name_normalized, slug, vault_folder_path, created_at, updated_at)
                 VALUES (?1, 'p0', ?1, ?1, ?1, ?2, 1, 1)",
                params![format!("c{}", n + 1), path],
            )
            .unwrap();
        }
        for (n, path) in entries.iter().enumerate() {
            conn.execute(
                "INSERT INTO entries (id, project_id, category_id, body_markdown, vault_file_path, created_at, updated_at)
                 VALUES (?1, 'p0', 'c0', '', ?2, 1, 1)",
                params![format!("e{}", n + 1), path],
            )
            .unwrap();
        }
        for (n, path) in tasks.iter().enumerate() {
            conn.execute(
                "INSERT INTO kanban_tasks (id, project_id, column_id, title, vault_file_path, created_at, updated_at)
                 VALUES (?1, 'p0', 'k0', ?1, ?2, 1, 1)",
                params![format!("t{}", n + 1), path],
            )
            .unwrap();
        }
        conn
    }

    fn text(path: &Path) -> &str {
        path.to_str().unwrap()
    }

    #[test]
    fn stages_restores_and_purges_a_directory() {
        let (sandbox, vault) = sandbox_vault("dir");
        let folder = vault.join("projects").join("alpha");
        fs::create_dir_all(folder.join("kanban")).unwrap();
        fs::write(folder.join("kanban").join("task_01.json"), "{}").unwrap();

        let staged = stage_removal(&vault, &folder)
            .unwrap()
            .expect("existing folder should be staged");
        assert!(!folder.exists());
        assert_eq!(staged.original_path(), folder.as_path());
        assert_eq!(
            staged.staged_path().parent(),
            Some(vault_trash_dir(&vault).as_path())
        );
        assert!(staged
            .staged_path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("_alpha"));
        assert!(staged
            .staged_path()
            .join("kanban")
            .join("task_01.json")
            .is_file());

        staged.restore().unwrap();
        assert_eq!(
            fs::read_to_string(folder.join("kanban").join("task_01.json")).unwrap(),
            "{}"
        );
        assert_eq!(trash_entry_count(&vault), 0);

        let staged_again = stage_removal(&vault, &folder).unwrap().unwrap();
        let staged_path = staged_again.staged_path().to_path_buf();
        staged_again.purge();
        assert!(!folder.exists());
        assert!(!staged_path.exists());
        assert_eq!(trash_entry_count(&vault), 0);

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn stages_restores_and_purges_a_file() {
        let (sandbox, vault) = sandbox_vault("file");
        let entries_dir = vault.join("projects").join("alpha").join("entries");
        fs::create_dir_all(&entries_dir).unwrap();
        let file = entries_dir.join("entry_01.md");
        fs::write(&file, "# Entry\n").unwrap();

        let staged = stage_file_removal(&vault, &file).unwrap().unwrap();
        assert!(!file.exists());
        assert!(staged.staged_path().is_file());
        assert!(staged
            .staged_path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("_entry_01.md"));

        staged.restore().unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "# Entry\n");

        let staged_again = stage_removal(&vault, &file).unwrap().unwrap();
        let staged_path = staged_again.staged_path().to_path_buf();
        staged_again.purge();
        assert!(!file.exists());
        assert!(!staged_path.exists());
        assert!(entries_dir.is_dir());
        assert_eq!(trash_entry_count(&vault), 0);

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn reports_missing_targets_and_non_files_as_nothing_to_stage() {
        let (sandbox, vault) = sandbox_vault("missing");
        let projects = vault.join("projects");

        assert!(stage_removal(&vault, &projects.join("ghost"))
            .unwrap()
            .is_none());
        assert!(stage_file_removal(&vault, &projects.join("ghost.md"))
            .unwrap()
            .is_none());
        assert!(stage_file_removal(&vault, &projects).unwrap().is_none());
        assert!(projects.is_dir());
        assert!(!vault_trash_dir(&vault).exists());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn refuses_outside_targets_the_vault_root_and_the_trash() {
        let (sandbox, vault) = sandbox_vault("refuse");
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep.md"), "keep").unwrap();
        fs::create_dir_all(vault_trash_dir(&vault).join("leftover")).unwrap();

        assert_validation_error(stage_removal(&vault, &outside));
        assert_validation_error(stage_file_removal(&vault, &outside.join("keep.md")));
        assert_validation_error(stage_removal(&vault, &vault));
        assert_validation_error(stage_removal(&vault, &vault_trash_dir(&vault)));
        assert_validation_error(stage_removal(
            &vault,
            &vault.join(".SAVETHEPLAN-TRASH").join("leftover"),
        ));
        assert_validation_error(stage_removal(&vault, &vault.join("projects").join("..")));
        /* A folder named .trash belongs to other tools and is an ordinary vault folder here */
        assert!(stage_removal(&vault, &vault.join(".trash").join("ghost"))
            .unwrap()
            .is_none());

        assert!(outside.join("keep.md").is_file());
        assert!(vault_trash_dir(&vault).join("leftover").is_dir());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn startup_recovery_purges_leftovers_of_committed_deletions() {
        let (sandbox, vault) = sandbox_vault("purge");
        let trash = vault_trash_dir(&vault);
        let conn = index_with(&[], &[], &[], &[]);

        /* Recovering a vault without trash folder is a no op */
        recover_vault_trash(&vault, &conn);
        assert!(vault.join("projects").is_dir());
        assert!(!trash.exists());

        let committed_dir = format!("{}_alpha", "0f".repeat(16));
        fs::create_dir_all(trash.join(&committed_dir).join("kanban")).unwrap();
        fs::write(
            trash.join(&committed_dir).join("kanban").join("task.json"),
            "{}",
        )
        .unwrap();
        fs::write(trash.join(format!("{}_entry.md", "1a".repeat(16))), "stale").unwrap();
        /* A marker whose rename never happened is dropped as well */
        fs::write(
            trash.join(format!("{}.origin", "2b".repeat(16))),
            vault.join("projects").join("ghost").to_string_lossy().as_bytes(),
        )
        .unwrap();
        /* Only names this module writes are ever touched */
        fs::write(trash.join("unknown_leftover.md"), "foreign").unwrap();
        fs::write(vault.join("projects").join("keep.md"), "keep").unwrap();

        recover_vault_trash(&vault, &conn);
        assert_eq!(trash_entry_count(&vault), 1);
        assert_eq!(
            fs::read_to_string(trash.join("unknown_leftover.md")).unwrap(),
            "foreign"
        );
        assert!(vault.join("projects").join("keep.md").is_file());
        assert!(!vault.join("projects").join("ghost").exists());

        /* The folder itself goes once nothing is left in it */
        fs::remove_file(trash.join("unknown_leftover.md")).unwrap();
        recover_vault_trash(&vault, &conn);
        assert!(!trash.exists());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn startup_recovery_purges_committed_deletions_whose_marker_was_left_behind() {
        let (sandbox, vault) = sandbox_vault("commit");
        let folder = vault.join("projects").join("alpha");
        fs::create_dir_all(folder.join("kanban")).unwrap();
        fs::write(folder.join("kanban").join("task_01.json"), "{}").unwrap();
        let file = vault.join("projects").join("beta").join("entry_01.md");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "# Beta\n").unwrap();
        let conn = index_with(&[text(&folder)], &[], &[text(&file)], &[]);

        let staged_folder = stage_removal(&vault, &folder).unwrap().unwrap();
        let staged_file = stage_file_removal(&vault, &file).unwrap().unwrap();
        let staged_paths = [
            staged_folder.staged_path().to_path_buf(),
            staged_file.staged_path().to_path_buf(),
        ];
        conn.execute_batch(
            "DELETE FROM projects WHERE id = 'p1'; DELETE FROM entries WHERE id = 'e1';",
        )
        .unwrap();
        /* Both deletions committed, but a scanner held the markers so the purge never finished */
        std::mem::forget(staged_folder);
        std::mem::forget(staged_file);
        assert_eq!(trash_entry_count(&vault), 4);

        recover_vault_trash(&vault, &conn);
        assert!(!folder.exists());
        assert!(!file.exists());
        assert!(staged_paths.iter().all(|path| !path.exists()));
        assert!(!vault_trash_dir(&vault).exists());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn startup_recovery_restores_items_whose_database_change_never_committed() {
        let (sandbox, vault) = sandbox_vault("recover");
        let alpha = vault.join("projects").join("alpha");
        fs::create_dir_all(alpha.join("kanban")).unwrap();
        fs::write(alpha.join("kanban").join("task_01.json"), "{}").unwrap();
        let beta = vault.join("projects").join("beta");
        let category = beta.join("general");
        fs::create_dir_all(&category).unwrap();
        fs::write(category.join("category.json"), "{}").unwrap();
        let entry_file = beta.join("entry_01.md");
        fs::write(&entry_file, "# Entry\n").unwrap();
        let task_file = beta.join("task_02.json");
        fs::write(&task_file, "{\"id\":2}").unwrap();

        /* Another letter case and forward slashes still reference the same folder */
        let alpha_spelling = text(&alpha).to_ascii_uppercase().replace('\\', "/");
        let conn = index_with(
            &[&alpha_spelling],
            &[text(&category)],
            &[text(&entry_file)],
            &[text(&task_file)],
        );

        /* Simulate a crash between staging and the database commit */
        let staged = vec![
            stage_removal(&vault, &alpha).unwrap().unwrap(),
            stage_removal(&vault, &category).unwrap().unwrap(),
            stage_file_removal(&vault, &entry_file).unwrap().unwrap(),
            stage_file_removal(&vault, &task_file).unwrap().unwrap(),
        ];
        assert!(!alpha.exists() && !category.exists());
        assert!(!entry_file.exists() && !task_file.exists());
        assert_eq!(trash_entry_count(&vault), 8);
        staged.into_iter().for_each(std::mem::forget);

        recover_vault_trash(&vault, &conn);
        assert_eq!(
            fs::read_to_string(alpha.join("kanban").join("task_01.json")).unwrap(),
            "{}"
        );
        assert_eq!(fs::read_to_string(category.join("category.json")).unwrap(), "{}");
        assert_eq!(fs::read_to_string(&entry_file).unwrap(), "# Entry\n");
        assert_eq!(fs::read_to_string(&task_file).unwrap(), "{\"id\":2}");
        assert!(!vault_trash_dir(&vault).exists());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn startup_recovery_keeps_items_it_cannot_restore_safely() {
        let (sandbox, vault) = sandbox_vault("keep");
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let stolen = outside.join("stolen.md");
        let folder = vault.join("projects").join("alpha");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("old.md"), "old").unwrap();
        let entries_dir = vault.join("projects").join("gamma").join("entries");
        fs::create_dir_all(&entries_dir).unwrap();
        let entry_file = entries_dir.join("entry_01.md");
        fs::write(&entry_file, "gamma").unwrap();
        let file = vault.join("projects").join("beta.md");
        fs::write(&file, "beta").unwrap();
        /* Every origin is still referenced, so none of these deletions committed */
        let conn = index_with(
            &[text(&folder)],
            &[],
            &[text(&entry_file), text(&file)],
            &[text(&stolen)],
        );

        /* The original location was taken again before the restart */
        let staged_folder = stage_removal(&vault, &folder).unwrap().unwrap();
        let staged_folder_path = staged_folder.staged_path().to_path_buf();
        std::mem::forget(staged_folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("new.md"), "new").unwrap();

        /* The parent folder of the original location is gone */
        let staged_entry = stage_file_removal(&vault, &entry_file).unwrap().unwrap();
        let staged_entry_path = staged_entry.staged_path().to_path_buf();
        std::mem::forget(staged_entry);
        fs::remove_dir(&entries_dir).unwrap();

        /* A tampered marker points outside the vault */
        let staged_file = stage_file_removal(&vault, &file).unwrap().unwrap();
        let staged_file_path = staged_file.staged_path().to_path_buf();
        let marker = staged_file_path.with_file_name(format!(
            "{}.origin",
            &staged_file_path.file_name().unwrap().to_string_lossy()[..STAGE_ID_LEN]
        ));
        fs::write(&marker, stolen.to_string_lossy().as_bytes()).unwrap();
        std::mem::forget(staged_file);

        recover_vault_trash(&vault, &conn);
        assert_eq!(fs::read_to_string(folder.join("new.md")).unwrap(), "new");
        assert!(!folder.join("old.md").exists());
        assert!(staged_folder_path.join("old.md").is_file());
        assert!(staged_entry_path.is_file());
        assert!(!entries_dir.exists());
        assert!(staged_file_path.is_file());
        assert!(!stolen.exists());
        assert!(!file.exists());
        assert_eq!(trash_entry_count(&vault), 6);

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn startup_recovery_leaves_foreign_entries_and_other_trash_folders_alone() {
        let (sandbox, vault) = sandbox_vault("foreign");
        let id = "3c".repeat(16);
        let alpha = vault.join("projects").join("alpha");
        let conn = index_with(&[], &[], &[], &[]);

        /* Obsidian keeps deleted notes in <vault>\.trash: nothing in there is touched, not even
        names that look like staged items */
        let other_trash = vault.join(".trash");
        fs::create_dir_all(other_trash.join("Daily notes")).unwrap();
        fs::write(other_trash.join("Daily notes").join("2026-11-02.md"), "daily").unwrap();
        fs::write(other_trash.join("Meeting 2026-11-02.md"), "meeting").unwrap();
        fs::create_dir_all(other_trash.join(format!("{id}_alpha"))).unwrap();
        fs::write(
            other_trash.join(format!("{id}.origin")),
            alpha.to_string_lossy().as_bytes(),
        )
        .unwrap();

        /* Inside the app's own trash names it never writes survive as well */
        let trash = vault_trash_dir(&vault);
        fs::create_dir_all(trash.join("Notes")).unwrap();
        fs::write(trash.join("Notes").join("keep.md"), "keep").unwrap();
        fs::write(trash.join("unknown_leftover.md"), "keep").unwrap();
        fs::write(trash.join(format!("{}_alpha", "3C".repeat(16))), "keep").unwrap();
        fs::write(trash.join(format!("{id}.origin.bak")), "keep").unwrap();

        recover_vault_trash(&vault, &conn);
        assert_eq!(
            fs::read_to_string(other_trash.join("Daily notes").join("2026-11-02.md")).unwrap(),
            "daily"
        );
        assert_eq!(
            fs::read_to_string(other_trash.join("Meeting 2026-11-02.md")).unwrap(),
            "meeting"
        );
        assert!(other_trash.join(format!("{id}_alpha")).is_dir());
        assert!(other_trash.join(format!("{id}.origin")).is_file());
        assert_eq!(fs::read_dir(&other_trash).unwrap().count(), 4);
        assert!(trash.join("Notes").join("keep.md").is_file());
        assert_eq!(trash_entry_count(&vault), 4);
        assert!(!alpha.exists());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn matches_stored_paths_regardless_of_case_separators_and_prefix() {
        let key = path_match_key(r"C:\Users\Mia\Vault\projects\Alpha");
        assert_eq!(key, r"c:\users\mia\vault\projects\alpha");
        for spelling in [
            "c:/users/mia/vault/projects/alpha",
            r"C:\USERS\MIA\VAULT\PROJECTS\ALPHA\",
            r"\\?\C:\Users\Mia\Vault\projects\Alpha",
        ] {
            assert_eq!(path_match_key(spelling), key, "{spelling}");
        }
        assert_eq!(
            path_match_key(r"\\?\UNC\NAS\Share\Vault\x.md"),
            path_match_key(r"\\nas\share\vault\X.md")
        );
        assert_ne!(
            path_match_key(r"C:\Vault\projects\alpha2"),
            path_match_key(r"C:\Vault\projects\alpha")
        );
        assert_eq!(
            path_match_key(r"C:\Vault\Ärger\Öl.md"),
            path_match_key(r"c:\vault\ärger\öl.md")
        );
    }

    #[test]
    fn parses_only_names_the_trash_itself_writes() {
        let id = "0123456789abcdef0123456789abcdef";
        assert!(matches!(
            parse_trash_entry_name(&format!("{id}_alpha")),
            Some(TrashEntryName::Staged(found)) if found == id
        ));
        assert!(matches!(
            parse_trash_entry_name(&format!("{id}.origin")),
            Some(TrashEntryName::Marker(found)) if found == id
        ));
        assert!(parse_trash_entry_name(&format!("{id}_")).is_none());
        assert!(parse_trash_entry_name(&format!("{id}.origin.bak")).is_none());
        assert!(parse_trash_entry_name("0f0f_alpha").is_none());
        assert!(parse_trash_entry_name("zz23456789abcdef0123456789abcdef_alpha").is_none());
        /* Simple UUIDs are lowercase, so an uppercase id was written by someone else */
        assert!(parse_trash_entry_name("0123456789ABCDEF0123456789abcdef_alpha").is_none());
        assert!(parse_trash_entry_name("0123456789ABCDEF0123456789abcdef.origin").is_none());
        /* Multi byte characters inside the id range must not panic */
        assert!(parse_trash_entry_name("ÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄÄ_alpha").is_none());
        assert!(parse_trash_entry_name("0123456789abcdef0123456789abcdeÄ_alpha").is_none());
    }

    #[test]
    fn in_use_errors_mention_the_own_backup_only_for_folders() {
        let (sandbox, vault) = sandbox_vault("inuse");
        let folder = vault.join("projects").join("alpha");
        fs::create_dir_all(&folder).unwrap();
        let file = vault.join("projects").join("beta.md");
        fs::write(&file, "beta").unwrap();
        let denied = io::Error::from_raw_os_error(ERROR_ACCESS_DENIED);

        let folder_msg = in_use_message(&folder, &denied);
        assert!(folder_msg.starts_with(&folder.display().to_string()), "{folder_msg}");
        assert!(folder_msg.contains("running SaveThePlan backup"), "{folder_msg}");
        assert!(folder_msg.contains("wait for the backup to finish"), "{folder_msg}");
        let file_msg = in_use_message(&file, &denied);
        assert!(file_msg.contains("in use by another program"), "{file_msg}");
        assert!(!file_msg.contains("backup"), "{file_msg}");

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn startup_recovery_leaves_items_whose_marker_cannot_be_read() {
        use std::os::windows::fs::OpenOptionsExt;

        let (sandbox, vault) = sandbox_vault("busy");
        let folder = vault.join("projects").join("alpha");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.md"), "a").unwrap();
        let conn = index_with(&[], &[], &[], &[]);
        let staged = stage_removal(&vault, &folder).unwrap().unwrap();
        let staged_path = staged.staged_path().to_path_buf();
        std::mem::forget(staged);
        let marker = staged_path.with_file_name(format!(
            "{}.origin",
            &staged_path.file_name().unwrap().to_string_lossy()[..STAGE_ID_LEN]
        ));

        /* A scanner holds the marker: without its origin the item cannot be judged yet */
        let exclusive = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&marker)
            .unwrap();
        recover_vault_trash(&vault, &conn);
        drop(exclusive);
        assert!(staged_path.join("a.md").is_file());
        assert!(marker.is_file());
        assert!(!folder.exists());

        /* Once the marker is readable the empty index shows that the deletion committed */
        recover_vault_trash(&vault, &conn);
        assert!(!staged_path.exists());
        assert!(!vault_trash_dir(&vault).exists());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn rollback_restores_the_staged_item_and_keeps_the_cause() {
        let (sandbox, vault) = sandbox_vault("rollback");
        let file = vault.join("projects").join("task_01.json");
        fs::write(&file, "{}").unwrap();

        let staged = stage_removal(&vault, &file).unwrap();
        let err =
            rollback_staged_removal(staged, AppError::Database("simulated failure".to_string()));
        assert!(matches!(err, AppError::Database(_)));
        assert_eq!(fs::read_to_string(&file).unwrap(), "{}");

        let untouched = rollback_staged_removal(None, AppError::Database("x".to_string()));
        assert!(matches!(untouched, AppError::Database(_)));

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn reports_files_locked_by_other_programs_as_in_use() {
        use std::os::windows::fs::OpenOptionsExt;

        let (sandbox, vault) = sandbox_vault("locked");
        let file = vault.join("projects").join("locked.md");
        fs::write(&file, "busy").unwrap();
        let exclusive = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&file)
            .unwrap();

        match stage_removal(&vault, &file) {
            Err(AppError::Storage(msg)) => {
                assert!(msg.contains("in use by another program"), "{msg}");
            }
            other => panic!("expected an in use storage error, got {other:?}"),
        }
        drop(exclusive);
        assert_eq!(fs::read_to_string(&file).unwrap(), "busy");
        assert_eq!(trash_entry_count(&vault), 0);

        let _ = fs::remove_dir_all(&sandbox);
    }
}

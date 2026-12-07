// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Removal of decoy workspace files. Deletes exactly the files the generators of this crate write
//! (plus SQLite side files and leftover atomic write temp files next to them), never descends into
//! or deletes a junction or symbolic link found in place of a generated folder or file, and
//! removes a folder only when it is empty afterwards, so anything the user put into a decoy
//! workspace survives. The claim lock file is deleted last, so a failed removal can be retried.

use crate::session_stream::{EVENTS_JSONL_FILE, RUNTIME_LOG_FILE};
use crate::state_store::{SESSION_LEDGER_DB_FILE, VECTOR_STORE_DB_FILE};
use crate::workspace_seed::{
    ATOMIC_TEMP_FILE_PREFIX, LOGS_DIR, MEMORY_DIR, MODELS_DIR, MODEL_MANIFEST_FILE, PROMPTS_DIR,
    SUPERVISOR_LOCK_FILE, SYSTEM_DIRECTIVE_FILE, WORKSPACE_CONFIG_FILE,
};
use crate::SentinelError;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// How a generated file is written, which decides the leftovers that may sit next to it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WriteKind {
    /// Written by `write_flushed_atomic_file`, which can leave `.node_atomic_*` temp files.
    Atomic,
    /// SQLite database written by rusqlite, which can leave `-journal`, `-wal` and `-shm` files.
    Sqlite,
}

struct GeneratedFolder {
    name: &'static str,
    kind: WriteKind,
    files: &'static [&'static str],
}

/// The sub-folders the generators create and the files they write into each of them. The
/// workspace root additionally holds the claim lock file and the workspace config file, both
/// written atomically.
const GENERATED_FOLDERS: [GeneratedFolder; 4] = [
    GeneratedFolder {
        name: MEMORY_DIR,
        kind: WriteKind::Sqlite,
        files: &[VECTOR_STORE_DB_FILE, SESSION_LEDGER_DB_FILE],
    },
    GeneratedFolder {
        name: LOGS_DIR,
        kind: WriteKind::Atomic,
        files: &[EVENTS_JSONL_FILE, RUNTIME_LOG_FILE],
    },
    GeneratedFolder {
        name: MODELS_DIR,
        kind: WriteKind::Atomic,
        files: &[MODEL_MANIFEST_FILE],
    },
    GeneratedFolder {
        name: PROMPTS_DIR,
        kind: WriteKind::Atomic,
        files: &[SYSTEM_DIRECTIVE_FILE],
    },
];

const SQLITE_SIDE_FILE_SUFFIXES: [&str; 3] = ["-journal", "-wal", "-shm"];

/// Deletes the generated files of the decoy workspace in `target_dir`, then every generated
/// sub-folder that is empty, then `target_dir` itself if it is empty. Returns an error as soon as
/// a generated file cannot be deleted (for example because another program holds it open).
pub(crate) fn remove_generated_workspace_files(target_dir: &Path) -> Result<(), SentinelError> {
    for folder in &GENERATED_FOLDERS {
        let dir = target_dir.join(folder.name);
        /* A junction, symbolic link or file found in place of a generated folder is neither
         * followed nor deleted */
        if !is_plain_directory(&dir)? {
            continue;
        }
        for file_name in folder.files {
            remove_generated_file(&dir.join(file_name))?;
            if folder.kind == WriteKind::Sqlite {
                for suffix in SQLITE_SIDE_FILE_SUFFIXES {
                    remove_generated_file(&dir.join(format!("{file_name}{suffix}")))?;
                }
            }
        }
        if folder.kind == WriteKind::Atomic {
            remove_atomic_temp_files(&dir)?;
        }
    }

    remove_generated_file(&target_dir.join(WORKSPACE_CONFIG_FILE))?;
    remove_atomic_temp_files(target_dir)?;
    /* Deleted last: until every other generated file is gone the claim lock keeps identifying
     * the workspace, so a removal that failed above can simply be retried */
    remove_generated_file(&target_dir.join(SUPERVISOR_LOCK_FILE))?;

    for folder in &GENERATED_FOLDERS {
        remove_folder_if_empty(&target_dir.join(folder.name));
    }
    remove_folder_if_empty(target_dir);
    Ok(())
}

/// Refuses a decoy workspace in which a generated folder or file has been replaced by a
/// junction, a symbolic link or another kind of entry, so a refresh never writes through it.
pub(crate) fn ensure_generated_entries_are_plain(target_dir: &Path) -> Result<(), SentinelError> {
    let mut expected: Vec<(PathBuf, bool)> = vec![
        (target_dir.join(SUPERVISOR_LOCK_FILE), false),
        (target_dir.join(WORKSPACE_CONFIG_FILE), false),
    ];
    for folder in &GENERATED_FOLDERS {
        let dir = target_dir.join(folder.name);
        expected.push((dir.clone(), true));
        expected.extend(folder.files.iter().map(|name| (dir.join(name), false)));
    }

    for (path, is_folder) in expected {
        let file_type = match fs::symlink_metadata(&path) {
            Ok(meta) => meta.file_type(),
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => {
                return Err(SentinelError::Io(format!(
                    "Unable to inspect decoy workspace entry {}: {err}",
                    path.display()
                )));
            }
        };
        let is_plain = if is_folder {
            file_type.is_dir()
        } else {
            file_type.is_file()
        };
        if !is_plain {
            return Err(SentinelError::Validation(format!(
                "{} is no longer a plain {} (a junction, symbolic link or other entry was put in its place), so the decoy workspace was not refreshed",
                path.display(),
                if is_folder { "folder" } else { "file" }
            )));
        }
    }
    Ok(())
}

/// True for a real directory; false when nothing is there or when the entry is a junction, a
/// symbolic link or a file (`symlink_metadata` never follows the last path component).
fn is_plain_directory(path: &Path) -> Result<bool, SentinelError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.file_type().is_dir()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(SentinelError::Io(format!(
            "Unable to inspect decoy workspace folder {}: {err}",
            path.display()
        ))),
    }
}

/// Deletes one generated file. A missing file is fine; a folder, junction or symbolic link found
/// under a generated name was not written by the generators and stays untouched.
fn remove_generated_file(path: &Path) -> Result<(), SentinelError> {
    let is_plain_file = match fs::symlink_metadata(path) {
        Ok(meta) => meta.file_type().is_file(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(undeletable_file_error(path, &err)),
    };
    if !is_plain_file {
        return Ok(());
    }
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(undeletable_file_error(path, &err)),
    }
}

fn undeletable_file_error(path: &Path, err: &io::Error) -> SentinelError {
    SentinelError::Io(format!(
        "Unable to delete decoy file {} ({err}). Close any program that uses it and remove the decoy workspace again; it stays registered until then",
        path.display()
    ))
}

/// Deletes the temp files a crashed or failed `write_flushed_atomic_file` left in `dir`.
fn remove_atomic_temp_files(dir: &Path) -> Result<(), SentinelError> {
    let list_error = |err: io::Error| {
        SentinelError::Io(format!(
            "Unable to list decoy workspace folder {}: {err}",
            dir.display()
        ))
    };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(list_error(err)),
    };

    let mut leftovers = Vec::new();
    for entry in entries {
        let entry = entry.map_err(list_error)?;
        if is_atomic_temp_file_name(&entry.file_name()) {
            leftovers.push(entry.path());
        }
    }
    for path in leftovers {
        remove_generated_file(&path)?;
    }
    Ok(())
}

/// Matches exactly the temp names `write_flushed_atomic_file` uses: the prefix followed by a
/// simple UUID (32 lowercase hex digits).
fn is_atomic_temp_file_name(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|name| name.strip_prefix(ATOMIC_TEMP_FILE_PREFIX))
        .is_some_and(|suffix| {
            suffix.len() == 32
                && suffix
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
}

/// Removes `dir` only when it is a plain directory that is empty. `remove_dir` refuses folders
/// that still hold anything, which is what keeps user files and planted links in place; any other
/// failure leaves an empty folder behind, which is harmless once the generated files are gone.
fn remove_folder_if_empty(dir: &Path) {
    if matches!(is_plain_directory(dir), Ok(true)) {
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn atomic_temp_names_match_only_the_generated_pattern() {
        let generated = format!("{ATOMIC_TEMP_FILE_PREFIX}{}", Uuid::new_v4().simple());
        assert!(is_atomic_temp_file_name(OsStr::new(&generated)));
        assert!(is_atomic_temp_file_name(OsStr::new(
            ".node_atomic_0123456789abcdef0123456789abcdef"
        )));

        for user_name in [
            ".node_atomic_",
            ".node_atomic_notes.txt",
            ".node_atomic_0123456789abcdef0123456789abcde",
            ".node_atomic_0123456789abcdef0123456789abcdef0",
            ".node_atomic_0123456789ABCDEF0123456789ABCDEF",
            "node_atomic_0123456789abcdef0123456789abcdef",
            ".NODE_ATOMIC_0123456789abcdef0123456789abcdef",
            "supervisor_runtime.log",
        ] {
            assert!(
                !is_atomic_temp_file_name(OsStr::new(user_name)),
                "{user_name}"
            );
        }
    }

    #[test]
    fn manifest_names_match_the_generated_layout() {
        let names: Vec<String> = GENERATED_FOLDERS
            .iter()
            .flat_map(|folder| {
                folder
                    .files
                    .iter()
                    .map(move |file| format!("{}/{file}", folder.name))
            })
            .collect();
        assert_eq!(
            names,
            [
                "memory/vector_store.db",
                "memory/session_ledger.db",
                "logs/supervisor_events.jsonl",
                "logs/supervisor_runtime.log",
                "models/vector_index_manifest.json",
                "prompts/system_directive.md",
            ]
        );
        assert_eq!(SUPERVISOR_LOCK_FILE, ".supervisor_claim.lock");
        assert_eq!(WORKSPACE_CONFIG_FILE, "cortex_workspace.json");
    }
}

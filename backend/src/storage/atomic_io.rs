// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Crash safe atomic file writes on Windows using flushed temporary files and MoveFileExW.
//! Raw Win32 path arguments are passed in verbatim (`\\?\`) form: neither the app nor the test
//! binaries declare `longPathAware`, so plain paths fail beyond MAX_PATH (259 characters).

use crate::error::AppError;
use std::fs::{self, File};
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::thread;
use std::time::Duration;
use uuid::Uuid;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

const REPLACE_ATTEMPTS: u64 = 6;
const REPLACE_RETRY_STEP_MS: u64 = 25;

/* ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32) and ERROR_LOCK_VIOLATION (33) as the
HRESULT that windows-rs reports (FACILITY_WIN32) */
fn is_transient_in_use_error(err: &windows::core::Error) -> bool {
    let hresult = err.code().0 as u32;
    let is_win32_facility = (hresult >> 16) & 0x1FFF == 7;
    is_win32_facility && matches!(hresult & 0xFFFF, 5 | 32 | 33)
}

/// Startup sweep over the regular files below the vault's `projects`, `attachments` and `notes` folders
/// (no link is followed). It removes temporary files that an interrupted atomic write or
/// attachment copy left behind, only names these writers generate (`.<name>.<uuid>.tmp`,
/// `.copy_<uuid>.tmp`), and clears the read-only flag that files copied back from a backup
/// snapshot carry (snapshot files are read-only), which would make every later save of them
/// fail. It runs while the vault lock is held, so no other process writes there. Failures are
/// ignored; the next start tries again. Returns the number of temporary files removed.
#[allow(clippy::permissions_set_readonly_false)]
pub fn sweep_vault_files_at_startup(vault_root: &Path) -> usize {
    let mut removed = 0;
    for sub in ["projects", "attachments", "notes"] {
        let dir = vault_root.join(sub);
        for entry in walkdir::WalkDir::new(&dir)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let is_ours = entry
                .file_name()
                .to_str()
                .is_some_and(is_generated_temp_file_name);
            if is_ours {
                if fs::remove_file(entry.path()).is_ok() {
                    removed += 1;
                }
                continue;
            }
            /* On Windows this clears FILE_ATTRIBUTE_READONLY and nothing else */
            if let Ok(meta) = entry.metadata() {
                let mut perms = meta.permissions();
                if perms.readonly() {
                    perms.set_readonly(false);
                    let _ = fs::set_permissions(entry.path(), perms);
                }
            }
        }
    }
    removed
}

fn is_generated_temp_file_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".tmp") else {
        return false;
    };
    if let Some(id) = stem.strip_prefix(".copy_") {
        return Uuid::parse_str(id).is_ok();
    }
    stem.starts_with('.')
        && stem
            .rsplit_once('.')
            .is_some_and(|(head, id)| head.len() > 1 && Uuid::parse_str(id).is_ok())
}

pub fn write_string_atomically(target_path: &Path, contents: &str) -> Result<(), AppError> {
    write_bytes_atomically(target_path, contents.as_bytes())
}

pub fn write_bytes_atomically(target_path: &Path, contents: &[u8]) -> Result<(), AppError> {
    let parent_dir = target_path.parent().ok_or_else(|| {
        AppError::Storage("Target file path must have a valid parent directory".to_string())
    })?;

    fs::create_dir_all(parent_dir)?;

    let file_stem = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("vault_entry");
    let temp_path = parent_dir.join(format!(".{file_stem}.{}.tmp", Uuid::new_v4()));
    let src_wide = verbatim_wide_path(&temp_path)?;
    let dst_wide = verbatim_wide_path(target_path)?;

    {
        let mut temp_file = File::create(&temp_path)?;
        temp_file.write_all(contents)?;
        temp_file.sync_all()?;
    }

    /* A virus scanner or the search indexer often holds a file that was just written for a few
    milliseconds without delete sharing: the swap is retried briefly before it counts as failed */
    let mut attempt: u64 = 1;
    let replace_result = loop {
        // SAFETY: both buffers are NUL terminated UTF-16 paths built by verbatim_wide_path and
        // stay alive for the whole call; MoveFileExW only reads them.
        let result = unsafe {
            MoveFileExW(
                PCWSTR(src_wide.as_ptr()),
                PCWSTR(dst_wide.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        match result {
            Err(win_err) if attempt < REPLACE_ATTEMPTS && is_transient_in_use_error(&win_err) => {
                thread::sleep(Duration::from_millis(REPLACE_RETRY_STEP_MS * attempt));
                attempt += 1;
            }
            other => break other,
        }
    };

    if let Err(win_err) = replace_result {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::Storage(format!(
            "Atomic file replacement failed: {win_err}"
        )));
    }

    Ok(())
}

/// NUL terminated UTF-16 form of `path` for raw Win32 file APIs such as MoveFileExW that are
/// limited to MAX_PATH unless the path is verbatim. The path is made absolute first
/// (GetFullPathNameW turns `/` into `\` and resolves `.` and `..` exactly like the plain Win32
/// call would), then `C:\dir` becomes `\\?\C:\dir` and `\\server\share\dir` becomes
/// `\\?\UNC\server\share\dir`. Paths that are already verbatim (`\\?\`, `\??\`) are kept as they
/// are; a NUL character is refused because the API would silently cut the path there.
/* std::path::absolute is stable since Rust 1.79; tauri 2.12 already requires Rust 1.90 */
#[allow(clippy::incompatible_msrv)]
pub fn verbatim_wide_path(path: &Path) -> Result<Vec<u16>, AppError> {
    let raw: Vec<u16> = path.as_os_str().encode_wide().collect();
    if raw.contains(&0) {
        return Err(AppError::Storage(format!(
            "Path contains a NUL character: {}",
            path.display()
        )));
    }

    let mut wide = if has_verbatim_prefix(&raw) {
        raw
    } else {
        let absolute = std::path::absolute(path).map_err(|err| {
            AppError::Storage(format!("Unable to resolve {}: {err}", path.display()))
        })?;
        verbatim_form(&absolute.as_os_str().encode_wide().collect::<Vec<u16>>())
    };
    wide.push(0);
    Ok(wide)
}

const WIDE_SEP: u16 = b'\\' as u16;
const WIDE_ALT_SEP: u16 = b'/' as u16;
const WIDE_QUERY: u16 = b'?' as u16;
const WIDE_COLON: u16 = b':' as u16;
const WIDE_DOT: u16 = b'.' as u16;

/* `\\?\` and the NT form `\??\`, spelled with backslashes only */
fn has_verbatim_prefix(wide: &[u16]) -> bool {
    matches!(
        wide,
        [WIDE_SEP, WIDE_SEP, WIDE_QUERY, WIDE_SEP, ..]
            | [WIDE_SEP, WIDE_QUERY, WIDE_QUERY, WIDE_SEP, ..]
    )
}

/* Verbatim spelling of an absolute path; anything that is not a drive or UNC path is kept */
fn verbatim_form(absolute: &[u16]) -> Vec<u16> {
    if has_verbatim_prefix(absolute) {
        return absolute.to_vec();
    }
    let unified: Vec<u16> = absolute
        .iter()
        .map(|&unit| if unit == WIDE_ALT_SEP { WIDE_SEP } else { unit })
        .collect();

    let (prefix, rest): (&str, &[u16]) = match unified.as_slice() {
        [drive, WIDE_COLON, WIDE_SEP, ..]
            if u8::try_from(*drive).is_ok_and(|byte| byte.is_ascii_alphabetic()) =>
        {
            (r"\\?\", &unified)
        }
        /* Device namespace paths, and `//?/` spellings that GetFullPathNameW already rewrote */
        [WIDE_SEP, WIDE_SEP, WIDE_DOT | WIDE_QUERY, WIDE_SEP, ..] => ("", &unified),
        [WIDE_SEP, WIDE_SEP, share @ ..] => (r"\\?\UNC\", share),
        _ => ("", &unified),
    };
    prefix.encode_utf16().chain(rest.iter().copied()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn recognizes_only_generated_temp_file_names() {
        let id = Uuid::new_v4();
        assert!(is_generated_temp_file_name(&format!(".overview.md.{id}.tmp")));
        assert!(is_generated_temp_file_name(&format!(".copy_{id}.tmp")));
        for kept in [
            "notes.tmp".to_string(),
            format!("{id}.tmp"),
            format!("..{id}.tmp"),
            ".overview.md.not-a-uuid.tmp".to_string(),
            format!(".overview.md.{id}.tmp.bak"),
        ] {
            assert!(!is_generated_temp_file_name(&kept), "{kept}");
        }
    }

    #[test]
    fn writes_and_replaces_files_atomically() {
        let dir = env::temp_dir().join(format!("stp_atomic_test_{}", Uuid::new_v4()));
        let target = dir.join("sample.json");

        write_string_atomically(&target, r#"{"step":1}"#).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"step":1}"#);

        write_string_atomically(&target, r#"{"step":2}"#).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"step":2}"#);

        let leftover_temps: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftover_temps.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    fn verbatim_text(raw: &str) -> String {
        let wide = verbatim_wide_path(Path::new(raw)).unwrap();
        let (terminator, body) = wide.split_last().unwrap();
        assert_eq!(*terminator, 0, "the wide path must end with a NUL");
        assert!(!body.contains(&0), "no NUL may come before the terminator");
        String::from_utf16(body).unwrap()
    }

    #[test]
    fn verbatim_wide_paths_cover_drive_and_unc_paths() {
        assert_eq!(
            verbatim_text(r"C:\Users\me\vault\entry.md"),
            r"\\?\C:\Users\me\vault\entry.md"
        );
        assert_eq!(
            verbatim_text(r"D:\Vault\.\projects\..\index\savetheplan.db"),
            r"\\?\D:\Vault\index\savetheplan.db"
        );
        assert_eq!(
            verbatim_text(r"\\server\share\vault\entry.md"),
            r"\\?\UNC\server\share\vault\entry.md"
        );
    }

    #[test]
    fn verbatim_wide_paths_unify_forward_slashes() {
        assert_eq!(
            verbatim_text("C:/Users/me/vault/entry.md"),
            r"\\?\C:\Users\me\vault\entry.md"
        );
        assert_eq!(
            verbatim_text(r"C:\Users/me\vault/entry.md"),
            r"\\?\C:\Users\me\vault\entry.md"
        );
        assert_eq!(
            verbatim_text("//server/share/vault/entry.md"),
            r"\\?\UNC\server\share\vault\entry.md"
        );
    }

    #[test]
    fn verbatim_wide_paths_keep_verbatim_input() {
        for raw in [
            r"\\?\C:\Users\me\vault\entry.md",
            r"\\?\UNC\server\share\vault\entry.md",
            r"\??\C:\Users\me\vault\entry.md",
            r"\\?\C:\verbatim\..\stays literal",
        ] {
            assert_eq!(verbatim_text(raw), raw);
        }
    }

    #[test]
    fn verbatim_wide_paths_resolve_relative_input() {
        let cwd = env::current_dir().unwrap().to_string_lossy().to_string();
        let expected = format!(r"{}\entry.md", cwd.trim_end_matches('\\'));
        let resolved = verbatim_text(r"nested\..\entry.md");
        if cwd.as_bytes().get(1) == Some(&b':') {
            assert_eq!(resolved, format!(r"\\?\{expected}"));
        } else {
            assert!(resolved.starts_with(r"\\?\"), "{resolved}");
            assert!(resolved.ends_with(r"\entry.md"), "{resolved}");
            assert!(!resolved.contains(r"\nested\"), "{resolved}");
        }
    }

    #[test]
    fn verbatim_wide_paths_refuse_nul_characters() {
        for raw in ["C:\\vault\\entry\0.md", "\\\\?\\C:\\vault\\entry\0.md"] {
            assert!(matches!(
                verbatim_wide_path(Path::new(raw)),
                Err(AppError::Storage(_))
            ));
        }
    }

    #[test]
    fn replaces_and_copies_files_beyond_max_path() {
        /* Deliberately deeper than MAX_PATH; the test binary is not long path aware */
        let sandbox = env::temp_dir().join(format!(
            "stp_long_{}",
            &Uuid::new_v4().simple().to_string()[..12]
        ));
        let deep_dir = (0..5).fold(sandbox.clone(), |dir, level| {
            dir.join(format!("{level}_{}", "d".repeat(56)))
        });
        let target = deep_dir.join("entry.md");
        assert!(target.as_os_str().len() > 300);

        write_string_atomically(&target, "first").unwrap();
        write_string_atomically(&target, "second").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "second");

        let copied = deep_dir.join("copied.md");
        crate::backup::snapshot_engine::copy_file_flushed_atomic(&target, &copied).unwrap();
        assert_eq!(fs::read_to_string(&copied).unwrap(), "second");

        let leftover_temps = fs::read_dir(&deep_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftover_temps, 0);

        let _ = fs::remove_dir_all(&sandbox);
    }
}

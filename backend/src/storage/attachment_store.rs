// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Atomic local file attachment copying, streaming BLAKE3 hashing, and per project deduplication.

use crate::domain::models::StagedAttachment;
use crate::error::AppError;
use crate::storage::path_safety::ensure_inside_vault_projects;
use crate::storage::vault_layout::{
    project_assets_dir, project_attachments_dir, sanitize_windows_filename,
};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

const STREAM_CHUNK_BYTES: usize = 65_536;

pub fn compute_file_blake3_and_size(path: &Path) -> Result<(String, u64), AppError> {
    let mut file = File::open(path).map_err(|err| {
        AppError::Storage(format!(
            "Unable to open source file {}: {err}",
            path.display()
        ))
    })?;

    let mut hasher = blake3::Hasher::new();
    let mut total_bytes: u64 = 0;
    let mut buf = vec![0u8; STREAM_CHUNK_BYTES];

    loop {
        let read_count = file.read(&mut buf)?;
        if read_count == 0 {
            break;
        }
        hasher.update(&buf[..read_count]);
        total_bytes += read_count as u64;
    }

    Ok((hasher.finalize().to_hex().to_string(), total_bytes))
}

/// Copies an attachment into the project's `attachments` folder, reusing an identical blob. The
/// folder and the blob path derive from the stored project folder and must lie below
/// `<vault_root>\projects`, checked before anything is created or copied.
pub fn store_project_attachment(
    vault_root: &Path,
    project_vault_dir: &Path,
    source_file_path: &Path,
) -> Result<StagedAttachment, AppError> {
    let meta = fs::metadata(source_file_path).map_err(|err| {
        AppError::Validation(format!(
            "Attachment file does not exist or cannot be read: {err}"
        ))
    })?;

    if !meta.is_file() {
        return Err(AppError::Validation(
            "Attachment path must point to a regular local file".to_string(),
        ));
    }

    let original_file_name = source_file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("attachment")
        .to_string();

    let (sanitized_file_name, extension) = sanitize_windows_filename(&original_file_name);
    let (blake3_hash, byte_size_u64) = compute_file_blake3_and_size(source_file_path)?;
    let byte_size = i64::try_from(byte_size_u64)
        .map_err(|_| AppError::Validation("Attachment file exceeds supported size".to_string()))?;

    let attachments_dir = project_attachments_dir(project_vault_dir);
    ensure_inside_vault_projects(vault_root, &attachments_dir)?;
    fs::create_dir_all(&attachments_dir)?;

    if let Some(existing_path) = find_existing_project_blob(&attachments_dir, &blake3_hash)? {
        return Ok(StagedAttachment {
            original_file_name,
            stored_vault_path: existing_path.to_string_lossy().to_string(),
            extension,
            byte_size,
            blake3_hash,
        });
    }

    let hash_prefix = &blake3_hash[..16];
    let dest_path = attachments_dir.join(format!("{hash_prefix}_{sanitized_file_name}"));
    ensure_inside_vault_projects(vault_root, &dest_path)?;
    copy_file_atomically(source_file_path, &dest_path, &blake3_hash, byte_size_u64)?;

    Ok(StagedAttachment {
        original_file_name,
        stored_vault_path: dest_path.to_string_lossy().to_string(),
        extension,
        byte_size,
        blake3_hash,
    })
}

/// Copies a custom project icon into the project's `assets` folder. The folder and the icon path
/// must lie below `<vault_root>\projects`, checked before anything is created or copied.
pub fn store_project_icon_image(
    vault_root: &Path,
    project_vault_dir: &Path,
    source_image_path: &Path,
) -> Result<PathBuf, AppError> {
    let meta = fs::metadata(source_image_path).map_err(|err| {
        AppError::Validation(format!("Project icon image cannot be read: {err}"))
    })?;

    if !meta.is_file() {
        return Err(AppError::Validation(
            "Project icon path must point to a regular local image file".to_string(),
        ));
    }

    let raw_name = source_image_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("icon.png");
    let (sanitized_name, _ext) = sanitize_windows_filename(raw_name);
    let (blake3_hash, byte_size) = compute_file_blake3_and_size(source_image_path)?;

    let assets_dir = project_assets_dir(project_vault_dir);
    let dest_path = assets_dir.join(format!("icon_{}_{sanitized_name}", &blake3_hash[..12]));
    ensure_inside_vault_projects(vault_root, &assets_dir)?;
    ensure_inside_vault_projects(vault_root, &dest_path)?;
    fs::create_dir_all(&assets_dir)?;

    if !dest_path.exists() {
        copy_file_atomically(source_image_path, &dest_path, &blake3_hash, byte_size)?;
    }

    Ok(dest_path)
}

/// Deletes a stored attachment blob or project icon, refusing any path that does not lie below
/// `<vault_root>\projects`.
pub fn delete_attachment_blob_if_exists(
    vault_root: &Path,
    stored_vault_path: &Path,
) -> Result<(), AppError> {
    ensure_inside_vault_projects(vault_root, stored_vault_path)?;
    if stored_vault_path.is_file() {
        fs::remove_file(stored_vault_path)?;
    }
    Ok(())
}

fn find_existing_project_blob(
    attachments_dir: &Path,
    expected_blake3: &str,
) -> Result<Option<PathBuf>, AppError> {
    let prefix = format!("{}_", &expected_blake3[..16]);
    if !attachments_dir.exists() {
        return Ok(None);
    }

    for entry_res in fs::read_dir(attachments_dir)? {
        let dir_entry = entry_res?;
        let fname = dir_entry.file_name();
        let fname_str = fname.to_string_lossy();
        if fname_str.starts_with(&prefix) && !fname_str.ends_with(".tmp") {
            let candidate_path = dir_entry.path();
            if candidate_path.is_file() {
                let (existing_hash, _) = compute_file_blake3_and_size(&candidate_path)?;
                if existing_hash == expected_blake3 {
                    return Ok(Some(candidate_path));
                }
            }
        }
    }

    Ok(None)
}

/// Copies `source_path` to `dest_path` through a temporary file and moves it into place only
/// when the bytes it copied hash to `expected_blake3` and `expected_size`, the values the
/// destination name was derived from. The source is read again for the copy, so a file that a
/// program changed or replaced in between is refused instead of stored under the hash of other
/// content.
fn copy_file_atomically(
    source_path: &Path,
    dest_path: &Path,
    expected_blake3: &str,
    expected_size: u64,
) -> Result<(), AppError> {
    let parent = dest_path.parent().ok_or_else(|| {
        AppError::Storage("Destination file path must have a parent folder".to_string())
    })?;
    fs::create_dir_all(parent)?;

    let temp_path = parent.join(format!(".copy_{}.tmp", Uuid::new_v4()));
    /* Verbatim paths, so the final move also works beyond MAX_PATH */
    let src_wide = crate::storage::atomic_io::verbatim_wide_path(&temp_path)?;
    let dst_wide = crate::storage::atomic_io::verbatim_wide_path(dest_path)?;
    let copied: Result<(String, u64), AppError> = (|| {
        let mut src = File::open(source_path)?;
        let mut dst = File::create(&temp_path)?;
        let mut hasher = blake3::Hasher::new();
        let mut total_bytes: u64 = 0;
        let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            dst.write_all(&buf[..n])?;
            total_bytes += n as u64;
        }
        dst.sync_all()?;
        Ok((hasher.finalize().to_hex().to_string(), total_bytes))
    })();
    let matches_expected = match copied {
        Ok((hash, size)) => hash == expected_blake3 && size == expected_size,
        Err(err) => {
            let _ = fs::remove_file(&temp_path);
            return Err(err);
        }
    };
    if !matches_expected {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::Validation(format!(
            "{} changed while SaveThePlan was adding it. Nothing was stored; please add the file again.",
            source_path.display()
        )));
    }

    // SAFETY: both buffers are NUL terminated UTF-16 paths built by verbatim_wide_path and stay
    // alive for the whole call; MoveFileExW only reads them.
    let move_res = unsafe {
        MoveFileExW(
            PCWSTR(src_wide.as_ptr()),
            PCWSTR(dst_wide.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };

    if let Err(err) = move_res {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::Storage(format!(
            "Atomic attachment copy failed: {err}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::atomic_io::write_string_atomically;
    use std::env;

    #[test]
    fn hashes_copies_and_deduplicates_identical_project_attachments() {
        let sandbox = env::temp_dir().join(format!("stp_attach_test_{}", Uuid::new_v4()));
        let source_dir = sandbox.join("incoming");
        let project_dir = sandbox.join("vault").join("projects").join("alpha");

        let file_a = source_dir.join("diagram_v1.svg");
        let file_b = source_dir.join("copy_of_diagram.svg");
        let payload = "<svg><rect width=\"100\" height=\"100\"/></svg>";

        write_string_atomically(&file_a, payload).unwrap();
        write_string_atomically(&file_b, payload).unwrap();

        let vault_root = sandbox.join("vault");
        let staged_first = store_project_attachment(&vault_root, &project_dir, &file_a).unwrap();
        let staged_second = store_project_attachment(&vault_root, &project_dir, &file_b).unwrap();

        assert_eq!(staged_first.blake3_hash, staged_second.blake3_hash);
        assert_eq!(
            staged_first.stored_vault_path,
            staged_second.stored_vault_path
        );
        assert_eq!(staged_first.original_file_name, "diagram_v1.svg");
        assert_eq!(staged_second.original_file_name, "copy_of_diagram.svg");

        let stored_files: Vec<_> = fs::read_dir(project_attachments_dir(&project_dir))
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(stored_files.len(), 1);

        let _ = fs::remove_dir_all(&sandbox);
    }
}

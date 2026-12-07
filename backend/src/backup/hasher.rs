// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Streaming BLAKE3 file and deterministic snapshot manifest hashing helpers.

use crate::domain::models::SnapshotManifestFileItem;
use crate::error::AppError;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const HASH_BUFFER_BYTES: usize = 65_536;

pub fn hash_file_blake3(path: &Path) -> Result<(String, u64), AppError> {
    let mut file = File::open(path).map_err(|err| {
        AppError::Storage(format!(
            "Failed to open file for BLAKE3 verification {}: {err}",
            path.display()
        ))
    })?;

    let mut hasher = blake3::Hasher::new();
    let mut total_bytes: u64 = 0;
    let mut buffer = vec![0u8; HASH_BUFFER_BYTES];

    loop {
        let read_len = file.read(&mut buffer)?;
        if read_len == 0 {
            break;
        }
        hasher.update(&buffer[..read_len]);
        total_bytes += read_len as u64;
    }

    Ok((hasher.finalize().to_hex().to_string(), total_bytes))
}

pub fn compute_manifest_blake3(items: &[SnapshotManifestFileItem]) -> String {
    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| a.relative_vault_path.cmp(&b.relative_vault_path));

    let mut hasher = blake3::Hasher::new();
    for item in &sorted {
        hasher.update(item.relative_vault_path.as_bytes());
        hasher.update(b"\n");
        hasher.update(item.blake3_hash.as_bytes());
        hasher.update(b"\n");
        hasher.update(item.byte_size.to_string().as_bytes());
        hasher.update(b"\n");
    }

    hasher.finalize().to_hex().to_string()
}

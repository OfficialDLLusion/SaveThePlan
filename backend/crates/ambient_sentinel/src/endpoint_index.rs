// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Private index of the deployed decoy workspaces (label, folder, node id, path hash), stored
//! inside the application configuration directory and never inside a decoy workspace.

use crate::SentinelError;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentinelEndpointRecord {
    pub node_id: String,
    pub label: String,
    pub target_path: String,
    pub normalized_key: String,
    pub target_path_hash: String,
    pub file_count: usize,
    pub deployed_at_ms: i64,
    pub last_refreshed_at_ms: i64,
}

pub fn load_sentinel_endpoints(
    index_file_path: &Path,
) -> Result<Vec<SentinelEndpointRecord>, SentinelError> {
    if !index_file_path.exists() {
        return Ok(Vec::new());
    }

    let raw = fs::read_to_string(index_file_path)?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }

    let records: Vec<SentinelEndpointRecord> = serde_json::from_str(&raw)?;
    Ok(records)
}

pub fn save_sentinel_endpoints(
    index_file_path: &Path,
    records: &[SentinelEndpointRecord],
) -> Result<(), SentinelError> {
    let parent = index_file_path.parent().ok_or_else(|| {
        SentinelError::Io("Decoy workspace index path has no parent folder".to_string())
    })?;
    fs::create_dir_all(parent)?;

    let payload = serde_json::to_vec_pretty(records)?;
    let temp_path = parent.join(format!(".endpoints_tmp_{}", Uuid::new_v4().simple()));
    {
        let mut file = File::create(&temp_path)?;
        file.write_all(&payload)?;
        file.sync_all()?;
    }

    if let Err(err) = fs::rename(&temp_path, index_file_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(SentinelError::Io(format!(
            "Unable to save the decoy workspace index: {err}"
        )));
    }

    Ok(())
}

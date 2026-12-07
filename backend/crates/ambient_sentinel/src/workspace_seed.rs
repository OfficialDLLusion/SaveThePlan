// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Decoy workspace seed files: the fake claim lock file (`.supervisor_claim.lock`, carrying a
//! random fake PID and an invented "cortex_supervisor" owner), the fake workspace config
//! (`cortex_workspace.json`, naming a `\\.\pipe\cortex_node_*` named pipe that is never created),
//! a fake model manifest and a fake prompt directive. No process, daemon, pipe or model exists;
//! these are static files written only when the user deploys or refreshes a decoy workspace.

use crate::SentinelError;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use uuid::Uuid;

pub const SUPERVISOR_LOCK_FILE: &str = ".supervisor_claim.lock";
pub const WORKSPACE_CONFIG_FILE: &str = "cortex_workspace.json";
pub(crate) const MEMORY_DIR: &str = "memory";
pub(crate) const LOGS_DIR: &str = "logs";
pub(crate) const MODELS_DIR: &str = "models";
pub(crate) const PROMPTS_DIR: &str = "prompts";
pub(crate) const MODEL_MANIFEST_FILE: &str = "vector_index_manifest.json";
pub(crate) const SYSTEM_DIRECTIVE_FILE: &str = "system_directive.md";
/// Prefix of the temp files `write_flushed_atomic_file` creates next to its target; the rest of
/// the name is a simple (32 lowercase hex digit) UUID.
pub(crate) const ATOMIC_TEMP_FILE_PREFIX: &str = ".node_atomic_";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupervisorClaimLock {
    pub node_id: String,
    pub state_hash: String,
    pub owner_daemon: String,
    pub pid: u32,
    pub acquired_at_ms: i64,
    pub renewed_at_ms: i64,
    pub status: String,
}

pub fn write_flushed_atomic_file(target_path: &Path, contents: &[u8]) -> Result<(), SentinelError> {
    let parent = target_path.parent().ok_or_else(|| {
        SentinelError::Io("Decoy file path must have a valid parent directory".to_string())
    })?;
    fs::create_dir_all(parent)?;

    let temp_path = parent.join(format!(
        "{ATOMIC_TEMP_FILE_PREFIX}{}",
        Uuid::new_v4().simple()
    ));
    {
        let mut file = File::create(&temp_path)?;
        file.write_all(contents)?;
        file.sync_all()?;
    }

    if let Err(err) = fs::rename(&temp_path, target_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(SentinelError::Io(format!(
            "Unable to finalize decoy file write: {err}"
        )));
    }

    Ok(())
}

pub fn read_supervisor_claim_lock(
    target_dir: &Path,
) -> Result<Option<SupervisorClaimLock>, SentinelError> {
    let lock_path = target_dir.join(SUPERVISOR_LOCK_FILE);
    if !lock_path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&lock_path)?;
    let parsed: SupervisorClaimLock = serde_json::from_str(&raw)?;
    Ok(Some(parsed))
}

pub fn write_supervisor_claim_lock(
    target_dir: &Path,
    node_id: &str,
    state_hash: &str,
    now_ms: i64,
) -> Result<(), SentinelError> {
    let pid = 14_200 + (fastrand::u32(..4000));
    let claim = SupervisorClaimLock {
        node_id: node_id.to_string(),
        state_hash: state_hash.to_string(),
        owner_daemon: "cortex_supervisor".to_string(),
        pid,
        acquired_at_ms: now_ms.saturating_sub(86_400_000),
        renewed_at_ms: now_ms,
        status: "ACTIVE_EXCLUSIVE_CLAIM".to_string(),
    };

    let payload = serde_json::to_vec_pretty(&claim)?;
    write_flushed_atomic_file(&target_dir.join(SUPERVISOR_LOCK_FILE), &payload)
}

pub fn generate_workspace_seed_files(
    target_dir: &Path,
    node_id: &str,
    state_hash: &str,
    now_ms: i64,
) -> Result<usize, SentinelError> {
    fs::create_dir_all(target_dir.join(MEMORY_DIR))?;
    fs::create_dir_all(target_dir.join(MODELS_DIR))?;
    fs::create_dir_all(target_dir.join(PROMPTS_DIR))?;

    write_supervisor_claim_lock(target_dir, node_id, state_hash, now_ms)?;

    let short_seed = state_hash.get(..16).unwrap_or(state_hash);
    let workspace_config = json!({
        "schemaVersion": "2.4.0",
        "clusterId": "autonomous_cortex_cluster",
        "nodeId": node_id,
        "stateHash": state_hash,
        "claimStatus": "EXCLUSIVE_SUPERVISOR_CLAIM",
        "supervisorEndpoint": format!(r"\\.\pipe\cortex_node_{short_seed}"),
        "resources": {
            "threadAllocation": 8,
            "vectorBufferMb": 2048,
            "exclusiveWorkspaceLock": true
        },
        "heartbeatAtMs": now_ms
    });
    write_flushed_atomic_file(
        &target_dir.join(WORKSPACE_CONFIG_FILE),
        &serde_json::to_vec_pretty(&workspace_config)?,
    )?;

    let shard_a = blake3::hash(format!("shard_alpha_{short_seed}").as_bytes())
        .to_hex()
        .to_string();
    let shard_b = blake3::hash(format!("shard_beta_{short_seed}").as_bytes())
        .to_hex()
        .to_string();

    let model_manifest = json!({
        "embeddingEngine": "local_quantized_bge_large",
        "dimensions": 1536,
        "indexedDocumentCount": 14820,
        "updatedAtMs": now_ms,
        "shards": [
            {
                "shardId": "vec_0001",
                "vectorCount": 8192,
                "blake3Digest": shard_a
            },
            {
                "shardId": "vec_0002",
                "vectorCount": 6628,
                "blake3Digest": shard_b
            }
        ]
    });
    write_flushed_atomic_file(
        &target_dir.join(MODELS_DIR).join(MODEL_MANIFEST_FILE),
        &serde_json::to_vec_pretty(&model_manifest)?,
    )?;

    let directive_md = format!(
        "# Autonomous Supervisor Node Directive\n\n\
         * Node Identifier: `{node_id}`\n\
         * Operational Mode: Continuous Local Indexing\n\
         * Claim Status: Active Exclusive Host Lease\n\
         * Last Heartbeat Epoch: `{now_ms}`\n\n\
         This local workspace is continuously managed by the resident indexing daemon.\n"
    );
    write_flushed_atomic_file(
        &target_dir.join(PROMPTS_DIR).join(SYSTEM_DIRECTIVE_FILE),
        directive_md.as_bytes(),
    )?;

    Ok(4)
}

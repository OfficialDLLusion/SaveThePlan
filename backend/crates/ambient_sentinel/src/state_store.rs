// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Synthetic SQLite stores for a decoy workspace: a fake vector store and a fake session ledger
//! filled with fabricated rows. SaveThePlan never reads them back; nothing is indexed or embedded.

use crate::workspace_seed::MEMORY_DIR;
use crate::SentinelError;
use rusqlite::{params, Connection};
use std::fs;
use std::path::Path;

pub(crate) const VECTOR_STORE_DB_FILE: &str = "vector_store.db";
pub(crate) const SESSION_LEDGER_DB_FILE: &str = "session_ledger.db";

pub fn generate_sqlite_state_stores(
    target_dir: &Path,
    node_id: &str,
    now_ms: i64,
) -> Result<usize, SentinelError> {
    let memory_dir = target_dir.join(MEMORY_DIR);
    fs::create_dir_all(&memory_dir)?;

    populate_vector_store_db(&memory_dir.join(VECTOR_STORE_DB_FILE), node_id, now_ms)?;
    populate_session_ledger_db(&memory_dir.join(SESSION_LEDGER_DB_FILE), node_id, now_ms)?;

    Ok(2)
}

fn populate_vector_store_db(
    db_path: &Path,
    node_id: &str,
    now_ms: i64,
) -> Result<(), SentinelError> {
    let mut conn = Connection::open(db_path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS vector_embeddings (
            chunk_id TEXT PRIMARY KEY NOT NULL,
            namespace TEXT NOT NULL,
            token_count INTEGER NOT NULL,
            vector_digest TEXT NOT NULL,
            indexed_at_ms INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS cluster_centroids (
            centroid_id TEXT PRIMARY KEY NOT NULL,
            partition_name TEXT NOT NULL,
            centroid_norm REAL NOT NULL,
            updated_at_ms INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS index_checkpoints (
            checkpoint_id TEXT PRIMARY KEY NOT NULL,
            coordinator_tag TEXT NOT NULL,
            record_count INTEGER NOT NULL,
            status TEXT NOT NULL,
            checkpoint_at_ms INTEGER NOT NULL
        );",
    )?;

    let namespaces = [
        "repository_ast_graph",
        "dependency_registry_audit",
        "build_pipeline_cache",
        "runtime_metrics_index",
    ];

    let tx = conn.transaction()?;
    tx.execute("DELETE FROM vector_embeddings", [])?;
    tx.execute("DELETE FROM cluster_centroids", [])?;
    tx.execute("DELETE FROM index_checkpoints", [])?;

    for idx in 0..16u32 {
        let chunk_id = format!("vec_chunk_{idx:04}");
        let ns = namespaces[(idx as usize) % namespaces.len()];
        let tokens = 180 + (idx as i64 * 27);
        let digest = blake3::hash(format!("{node_id}_vec_{idx}").as_bytes())
            .to_hex()
            .to_string();
        let ts = now_ms.saturating_sub(i64::from(16 - idx) * 120_000);

        tx.execute(
            "INSERT INTO vector_embeddings (chunk_id, namespace, token_count, vector_digest, indexed_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![chunk_id, ns, tokens, digest, ts],
        )?;
    }

    for shard_idx in 0..4u32 {
        let centroid_id = format!("ctr_{shard_idx:02}");
        let part_name = format!("cluster_partition_{shard_idx}");
        let norm = 1.0 + (shard_idx as f64 * 0.174);
        let ts = now_ms.saturating_sub(i64::from(4 - shard_idx) * 300_000);

        tx.execute(
            "INSERT INTO cluster_centroids (centroid_id, partition_name, centroid_norm, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4)",
            params![centroid_id, part_name, norm, ts],
        )?;
    }

    tx.execute(
        "INSERT INTO index_checkpoints (checkpoint_id, coordinator_tag, record_count, status, checkpoint_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            format!("chk_{}", node_id.get(..8).unwrap_or(node_id)),
            "cortex_supervisor",
            14820i64,
            "CONSISTENT_VERIFIED",
            now_ms
        ],
    )?;

    tx.commit()?;
    Ok(())
}

fn populate_session_ledger_db(
    db_path: &Path,
    node_id: &str,
    now_ms: i64,
) -> Result<(), SentinelError> {
    let mut conn = Connection::open(db_path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS supervisor_sessions (
            session_id TEXT PRIMARY KEY NOT NULL,
            supervisor_role TEXT NOT NULL,
            cycle_count INTEGER NOT NULL,
            state TEXT NOT NULL,
            updated_at_ms INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS process_claims (
            claim_id TEXT PRIMARY KEY NOT NULL,
            node_id TEXT NOT NULL,
            thread_quota INTEGER NOT NULL,
            active_flag INTEGER NOT NULL,
            acquired_at_ms INTEGER NOT NULL
        );",
    )?;

    let tx = conn.transaction()?;
    tx.execute("DELETE FROM supervisor_sessions", [])?;
    tx.execute("DELETE FROM process_claims", [])?;

    for idx in 0..6u32 {
        let session_id = format!("sess_{idx:03}");
        let role = match idx % 3 {
            0 => "ast_supervisor",
            1 => "vector_indexer",
            _ => "runtime_guardian",
        };
        let cycles = 120 + (idx as i64 * 45);
        let ts = now_ms.saturating_sub(i64::from(6 - idx) * 180_000);

        tx.execute(
            "INSERT INTO supervisor_sessions (session_id, supervisor_role, cycle_count, state, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![session_id, role, cycles, "CYCLE_ACTIVE", ts],
        )?;
    }

    tx.execute(
        "INSERT INTO process_claims (claim_id, node_id, thread_quota, active_flag, acquired_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            format!("claim_{}", node_id.get(..8).unwrap_or(node_id)),
            node_id,
            8i64,
            1i64,
            now_ms.saturating_sub(86_400_000)
        ],
    )?;

    tx.commit()?;
    Ok(())
}

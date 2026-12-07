// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Fabricated supervisor log files for a decoy workspace (JSONL events and a plain text runtime
//! log). No supervisor exists; every line is invented when the decoy is deployed or refreshed.

use crate::workspace_seed::{write_flushed_atomic_file, LOGS_DIR};
use crate::SentinelError;
use serde_json::json;
use std::fs;
use std::path::Path;

pub(crate) const EVENTS_JSONL_FILE: &str = "supervisor_events.jsonl";
pub(crate) const RUNTIME_LOG_FILE: &str = "supervisor_runtime.log";

pub fn generate_session_event_streams(
    target_dir: &Path,
    node_id: &str,
    now_ms: i64,
) -> Result<usize, SentinelError> {
    let logs_dir = target_dir.join(LOGS_DIR);
    fs::create_dir_all(&logs_dir)?;

    /* get(): a claim file edited to a shorter or non ASCII id must not panic the app */
    let short_id = node_id.get(..12).unwrap_or(node_id);
    let mut jsonl_buf = String::new();
    let mut runtime_buf = String::new();

    let events = [
        "supervisor_heartbeat_ok",
        "vector_partition_compacted",
        "context_checkpoint_recorded",
        "local_task_queue_drained",
        "exclusive_claim_verified",
    ];

    for step in 0..20u32 {
        let ts_ms = now_ms.saturating_sub(i64::from(20 - step) * 45_000);
        let ev = events[(step as usize) % events.len()];
        let tokens_per_sec = 48 + ((step * 7) % 35);
        let cache_utilization = 34 + ((step * 5) % 42);

        let record = json!({
            "timestampMs": ts_ms,
            "daemon": "cortex_supervisor",
            "nodeId": short_id,
            "event": ev,
            "rateTokensPerSec": tokens_per_sec,
            "cacheUtilizationPct": cache_utilization,
            "claimActive": true
        });
        jsonl_buf.push_str(&record.to_string());
        jsonl_buf.push('\n');

        runtime_buf.push_str(&format!(
            "[{ts_ms}] INFO cortex_supervisor / node {short_id} / event {ev} / rate {tokens_per_sec} tok/s / cache {cache_utilization}%\n"
        ));
    }

    write_flushed_atomic_file(
        &logs_dir.join(EVENTS_JSONL_FILE),
        jsonl_buf.as_bytes(),
    )?;
    write_flushed_atomic_file(
        &logs_dir.join(RUNTIME_LOG_FILE),
        runtime_buf.as_bytes(),
    )?;

    Ok(2)
}

// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC command for instant Ctrl K offline FTS5 global search.

use crate::db::search_repo;
use crate::domain::models::{GlobalSearchHit, GlobalSearchResults};
use crate::error::AppError;
use crate::state::{AppState, ContentAccess};
use tauri::State;

#[tauri::command]
pub fn search_workspace_cmd(
    state: State<'_, AppState>,
    query: String,
    project_id: Option<String>,
    limit_per_section: Option<usize>,
) -> Result<GlobalSearchResults, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    let limit = limit_per_section.unwrap_or(25);
    let access = state.content_access(&session.db)?;
    let mut results =
        search_repo::search_workspace(&session.db, &query, project_id.as_deref(), limit)?;
    /* Hits from closed projects and channels are dropped, their snippets would reveal text */
    let before = results.entry_hits.len() + results.kanban_hits.len();
    results
        .entry_hits
        .retain(|hit| hit_is_visible(&access, hit));
    results
        .kanban_hits
        .retain(|hit| hit_is_visible(&access, hit));
    let removed = before - (results.entry_hits.len() + results.kanban_hits.len());
    results.total_count = results.total_count.saturating_sub(removed);
    Ok(results)
}

#[tauri::command]
pub fn list_recent_activity_cmd(
    state: State<'_, AppState>,
    project_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<GlobalSearchHit>, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    let max_items = limit.unwrap_or(40);
    let access = state.content_access(&session.db)?;
    let mut hits =
        search_repo::list_recent_activity(&session.db, project_id.as_deref(), max_items)?;
    hits.retain(|hit| hit_is_visible(&access, hit));
    Ok(hits)
}

fn hit_is_visible(access: &ContentAccess, hit: &GlobalSearchHit) -> bool {
    match hit.category_id.as_deref() {
        Some(category_id) => !access.is_category_closed(&hit.project_id, category_id),
        None => !access.is_project_closed(&hit.project_id),
    }
}

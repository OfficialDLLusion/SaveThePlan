// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Embedded SQLite database connection and single responsibility workspace repositories.

pub mod backups_repo;
pub mod categories_repo;
pub mod content_locks_repo;
pub mod connection;
pub mod entries_repo;
pub mod float_notes_repo;
pub mod kanban_repo;
pub mod links_repo;
pub mod metadata_repo;
pub mod projects_repo;
pub mod search_repo;
pub mod theme_repo;

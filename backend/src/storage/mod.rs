// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Local vault storage, Windows safe layout, attachment store, atomic disk sync, vault path containment,
//! two phase vault deletion, and ambient workspace seed.

pub mod ambient_workspace_seed;
pub mod atomic_io;
pub mod attachment_store;
pub mod bootstrap_config;
pub mod float_note_store;
pub mod path_safety;
pub mod vault_layout;
pub mod vault_lock;
pub mod vault_sync;
pub mod vault_trash;

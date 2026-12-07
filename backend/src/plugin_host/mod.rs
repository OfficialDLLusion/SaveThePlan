// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Host side of plugin API v1: package validation, the registry of installed plugins and the
//! `stpplugin` URI scheme that serves plugin files to floating note windows. Plugins never get
//! IPC access; they talk to the floating note window only through postMessage.

pub mod package;
pub mod protocol;
pub mod registry;

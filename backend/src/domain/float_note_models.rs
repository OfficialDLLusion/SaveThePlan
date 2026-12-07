// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Data shapes of floating notes: small always-on-top note windows with text, images and
//! plugin documents, shared by the repository, the vault mirror and the IPC commands.

use serde::{Deserialize, Serialize};

/// One row of the floating notes list in the main window.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloatNoteSummary {
    pub id: String,
    pub title: String,
    /// The first characters of the text, single line
    pub preview: String,
    pub image_count: i64,
    /// True while at least one window shows the note
    pub is_open_now: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloatNoteImage {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub byte_size: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub sort_order: i64,
    /// Absolute path below `<vault>\notes\<note id>\images`, shown through the asset protocol
    pub file_path: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloatNotePluginDocInfo {
    pub plugin_id: String,
    pub view_id: String,
    pub revision: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloatNote {
    pub id: String,
    pub title: String,
    pub body: String,
    /// `workbench`, `canvas` or `plugin:<plugin id>/<view id>`, the view a new window opens in
    pub view_mode: String,
    /// Card layout of the canvas view, a JSON object the frontend owns
    pub canvas_json: String,
    /// Grows by one with every saved change of title, text or canvas layout
    pub revision: i64,
    pub is_pinned: bool,
    pub opacity_percent: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub images: Vec<FloatNoteImage>,
    pub plugin_docs: Vec<FloatNotePluginDocInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFloatNoteInput {
    pub note_id: String,
    /// The revision the window's text is based on; a different stored revision is a conflict
    pub base_revision: i64,
    pub title: String,
    pub body: String,
    pub canvas_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum FloatNoteSaveOutcome {
    /// Stored as revision `revision`; `mirror_error` reports mirror files that could not be
    /// rewritten (the database change itself is committed)
    Saved {
        revision: i64,
        updated_at: i64,
        mirror_error: Option<String>,
    },
    /// Another window saved first; `note` is the stored state to merge with
    Conflict { note: FloatNote },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FloatNotePrefsInput {
    pub note_id: String,
    pub is_pinned: Option<bool>,
    pub opacity_percent: Option<i64>,
    pub view_mode: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FloatNoteChangeKind {
    Created,
    Content,
    Images,
    Prefs,
    Deleted,
}

/// Broadcast after every stored change of a floating note, so every window showing it and the
/// notes menu of the main window can catch up. `source_label` names the window that saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloatNoteChangedEvent {
    pub note_id: String,
    pub revision: i64,
    pub kind: FloatNoteChangeKind,
    pub source_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloatPluginDoc {
    pub doc_json: String,
    pub revision: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFloatPluginDocInput {
    pub note_id: String,
    pub plugin_id: String,
    pub view_id: String,
    pub doc_json: String,
    /// None when the window has no stored document yet
    pub base_revision: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum FloatPluginDocSaveOutcome {
    Saved { revision: i64 },
    Conflict { doc: Option<FloatPluginDoc> },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FloatPluginDocChangedEvent {
    pub note_id: String,
    pub plugin_id: String,
    pub view_id: String,
    pub revision: i64,
    pub source_label: Option<String>,
}

// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository of floating notes (schema v8): notes, their image records and the
//! documents of plugin views. Every statement is parameterized; ids, view modes and JSON
//! payloads are validated here before they reach a statement. File work (images, mirror files)
//! lives in `storage::float_note_store` and runs after the database step.

use crate::domain::float_note_models::{
    FloatNotePluginDocInfo, FloatPluginDoc, FloatPluginDocSaveOutcome, SaveFloatNoteInput,
    SaveFloatPluginDocInput,
};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

pub const FLOAT_NOTE_TITLE_MAX_CHARS: usize = 200;
pub const FLOAT_NOTE_BODY_MAX_CHARS: usize = 1_000_000;
pub const FLOAT_NOTE_CANVAS_MAX_CHARS: usize = 200_000;
pub const FLOAT_NOTE_MAX_IMAGES: i64 = 200;
pub const FLOAT_NOTE_IMAGE_NAME_MAX_CHARS: usize = 255;
pub const PLUGIN_DOC_MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MIN_OPACITY_PERCENT: i64 = 20;
pub const MAX_OPACITY_PERCENT: i64 = 100;

/// A stored floating note without its images and plugin documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatNoteRow {
    pub id: String,
    pub title: String,
    pub body: String,
    pub view_mode: String,
    pub canvas_json: String,
    pub revision: i64,
    pub is_pinned: bool,
    pub opacity_percent: i64,
    pub window_x: Option<i64>,
    pub window_y: Option<i64>,
    pub window_width: Option<i64>,
    pub window_height: Option<i64>,
    pub is_open: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatNoteListRow {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub image_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatNoteImageRow {
    pub note_id: String,
    pub id: String,
    pub blake3_hash: String,
    pub file_ext: String,
    pub mime_type: String,
    pub original_name: String,
    pub byte_size: i64,
    pub pixel_width: Option<i64>,
    pub pixel_height: Option<i64>,
    pub sort_order: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentUpdate {
    Saved { revision: i64, updated_at: i64 },
    Conflict,
    NotFound,
}

/// Floating note and image ids are simple UUIDs: exactly 32 lowercase hex digits. They name
/// folders and files in the vault, so nothing else is ever accepted.
pub fn is_valid_record_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn ensure_note_id(id: &str) -> Result<(), AppError> {
    if is_valid_record_id(id) {
        Ok(())
    } else {
        Err(AppError::Validation("Invalid floating note id".to_string()))
    }
}

pub fn ensure_image_id(id: &str) -> Result<(), AppError> {
    if is_valid_record_id(id) {
        Ok(())
    } else {
        Err(AppError::Validation("Invalid floating note image id".to_string()))
    }
}

pub fn new_record_id() -> String {
    Uuid::new_v4().simple().to_string()
}

/// Plugin ids follow the plugin manifest rule `^[a-z][a-z0-9-]{1,39}$`.
pub fn is_valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    (2..=40).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Plugin view ids follow the manifest rule `^[a-z][a-z0-9-]{0,31}$`.
pub fn is_valid_plugin_view_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    (1..=32).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// `workbench`, `canvas`, or `plugin:<plugin id>/<view id>`.
pub fn validate_view_mode(raw: &str) -> Result<String, AppError> {
    let mode = raw.trim();
    if mode == "workbench" || mode == "canvas" {
        return Ok(mode.to_string());
    }
    if let Some((plugin_id, view_id)) = mode
        .strip_prefix("plugin:")
        .and_then(|rest| rest.split_once('/'))
    {
        if is_valid_plugin_id(plugin_id) && is_valid_plugin_view_id(view_id) {
            return Ok(mode.to_string());
        }
    }
    Err(AppError::Validation(
        "Unknown view for a floating note".to_string(),
    ))
}

/// Titles are one line: control characters become spaces, the rest is trimmed and capped.
pub fn sanitize_title(raw: &str) -> String {
    let single_line: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    single_line
        .trim()
        .chars()
        .take(FLOAT_NOTE_TITLE_MAX_CHARS)
        .collect()
}

/// The text keeps line breaks and tabs; NUL and other C0 control characters except those are
/// dropped. Text longer than the limit is refused rather than cut, so nothing disappears
/// silently.
pub fn sanitize_body(raw: &str) -> Result<String, AppError> {
    if raw.chars().count() > FLOAT_NOTE_BODY_MAX_CHARS {
        return Err(AppError::Validation(format!(
            "The note text is longer than {FLOAT_NOTE_BODY_MAX_CHARS} characters"
        )));
    }
    Ok(raw
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
        .collect())
}

/// The canvas layout must be a JSON object; it is stored in compact form.
pub fn normalize_canvas_json(raw: &str) -> Result<String, AppError> {
    if raw.chars().count() > FLOAT_NOTE_CANVAS_MAX_CHARS {
        return Err(AppError::Validation(
            "The canvas layout of this note is too large".to_string(),
        ));
    }
    let value: serde_json::Value = serde_json::from_str(raw)
        .map_err(|_| AppError::Validation("The canvas layout is not valid JSON".to_string()))?;
    if !value.is_object() {
        return Err(AppError::Validation(
            "The canvas layout must be a JSON object".to_string(),
        ));
    }
    let compact = serde_json::to_string(&value)?;
    if compact.chars().count() > FLOAT_NOTE_CANVAS_MAX_CHARS {
        return Err(AppError::Validation(
            "The canvas layout of this note is too large".to_string(),
        ));
    }
    Ok(compact)
}

/// Plugin documents are opaque JSON for the app: any JSON value up to 4 MiB, stored compact.
pub fn normalize_plugin_doc_json(raw: &str) -> Result<String, AppError> {
    if raw.len() > PLUGIN_DOC_MAX_BYTES {
        return Err(AppError::Validation(
            "The plugin document is larger than 4 MiB".to_string(),
        ));
    }
    let value: serde_json::Value = serde_json::from_str(raw)
        .map_err(|_| AppError::Validation("The plugin document is not valid JSON".to_string()))?;
    let compact = serde_json::to_string(&value)?;
    if compact.len() > PLUGIN_DOC_MAX_BYTES || compact.len() < 2 {
        return Err(AppError::Validation(
            "The plugin document is larger than 4 MiB".to_string(),
        ));
    }
    Ok(compact)
}

pub fn clamp_opacity(raw: i64) -> i64 {
    raw.clamp(MIN_OPACITY_PERCENT, MAX_OPACITY_PERCENT)
}

const NOTE_COLUMNS: &str = "id, title, body, view_mode, canvas_json, revision, is_pinned, opacity_percent, \
     window_x, window_y, window_width, window_height, is_open, created_at, updated_at";

fn map_note_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<FloatNoteRow> {
    Ok(FloatNoteRow {
        id: row.get(0)?,
        title: row.get(1)?,
        body: row.get(2)?,
        view_mode: row.get(3)?,
        canvas_json: row.get(4)?,
        revision: row.get(5)?,
        is_pinned: row.get::<_, i64>(6)? != 0,
        opacity_percent: row.get(7)?,
        window_x: row.get(8)?,
        window_y: row.get(9)?,
        window_width: row.get(10)?,
        window_height: row.get(11)?,
        is_open: row.get::<_, i64>(12)? != 0,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
    })
}

/// Creates an empty note that opens pinned, fully opaque, in the workbench view.
pub fn insert_float_note(conn: &Connection, id: &str, now_ms: i64) -> Result<FloatNoteRow, AppError> {
    ensure_note_id(id)?;
    conn.execute(
        "INSERT INTO float_notes (id, title, body, view_mode, canvas_json, revision, is_pinned,
             opacity_percent, is_open, created_at, updated_at)
         VALUES (?1, '', '', 'workbench', '{}', 1, 1, 100, 1, ?2, ?2)",
        params![id, now_ms],
    )?;
    get_float_note_row(conn, id)?
        .ok_or_else(|| AppError::Database("The new floating note could not be read back".to_string()))
}

pub fn get_float_note_row(conn: &Connection, id: &str) -> Result<Option<FloatNoteRow>, AppError> {
    ensure_note_id(id)?;
    let sql = format!("SELECT {NOTE_COLUMNS} FROM float_notes WHERE id = ?1");
    Ok(conn.query_row(&sql, params![id], map_note_row).optional()?)
}

/// All notes, most recently changed first, with a one line preview of their text.
pub fn list_float_note_rows(conn: &Connection) -> Result<Vec<FloatNoteListRow>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT n.id, n.title, substr(n.body, 1, 400), n.created_at, n.updated_at,
                (SELECT COUNT(*) FROM float_note_images i WHERE i.note_id = n.id)
         FROM float_notes n
         ORDER BY n.updated_at DESC, n.id ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        let body_head: String = row.get(2)?;
        Ok(FloatNoteListRow {
            id: row.get(0)?,
            title: row.get(1)?,
            preview: one_line_preview(&body_head, 140),
            created_at: row.get(3)?,
            updated_at: row.get(4)?,
            image_count: row.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn one_line_preview(text: &str, max_chars: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut preview: String = collapsed.chars().take(max_chars).collect();
    if collapsed.chars().count() > max_chars {
        preview.push('…');
    }
    preview
}

/// Saves title, text and canvas layout if the stored revision still equals the window's base
/// revision (optimistic concurrency between windows that show the same note).
pub fn update_float_note_content(
    conn: &Connection,
    input: &SaveFloatNoteInput,
    now_ms: i64,
) -> Result<ContentUpdate, AppError> {
    ensure_note_id(&input.note_id)?;
    let title = sanitize_title(&input.title);
    let body = sanitize_body(&input.body)?;
    let canvas = normalize_canvas_json(&input.canvas_json)?;
    let changed = conn.execute(
        "UPDATE float_notes
         SET title = ?1, body = ?2, canvas_json = ?3, revision = revision + 1,
             updated_at = max(?4, updated_at + 1)
         WHERE id = ?5 AND revision = ?6",
        params![title, body, canvas, now_ms, input.note_id, input.base_revision],
    )?;
    if changed == 1 {
        let (revision, updated_at): (i64, i64) = conn.query_row(
            "SELECT revision, updated_at FROM float_notes WHERE id = ?1",
            params![input.note_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        return Ok(ContentUpdate::Saved {
            revision,
            updated_at,
        });
    }
    let exists: bool = conn
        .query_row(
            "SELECT 1 FROM float_notes WHERE id = ?1",
            params![input.note_id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    Ok(if exists {
        ContentUpdate::Conflict
    } else {
        ContentUpdate::NotFound
    })
}

/// Window preferences that a new window of the note starts with. They do not change the
/// revision, so they never conflict with text being saved in another window.
pub fn update_float_note_prefs(
    conn: &Connection,
    id: &str,
    is_pinned: Option<bool>,
    opacity_percent: Option<i64>,
    view_mode: Option<&str>,
) -> Result<bool, AppError> {
    ensure_note_id(id)?;
    let view = match view_mode {
        Some(raw) => Some(validate_view_mode(raw)?),
        None => None,
    };
    let changed = conn.execute(
        "UPDATE float_notes
         SET is_pinned = coalesce(?1, is_pinned),
             opacity_percent = coalesce(?2, opacity_percent),
             view_mode = coalesce(?3, view_mode)
         WHERE id = ?4",
        params![
            is_pinned.map(i64::from),
            opacity_percent.map(clamp_opacity),
            view,
            id
        ],
    )?;
    Ok(changed == 1)
}

/// Remembers where the last moved or resized window of the note was (logical pixels).
pub fn update_float_note_geometry(
    conn: &Connection,
    id: &str,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
) -> Result<bool, AppError> {
    ensure_note_id(id)?;
    let changed = conn.execute(
        "UPDATE float_notes
         SET window_x = ?1, window_y = ?2, window_width = ?3, window_height = ?4
         WHERE id = ?5",
        params![
            x.clamp(-100_000, 100_000),
            y.clamp(-100_000, 100_000),
            width.clamp(200, 10_000),
            height.clamp(120, 10_000),
            id
        ],
    )?;
    Ok(changed == 1)
}

/// Marks whether the note had a window when the app last ran, so it can come back next start.
pub fn set_float_note_open(conn: &Connection, id: &str, is_open: bool) -> Result<bool, AppError> {
    ensure_note_id(id)?;
    let changed = conn.execute(
        "UPDATE float_notes SET is_open = ?1 WHERE id = ?2",
        params![i64::from(is_open), id],
    )?;
    Ok(changed == 1)
}

pub fn list_open_float_note_ids(conn: &Connection) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id FROM float_notes WHERE is_open = 1 ORDER BY updated_at DESC LIMIT 24",
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut out = Vec::new();
    for row in rows {
        let id = row?;
        if is_valid_record_id(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// Deletes the note with its image records and plugin documents (ON DELETE CASCADE) in one
/// transaction and returns the image records that were removed.
pub fn delete_float_note(
    conn: &mut Connection,
    id: &str,
) -> Result<Option<Vec<FloatNoteImageRow>>, AppError> {
    ensure_note_id(id)?;
    let tx = conn.transaction()?;
    let images = list_float_note_images(&tx, id)?;
    let changed = tx.execute("DELETE FROM float_notes WHERE id = ?1", params![id])?;
    if changed == 0 {
        return Ok(None);
    }
    tx.commit()?;
    Ok(Some(images))
}

fn map_image_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<FloatNoteImageRow> {
    Ok(FloatNoteImageRow {
        note_id: row.get(0)?,
        id: row.get(1)?,
        blake3_hash: row.get(2)?,
        file_ext: row.get(3)?,
        mime_type: row.get(4)?,
        original_name: row.get(5)?,
        byte_size: row.get(6)?,
        pixel_width: row.get(7)?,
        pixel_height: row.get(8)?,
        sort_order: row.get(9)?,
        created_at: row.get(10)?,
    })
}

const IMAGE_COLUMNS: &str = "note_id, id, blake3_hash, file_ext, mime_type, original_name, byte_size, \
     pixel_width, pixel_height, sort_order, created_at";

pub fn list_float_note_images(
    conn: &Connection,
    note_id: &str,
) -> Result<Vec<FloatNoteImageRow>, AppError> {
    ensure_note_id(note_id)?;
    let sql = format!(
        "SELECT {IMAGE_COLUMNS} FROM float_note_images WHERE note_id = ?1 ORDER BY sort_order ASC, created_at ASC, id ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![note_id], map_image_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn get_float_note_image(
    conn: &Connection,
    note_id: &str,
    image_id: &str,
) -> Result<Option<FloatNoteImageRow>, AppError> {
    ensure_note_id(note_id)?;
    ensure_image_id(image_id)?;
    let sql = format!("SELECT {IMAGE_COLUMNS} FROM float_note_images WHERE note_id = ?1 AND id = ?2");
    Ok(conn
        .query_row(&sql, params![note_id, image_id], map_image_row)
        .optional()?)
}

pub fn find_float_note_image_by_hash(
    conn: &Connection,
    note_id: &str,
    blake3_hash: &str,
) -> Result<Option<FloatNoteImageRow>, AppError> {
    ensure_note_id(note_id)?;
    let sql = format!(
        "SELECT {IMAGE_COLUMNS} FROM float_note_images WHERE note_id = ?1 AND blake3_hash = ?2"
    );
    Ok(conn
        .query_row(&sql, params![note_id, blake3_hash], map_image_row)
        .optional()?)
}

pub fn count_float_note_images(conn: &Connection, note_id: &str) -> Result<i64, AppError> {
    ensure_note_id(note_id)?;
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM float_note_images WHERE note_id = ?1",
        params![note_id],
        |row| row.get(0),
    )?)
}

/// Adds an image record at the end of the note's image list and touches the note.
pub fn insert_float_note_image(conn: &mut Connection, image: &FloatNoteImageRow) -> Result<(), AppError> {
    ensure_note_id(&image.note_id)?;
    ensure_image_id(&image.id)?;
    let tx = conn.transaction()?;
    let next_order: i64 = tx.query_row(
        "SELECT coalesce(max(sort_order), -1) + 1 FROM float_note_images WHERE note_id = ?1",
        params![image.note_id],
        |row| row.get(0),
    )?;
    tx.execute(
        "INSERT INTO float_note_images (note_id, id, blake3_hash, file_ext, mime_type, original_name,
             byte_size, pixel_width, pixel_height, sort_order, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            image.note_id,
            image.id,
            image.blake3_hash,
            image.file_ext,
            image.mime_type,
            image.original_name,
            image.byte_size,
            image.pixel_width,
            image.pixel_height,
            next_order,
            image.created_at
        ],
    )?;
    tx.execute(
        "UPDATE float_notes SET updated_at = max(?1, updated_at + 1) WHERE id = ?2",
        params![image.created_at, image.note_id],
    )?;
    tx.commit()?;
    Ok(())
}

/// Removes one image record and returns it, so the caller can remove its file afterwards.
pub fn delete_float_note_image(
    conn: &mut Connection,
    note_id: &str,
    image_id: &str,
    now_ms: i64,
) -> Result<Option<FloatNoteImageRow>, AppError> {
    let Some(image) = get_float_note_image(conn, note_id, image_id)? else {
        return Ok(None);
    };
    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM float_note_images WHERE note_id = ?1 AND id = ?2",
        params![note_id, image_id],
    )?;
    tx.execute(
        "UPDATE float_notes SET updated_at = max(?1, updated_at + 1) WHERE id = ?2",
        params![now_ms, note_id],
    )?;
    tx.commit()?;
    Ok(Some(image))
}

/// Moves the listed images to the front in the given order; images not listed keep their
/// relative order behind them. Unknown ids are ignored.
pub fn reorder_float_note_images(
    conn: &mut Connection,
    note_id: &str,
    ordered_ids: &[String],
) -> Result<(), AppError> {
    ensure_note_id(note_id)?;
    let current = list_float_note_images(conn, note_id)?;
    let mut sequence: Vec<&str> = Vec::with_capacity(current.len());
    for id in ordered_ids {
        if current.iter().any(|img| &img.id == id) && !sequence.contains(&id.as_str()) {
            sequence.push(id.as_str());
        }
    }
    for img in &current {
        if !sequence.contains(&img.id.as_str()) {
            sequence.push(img.id.as_str());
        }
    }
    let tx = conn.transaction()?;
    for (order, id) in sequence.iter().enumerate() {
        tx.execute(
            "UPDATE float_note_images SET sort_order = ?1 WHERE note_id = ?2 AND id = ?3",
            params![order as i64, note_id, id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn list_float_note_plugin_docs(
    conn: &Connection,
    note_id: &str,
) -> Result<Vec<FloatNotePluginDocInfo>, AppError> {
    ensure_note_id(note_id)?;
    let mut stmt = conn.prepare(
        "SELECT plugin_id, view_id, revision, updated_at FROM float_note_plugin_docs
         WHERE note_id = ?1 ORDER BY plugin_id, view_id",
    )?;
    let rows = stmt.query_map(params![note_id], |row| {
        Ok(FloatNotePluginDocInfo {
            plugin_id: row.get(0)?,
            view_id: row.get(1)?,
            revision: row.get(2)?,
            updated_at: row.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn ensure_plugin_doc_key(plugin_id: &str, view_id: &str) -> Result<(), AppError> {
    if is_valid_plugin_id(plugin_id) && is_valid_plugin_view_id(view_id) {
        Ok(())
    } else {
        Err(AppError::Validation(
            "Invalid plugin or plugin view id".to_string(),
        ))
    }
}

pub fn get_float_note_plugin_doc(
    conn: &Connection,
    note_id: &str,
    plugin_id: &str,
    view_id: &str,
) -> Result<Option<FloatPluginDoc>, AppError> {
    ensure_note_id(note_id)?;
    ensure_plugin_doc_key(plugin_id, view_id)?;
    Ok(conn
        .query_row(
            "SELECT doc_json, revision, updated_at FROM float_note_plugin_docs
             WHERE note_id = ?1 AND plugin_id = ?2 AND view_id = ?3",
            params![note_id, plugin_id, view_id],
            |row| {
                Ok(FloatPluginDoc {
                    doc_json: row.get(0)?,
                    revision: row.get(1)?,
                    updated_at: row.get(2)?,
                })
            },
        )
        .optional()?)
}

/// Stores a plugin document if it is still based on the stored revision (`None` = no stored
/// document yet). On a conflict nothing is written and the stored document is returned.
/// The note must exist.
pub fn save_float_note_plugin_doc(
    conn: &mut Connection,
    input: &SaveFloatPluginDocInput,
    now_ms: i64,
) -> Result<(FloatPluginDocSaveOutcome, Option<String>), AppError> {
    ensure_note_id(&input.note_id)?;
    ensure_plugin_doc_key(&input.plugin_id, &input.view_id)?;
    let doc = normalize_plugin_doc_json(&input.doc_json)?;
    let tx = conn.transaction()?;
    let note_exists: bool = tx
        .query_row(
            "SELECT 1 FROM float_notes WHERE id = ?1",
            params![input.note_id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    if !note_exists {
        return Err(AppError::Validation(
            "This floating note no longer exists".to_string(),
        ));
    }
    let stored_revision: Option<i64> = tx
        .query_row(
            "SELECT revision FROM float_note_plugin_docs
             WHERE note_id = ?1 AND plugin_id = ?2 AND view_id = ?3",
            params![input.note_id, input.plugin_id, input.view_id],
            |row| row.get(0),
        )
        .optional()?;
    if stored_revision != input.base_revision {
        drop(tx);
        let current =
            get_float_note_plugin_doc(conn, &input.note_id, &input.plugin_id, &input.view_id)?;
        return Ok((FloatPluginDocSaveOutcome::Conflict { doc: current }, None));
    }
    let new_revision = stored_revision.unwrap_or(0) + 1;
    tx.execute(
        "INSERT INTO float_note_plugin_docs (note_id, plugin_id, view_id, doc_json, revision, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (note_id, plugin_id, view_id)
         DO UPDATE SET doc_json = excluded.doc_json, revision = excluded.revision,
                       updated_at = excluded.updated_at",
        params![
            input.note_id,
            input.plugin_id,
            input.view_id,
            doc,
            new_revision,
            now_ms
        ],
    )?;
    tx.commit()?;
    Ok((
        FloatPluginDocSaveOutcome::Saved {
            revision: new_revision,
        },
        Some(doc),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_memory_database;

    fn sample_image(note_id: &str, hash_char: char, created_at: i64) -> FloatNoteImageRow {
        FloatNoteImageRow {
            note_id: note_id.to_string(),
            id: new_record_id(),
            blake3_hash: hash_char.to_string().repeat(64),
            file_ext: "png".to_string(),
            mime_type: "image/png".to_string(),
            original_name: "shot.png".to_string(),
            byte_size: 42,
            pixel_width: Some(10),
            pixel_height: Some(20),
            sort_order: 0,
            created_at,
        }
    }

    #[test]
    fn validates_ids_view_modes_titles_and_json() {
        assert!(is_valid_record_id("0123456789abcdef0123456789abcdef"));
        assert!(!is_valid_record_id("0123456789ABCDEF0123456789abcdef"));
        assert!(!is_valid_record_id("..\\..\\windows"));
        assert!(!is_valid_record_id(""));
        assert!(is_valid_plugin_id("whiteboard"));
        assert!(!is_valid_plugin_id("Whiteboard"));
        assert!(!is_valid_plugin_id("w"));
        assert!(!is_valid_plugin_id("white/board"));
        assert_eq!(validate_view_mode("canvas").unwrap(), "canvas");
        assert_eq!(
            validate_view_mode("plugin:whiteboard/board").unwrap(),
            "plugin:whiteboard/board"
        );
        assert!(validate_view_mode("plugin:whiteboard").is_err());
        assert!(validate_view_mode("plugin:../x/board").is_err());
        assert!(validate_view_mode("list").is_err());
        assert_eq!(sanitize_title("  Idea\nboard\t "), "Idea board");
        assert_eq!(sanitize_title(&"x".repeat(500)).chars().count(), 200);
        assert_eq!(sanitize_body("a\u{0}b\nc\td").unwrap(), "ab\nc\td");
        assert!(sanitize_body(&"x".repeat(FLOAT_NOTE_BODY_MAX_CHARS + 1)).is_err());
        assert_eq!(normalize_canvas_json("{ \"a\" : 1 }").unwrap(), "{\"a\":1}");
        assert!(normalize_canvas_json("[1,2]").is_err());
        assert!(normalize_canvas_json("{oops").is_err());
        assert!(normalize_plugin_doc_json("not json").is_err());
        assert_eq!(normalize_plugin_doc_json(" [ 1 ] ").unwrap(), "[1]");
    }

    #[test]
    fn saves_with_optimistic_revisions_and_reports_conflicts() {
        let conn = open_memory_database().unwrap();
        let id = new_record_id();
        let created = insert_float_note(&conn, &id, 1_000).unwrap();
        assert_eq!(created.revision, 1);
        assert!(created.is_pinned && created.is_open);
        assert_eq!(created.view_mode, "workbench");

        let first = SaveFloatNoteInput {
            note_id: id.clone(),
            base_revision: 1,
            title: "Call notes".to_string(),
            body: "Budget 42k #budget".to_string(),
            canvas_json: "{}".to_string(),
        };
        assert_eq!(
            update_float_note_content(&conn, &first, 2_000).unwrap(),
            ContentUpdate::Saved {
                revision: 2,
                updated_at: 2_000
            }
        );
        /* A second window that still holds revision 1 gets a conflict and changes nothing */
        let stale = SaveFloatNoteInput {
            body: "Other text".to_string(),
            ..first.clone()
        };
        assert_eq!(
            update_float_note_content(&conn, &stale, 3_000).unwrap(),
            ContentUpdate::Conflict
        );
        let stored = get_float_note_row(&conn, &id).unwrap().unwrap();
        assert_eq!(stored.body, "Budget 42k #budget");
        assert_eq!(stored.revision, 2);

        /* updated_at never goes backwards, even if the clock does */
        let later = SaveFloatNoteInput {
            base_revision: 2,
            ..first.clone()
        };
        assert_eq!(
            update_float_note_content(&conn, &later, 10).unwrap(),
            ContentUpdate::Saved {
                revision: 3,
                updated_at: 2_001
            }
        );

        let missing = SaveFloatNoteInput {
            note_id: new_record_id(),
            ..first
        };
        assert_eq!(
            update_float_note_content(&conn, &missing, 1).unwrap(),
            ContentUpdate::NotFound
        );

        let listed = list_float_note_rows(&conn).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].title, "Call notes");
        assert_eq!(listed[0].preview, "Budget 42k #budget");
    }

    #[test]
    fn keeps_prefs_geometry_and_open_state_apart_from_the_revision() {
        let conn = open_memory_database().unwrap();
        let id = new_record_id();
        insert_float_note(&conn, &id, 1).unwrap();
        assert!(update_float_note_prefs(&conn, &id, Some(false), Some(5), Some("canvas")).unwrap());
        assert!(update_float_note_prefs(&conn, &id, None, None, Some("bogus")).is_err());
        update_float_note_geometry(&conn, &id, -20, 30, 50, 9_999_999).unwrap();
        set_float_note_open(&conn, &id, false).unwrap();
        let row = get_float_note_row(&conn, &id).unwrap().unwrap();
        assert!(!row.is_pinned);
        assert_eq!(row.opacity_percent, MIN_OPACITY_PERCENT);
        assert_eq!(row.view_mode, "canvas");
        assert_eq!(
            (row.window_x, row.window_y, row.window_width, row.window_height),
            (Some(-20), Some(30), Some(200), Some(10_000))
        );
        assert!(!row.is_open);
        assert_eq!(row.revision, 1);
        assert!(list_open_float_note_ids(&conn).unwrap().is_empty());
    }

    #[test]
    fn manages_images_and_cascades_on_delete() {
        let mut conn = open_memory_database().unwrap();
        let id = new_record_id();
        insert_float_note(&conn, &id, 1).unwrap();
        let first = sample_image(&id, 'a', 5);
        let second = sample_image(&id, 'b', 6);
        insert_float_note_image(&mut conn, &first).unwrap();
        insert_float_note_image(&mut conn, &second).unwrap();
        /* The same picture twice in one note is refused by the unique hash */
        let mut duplicate = sample_image(&id, 'a', 7);
        duplicate.id = new_record_id();
        assert!(insert_float_note_image(&mut conn, &duplicate).is_err());
        assert_eq!(
            find_float_note_image_by_hash(&conn, &id, &"a".repeat(64))
                .unwrap()
                .unwrap()
                .id,
            first.id
        );
        reorder_float_note_images(&mut conn, &id, &[second.id.clone(), "unknown".to_string()])
            .unwrap();
        let listed = list_float_note_images(&conn, &id).unwrap();
        assert_eq!(listed[0].id, second.id);
        assert_eq!(listed[1].id, first.id);

        let removed = delete_float_note_image(&mut conn, &id, &first.id, 9)
            .unwrap()
            .unwrap();
        assert_eq!(removed.blake3_hash, "a".repeat(64));
        assert_eq!(count_float_note_images(&conn, &id).unwrap(), 1);

        let gone = delete_float_note(&mut conn, &id).unwrap().unwrap();
        assert_eq!(gone.len(), 1);
        assert_eq!(count_float_note_images(&conn, &id).unwrap(), 0);
        assert!(delete_float_note(&mut conn, &id).unwrap().is_none());
    }

    #[test]
    fn stores_plugin_documents_with_revisions() {
        let mut conn = open_memory_database().unwrap();
        let id = new_record_id();
        insert_float_note(&conn, &id, 1).unwrap();
        let input = SaveFloatPluginDocInput {
            note_id: id.clone(),
            plugin_id: "whiteboard".to_string(),
            view_id: "board".to_string(),
            doc_json: "{\"items\": []}".to_string(),
            base_revision: None,
        };
        let (saved, stored) = save_float_note_plugin_doc(&mut conn, &input, 10).unwrap();
        assert_eq!(saved, FloatPluginDocSaveOutcome::Saved { revision: 1 });
        assert_eq!(stored.as_deref(), Some("{\"items\":[]}"));

        /* A window that never saw revision 1 gets the stored document back */
        let (conflict, none) = save_float_note_plugin_doc(&mut conn, &input, 11).unwrap();
        assert!(none.is_none());
        match conflict {
            FloatPluginDocSaveOutcome::Conflict { doc: Some(doc) } => {
                assert_eq!(doc.revision, 1);
                assert_eq!(doc.doc_json, "{\"items\":[]}");
            }
            other => panic!("expected a conflict, got {other:?}"),
        }

        let next = SaveFloatPluginDocInput {
            base_revision: Some(1),
            doc_json: "{\"items\": [1]}".to_string(),
            ..input.clone()
        };
        let (saved_again, _) = save_float_note_plugin_doc(&mut conn, &next, 12).unwrap();
        assert_eq!(saved_again, FloatPluginDocSaveOutcome::Saved { revision: 2 });
        assert_eq!(list_float_note_plugin_docs(&conn, &id).unwrap().len(), 1);

        let bad_key = SaveFloatPluginDocInput {
            plugin_id: "../evil".to_string(),
            ..input.clone()
        };
        assert!(save_float_note_plugin_doc(&mut conn, &bad_key, 13).is_err());
        let orphan = SaveFloatPluginDocInput {
            note_id: new_record_id(),
            ..input
        };
        assert!(save_float_note_plugin_doc(&mut conn, &orphan, 14).is_err());
    }
}

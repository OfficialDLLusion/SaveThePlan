// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Floating notes: frameless, optionally always-on-top note windows (`float_<note id>_<n>`).
//! Any number of notes can be open, each in its own window; "duplicate window" opens a second
//! window of the same note, and both stay in sync through revisions and change events.
//!
//! Write order for every change: validate input and vault paths, commit the database change,
//! then write the mirror files, all under the session lock, then announce the change. A crash
//! after the commit leaves the database ahead of the mirror, which the next save rewrites.
//! Images are written before their record; a failed insert removes a file it just created.

use crate::commands::security_cmds;
use crate::commands::window_cmds::{self, MAIN_WINDOW_LABEL};
use crate::db::float_notes_repo::{
    self, ensure_image_id, ensure_note_id, ContentUpdate, FloatNoteImageRow, FloatNoteRow,
    FLOAT_NOTE_MAX_IMAGES,
};
use crate::domain::float_note_models::{
    FloatNote, FloatNoteChangeKind, FloatNoteChangedEvent, FloatNoteImage, FloatNotePrefsInput,
    FloatNoteSaveOutcome, FloatNoteSummary, FloatPluginDoc, FloatPluginDocChangedEvent,
    FloatPluginDocSaveOutcome, SaveFloatNoteInput, SaveFloatPluginDocInput,
};
use crate::error::AppError;
use crate::instance_guard::{append_startup_diagnostic_log, resolve_preferred_webview_data_dir};
use crate::state::AppState;
use crate::storage::float_note_store::{
    self, ensure_note_write_targets, note_image_path, read_source_image_file,
    sanitize_image_display_name, store_note_image_bytes,
};
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const FLOAT_WINDOW_LABEL_PREFIX: &str = "float_";
pub const FLOAT_NOTE_CHANGED_EVENT: &str = "float_note:changed";
pub const FLOAT_PLUGIN_DOC_CHANGED_EVENT: &str = "float_note:plugin_doc_changed";
pub const FLOAT_PLUGINS_CHANGED_EVENT: &str = "float_plugins:changed";
pub const FLOAT_CLOSE_REQUESTED_EVENT: &str = "float_note:close_requested";

const DEFAULT_WIDTH: f64 = 460.0;
const DEFAULT_HEIGHT: f64 = 380.0;
const MIN_WIDTH: f64 = 240.0;
const MIN_HEIGHT: f64 = 160.0;
const DUPLICATE_OFFSET: f64 = 32.0;
const NOTE_ID_HEADER: &str = "x-stp-note-id";
const FILE_NAME_HEADER: &str = "x-stp-file-name";

static WINDOW_SEQUENCE: AtomicU64 = AtomicU64::new(1);
static RESTORE_DONE: AtomicBool = AtomicBool::new(false);

/// The note id of a floating note window label `float_<32 hex digits>_<number>`.
pub fn note_id_of_float_label(label: &str) -> Option<&str> {
    let rest = label.strip_prefix(FLOAT_WINDOW_LABEL_PREFIX)?;
    let (note_id, sequence) = rest.split_once('_')?;
    let sequence_ok = !sequence.is_empty() && sequence.bytes().all(|b| b.is_ascii_digit());
    (float_notes_repo::is_valid_record_id(note_id) && sequence_ok).then_some(note_id)
}

pub fn is_float_window_label(label: &str) -> bool {
    note_id_of_float_label(label).is_some()
}

fn next_float_window_label(note_id: &str) -> String {
    let sequence = WINDOW_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{FLOAT_WINDOW_LABEL_PREFIX}{note_id}_{sequence}")
}

fn float_windows_of_note(app: &AppHandle, note_id: &str) -> Vec<WebviewWindow> {
    app.webview_windows()
        .into_iter()
        .filter(|(label, _)| note_id_of_float_label(label) == Some(note_id))
        .map(|(_, window)| window)
        .collect()
}

/// The note id of the calling window, which must be a floating note window.
fn note_id_of_caller(window: &WebviewWindow) -> Result<String, AppError> {
    note_id_of_float_label(window.label())
        .map(str::to_string)
        .ok_or_else(|| {
            AppError::Validation("Only floating note windows can do this".to_string())
        })
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

async fn run_blocking<T, F>(work: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| AppError::Storage(format!("Floating note worker failed: {err}")))?
}

pub fn emit_float_note_changed(
    app: &AppHandle,
    note_id: &str,
    revision: i64,
    kind: FloatNoteChangeKind,
    source_label: Option<String>,
) {
    let _ = app.emit(
        FLOAT_NOTE_CHANGED_EVENT,
        FloatNoteChangedEvent {
            note_id: note_id.to_string(),
            revision,
            kind,
            source_label,
        },
    );
}

fn image_to_model(vault_root: &Path, row: &FloatNoteImageRow) -> FloatNoteImage {
    let file_path = note_image_path(vault_root, &row.note_id, &row.blake3_hash, &row.file_ext)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    FloatNoteImage {
        id: row.id.clone(),
        name: row.original_name.clone(),
        mime: row.mime_type.clone(),
        byte_size: row.byte_size,
        width: row.pixel_width,
        height: row.pixel_height,
        sort_order: row.sort_order,
        file_path,
        created_at: row.created_at,
    }
}

fn load_full_note(
    conn: &rusqlite::Connection,
    vault_root: &Path,
    row: FloatNoteRow,
) -> Result<FloatNote, AppError> {
    let images = float_notes_repo::list_float_note_images(conn, &row.id)?
        .iter()
        .map(|img| image_to_model(vault_root, img))
        .collect();
    let plugin_docs = float_notes_repo::list_float_note_plugin_docs(conn, &row.id)?;
    Ok(FloatNote {
        id: row.id,
        title: row.title,
        body: row.body,
        view_mode: row.view_mode,
        canvas_json: row.canvas_json,
        revision: row.revision,
        is_pinned: row.is_pinned,
        opacity_percent: row.opacity_percent,
        created_at: row.created_at,
        updated_at: row.updated_at,
        images,
        plugin_docs,
    })
}

fn get_note_or_missing(
    conn: &rusqlite::Connection,
    vault_root: &Path,
    note_id: &str,
) -> Result<FloatNote, AppError> {
    let row = float_notes_repo::get_float_note_row(conn, note_id)?.ok_or_else(|| {
        AppError::Validation("This floating note no longer exists".to_string())
    })?;
    load_full_note(conn, vault_root, row)
}

/* Rewrites note.md and note.json; a failure is logged and handed back as a warning, because the
database change it follows is already committed and must not be retried as if it had failed */
fn write_mirror_with_root(state: &AppState, vault_root: &Path, note: &FloatNote) -> Option<String> {
    match float_note_store::write_note_mirror(vault_root, note) {
        Ok(()) => None,
        Err(err) => {
            let message = format!(
                "Floating note {} was saved, but its mirror files could not be written: {err}",
                note.id
            );
            append_startup_diagnostic_log(Some(state.app_config_dir()), &message);
            Some(message)
        }
    }
}

/* ---------- windows ---------- */

/// Logical position if a point near the window's top left corner lies on a connected display,
/// so a window never comes back on a display that is gone.
fn visible_position(app: &AppHandle, x: i64, y: i64) -> Option<(f64, f64)> {
    let monitors = app.available_monitors().ok()?;
    let probe_x = x as f64 + 40.0;
    let probe_y = y as f64 + 16.0;
    let on_screen = monitors.iter().any(|monitor| {
        let scale = monitor.scale_factor();
        if !(scale.is_finite() && scale > 0.0) {
            return false;
        }
        let pos = monitor.position();
        let size = monitor.size();
        let left = f64::from(pos.x) / scale;
        let top = f64::from(pos.y) / scale;
        let right = left + f64::from(size.width) / scale;
        let bottom = top + f64::from(size.height) / scale;
        probe_x >= left && probe_x < right && probe_y >= top && probe_y < bottom
    });
    on_screen.then_some((x as f64, y as f64))
}

fn build_float_window(
    app: &AppHandle,
    state: &AppState,
    note: &FloatNoteRow,
    position: Option<(f64, f64)>,
) -> Result<WebviewWindow, AppError> {
    let label = next_float_window_label(&note.id);
    let url = format!("index.html?window=float_note&noteId={}", note.id);
    let data_dir: PathBuf = state
        .webview_data_dir()
        .unwrap_or_else(|| resolve_preferred_webview_data_dir("Default"));
    let width = note
        .window_width
        .map(|w| (w as f64).max(MIN_WIDTH))
        .unwrap_or(DEFAULT_WIDTH);
    let height = note
        .window_height
        .map(|h| (h as f64).max(MIN_HEIGHT))
        .unwrap_or(DEFAULT_HEIGHT);
    let title = if note.title.trim().is_empty() {
        "SaveThePlan · Floating note".to_string()
    } else {
        format!("{} · SaveThePlan", note.title.trim())
    };

    let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(width, height)
        .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(note.is_pinned)
        .visible(false)
        .data_directory(data_dir);
    builder = match position {
        Some((x, y)) => builder.position(x, y),
        None => builder.center(),
    };
    if let Some(default_icon) = app.default_window_icon() {
        builder = builder.icon(default_icon.clone()).map_err(|err| {
            AppError::Storage(format!("Unable to assign the floating note icon: {err}"))
        })?;
    }
    let window = builder.build().map_err(|err| {
        AppError::Storage(format!("Unable to open the floating note window: {err}"))
    })?;
    window_cmds::use_taskbar_sized_icon(&window);

    if state.is_shutting_down() {
        let _ = window.destroy();
        return Err(AppError::Validation("SaveThePlan is closing".to_string()));
    }
    let _ = security_cmds::apply_saved_window_protection(&window, state);
    let _ = window.show();
    let _ = window.set_focus();
    Ok(window)
}

fn open_or_focus_note_window(
    app: &AppHandle,
    state: &AppState,
    note_id: &str,
    force_new_window: bool,
    position_override: Option<(f64, f64)>,
) -> Result<(), AppError> {
    if state.is_shutting_down() {
        return Ok(());
    }
    state.ensure_unlocked()?;
    if !force_new_window {
        if let Some(existing) = float_windows_of_note(app, note_id).into_iter().next() {
            let _ = existing.unminimize();
            let _ = existing.show();
            let _ = existing.set_focus();
            return Ok(());
        }
    }
    let row = {
        let session = state.lock_session();
        let row = float_notes_repo::get_float_note_row(&session.db, note_id)?.ok_or_else(|| {
            AppError::Validation("This floating note no longer exists".to_string())
        })?;
        float_notes_repo::set_float_note_open(&session.db, note_id, true)?;
        row
    };
    let position = position_override.or_else(|| match (row.window_x, row.window_y) {
        (Some(x), Some(y)) => visible_position(app, x, y),
        _ => None,
    });
    build_float_window(app, state, &row, position)?;
    Ok(())
}

/// Opens the note's window or focuses one that is already open. Without a note id a new, empty
/// note is created first. Returns the note id.
#[tauri::command]
pub async fn open_float_note_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: Option<String>,
) -> Result<String, AppError> {
    state.ensure_unlocked()?;
    let state_cloned = state.inner().clone();
    run_blocking(move || {
        let id = match note_id {
            Some(id) => {
                ensure_note_id(&id)?;
                id
            }
            None => {
                let id = float_notes_repo::new_record_id();
                let note = {
                    let session = state_cloned.lock_session();
                    let vault_root = session.bootstrap.active_vault_dir.clone();
                    ensure_note_write_targets(&vault_root, &id)?;
                    let row = float_notes_repo::insert_float_note(&session.db, &id, now_ms())?;
                    let note = load_full_note(&session.db, &vault_root, row)?;
                    let _ = write_mirror_with_root(&state_cloned, &vault_root, &note);
                    note
                };
                state_cloned.note_vault_write();
                emit_float_note_changed(&app, &id, note.revision, FloatNoteChangeKind::Created, None);
                id
            }
        };
        open_or_focus_note_window(&app, &state_cloned, &id, false, None)?;
        Ok(id)
    })
    .await
}

/// Opens one more window of the calling window's note, offset a little; both stay in sync.
#[tauri::command]
pub async fn duplicate_float_note_window_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let note_id = note_id_of_caller(&window)?;
    let position = window
        .outer_position()
        .ok()
        .zip(window.scale_factor().ok())
        .map(|(pos, scale)| {
            let logical = pos.to_logical::<f64>(scale);
            (logical.x + DUPLICATE_OFFSET, logical.y + DUPLICATE_OFFSET)
        });
    let state_cloned = state.inner().clone();
    run_blocking(move || open_or_focus_note_window(&app, &state_cloned, &note_id, true, position))
        .await
}

/// Reopens the notes that had a window when SaveThePlan last closed. Runs once per start; the
/// main window calls it after the workspace is unlocked.
#[tauri::command]
pub async fn restore_float_note_windows_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, AppError> {
    state.ensure_unlocked()?;
    if RESTORE_DONE.swap(true, Ordering::SeqCst) {
        return Ok(0);
    }
    let state_cloned = state.inner().clone();
    run_blocking(move || {
        let ids = {
            let session = state_cloned.lock_session();
            float_notes_repo::list_open_float_note_ids(&session.db)?
        };
        let mut opened = 0;
        for id in ids {
            match open_or_focus_note_window(&app, &state_cloned, &id, false, None) {
                Ok(()) => opened += 1,
                Err(err) => append_startup_diagnostic_log(
                    Some(state_cloned.app_config_dir()),
                    &format!("Floating note {id} could not be reopened: {err}"),
                ),
            }
        }
        Ok(opened)
    })
    .await
}

/// Closes the calling floating note window. When it was the last window of its note, the note
/// will not reopen at the next start.
#[tauri::command]
pub async fn close_float_note_window_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let note_id = note_id_of_caller(&window)?;
    let others_open = float_windows_of_note(&app, &note_id)
        .iter()
        .any(|w| w.label() != window.label());
    if !others_open && !state.is_shutting_down() {
        let state_cloned = state.inner().clone();
        let id = note_id.clone();
        let _ = run_blocking(move || {
            let session = state_cloned.lock_session();
            float_notes_repo::set_float_note_open(&session.db, &id, false)
        })
        .await;
    }
    let _ = window.hide();
    let _ = window.destroy();
    Ok(())
}

/// Brings the main window to the front, for the "unlock in SaveThePlan" hint of a locked note.
#[tauri::command]
pub fn focus_main_window_cmd(app: AppHandle) -> Result<(), AppError> {
    if app.get_webview_window(MAIN_WINDOW_LABEL).is_some() {
        window_cmds::focus_main_window(&app);
    }
    Ok(())
}

/// Pins the calling window above all other windows (or releases it) and remembers the choice,
/// opacity and view as the defaults of the next window of this note.
#[tauri::command]
pub async fn set_float_note_prefs_cmd(
    window: WebviewWindow,
    state: State<'_, AppState>,
    input: FloatNotePrefsInput,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&input.note_id)?;
    if let (Some(pinned), Some(caller_note)) = (input.is_pinned, note_id_of_float_label(window.label())) {
        if caller_note == input.note_id {
            window.set_always_on_top(pinned).map_err(|err| {
                AppError::Storage(format!("Unable to pin the floating note window: {err}"))
            })?;
        }
    }
    let state_cloned = state.inner().clone();
    run_blocking(move || {
        {
            let session = state_cloned.lock_session();
            float_notes_repo::update_float_note_prefs(
                &session.db,
                &input.note_id,
                input.is_pinned,
                input.opacity_percent,
                input.view_mode.as_deref(),
            )?;
        }
        state_cloned.note_vault_write();
        Ok(())
    })
    .await
}

/// Remembers where the calling window is and how large it is (logical pixels), read from the
/// window itself rather than taken from the page.
#[tauri::command]
pub async fn save_float_window_geometry_cmd(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let note_id = note_id_of_caller(&window)?;
    if window.is_minimized().unwrap_or(false) || window.is_maximized().unwrap_or(false) {
        return Ok(());
    }
    let scale = window
        .scale_factor()
        .map_err(|err| AppError::Storage(format!("Unable to read the window scale: {err}")))?;
    let position = window
        .outer_position()
        .map_err(|err| AppError::Storage(format!("Unable to read the window position: {err}")))?
        .to_logical::<f64>(scale);
    let size = window
        .inner_size()
        .map_err(|err| AppError::Storage(format!("Unable to read the window size: {err}")))?
        .to_logical::<f64>(scale);
    let state_cloned = state.inner().clone();
    run_blocking(move || {
        {
            let session = state_cloned.lock_session();
            float_notes_repo::update_float_note_geometry(
                &session.db,
                &note_id,
                position.x.round() as i64,
                position.y.round() as i64,
                size.width.round() as i64,
                size.height.round() as i64,
            )?;
        }
        state_cloned.note_vault_write();
        Ok(())
    })
    .await
}

/* ---------- notes ---------- */

#[tauri::command]
pub async fn list_float_notes_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<FloatNoteSummary>, AppError> {
    state.ensure_unlocked()?;
    let state_cloned = state.inner().clone();
    let rows = run_blocking(move || {
        let session = state_cloned.lock_session();
        float_notes_repo::list_float_note_rows(&session.db)
    })
    .await?;
    let open_ids: Vec<String> = app
        .webview_windows()
        .keys()
        .filter_map(|label| note_id_of_float_label(label).map(str::to_string))
        .collect();
    Ok(rows
        .into_iter()
        .map(|row| FloatNoteSummary {
            is_open_now: open_ids.contains(&row.id),
            id: row.id,
            title: row.title,
            preview: row.preview,
            image_count: row.image_count,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
        .collect())
}

#[tauri::command]
pub async fn get_float_note_cmd(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<FloatNote, AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&note_id)?;
    let state_cloned = state.inner().clone();
    run_blocking(move || {
        let session = state_cloned.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        get_note_or_missing(&session.db, &vault_root, &note_id)
    })
    .await
}

/// Saves title, text and canvas layout of a note. A window whose base revision is outdated gets
/// the stored note back to merge with and saves again.
#[tauri::command]
pub async fn save_float_note_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    input: SaveFloatNoteInput,
) -> Result<FloatNoteSaveOutcome, AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&input.note_id)?;
    let source_label = window.label().to_string();
    let state_cloned = state.inner().clone();
    let (outcome, saved_revision) = run_blocking(move || {
        let session = state_cloned.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        ensure_note_write_targets(&vault_root, &input.note_id)?;
        match float_notes_repo::update_float_note_content(&session.db, &input, now_ms())? {
            ContentUpdate::Saved {
                revision,
                updated_at,
            } => {
                let note = get_note_or_missing(&session.db, &vault_root, &input.note_id)?;
                let mirror_error = write_mirror_with_root(&state_cloned, &vault_root, &note);
                drop(session);
                state_cloned.note_vault_write();
                Ok((
                    FloatNoteSaveOutcome::Saved {
                        revision,
                        updated_at,
                        mirror_error,
                    },
                    Some(revision),
                ))
            }
            ContentUpdate::Conflict => {
                let note = get_note_or_missing(&session.db, &vault_root, &input.note_id)?;
                Ok((FloatNoteSaveOutcome::Conflict { note }, None))
            }
            ContentUpdate::NotFound => Err(AppError::Validation(
                "This floating note no longer exists".to_string(),
            )),
        }
    })
    .await?;
    if let (Some(revision), FloatNoteSaveOutcome::Saved { .. }) = (saved_revision, &outcome) {
        let note_id = note_id_of_float_label(&source_label)
            .map(str::to_string)
            .unwrap_or_default();
        if !note_id.is_empty() {
            emit_float_note_changed(
                &app,
                &note_id,
                revision,
                FloatNoteChangeKind::Content,
                Some(source_label),
            );
        }
    }
    Ok(outcome)
}

/// Deletes a note with its images, plugin documents and mirror folder, after closing its
/// windows. The database row goes first; the folder follows through the vault trash.
#[tauri::command]
pub async fn delete_float_note_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&note_id)?;
    for window in float_windows_of_note(&app, &note_id) {
        let _ = window.hide();
        let _ = window.destroy();
    }
    let state_cloned = state.inner().clone();
    let id = note_id.clone();
    let folder_warning = run_blocking(move || {
        let mut session = state_cloned.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        let removed = float_notes_repo::delete_float_note(&mut session.db, &id)?;
        if removed.is_none() {
            return Ok(None);
        }
        let warning = float_note_store::remove_note_folder(&vault_root, &id)
            .err()
            .map(|err| format!("Floating note {id} was deleted, but its folder stays: {err}"));
        drop(session);
        state_cloned.note_vault_write();
        Ok(warning)
    })
    .await?;
    if let Some(message) = folder_warning {
        append_startup_diagnostic_log(Some(state.app_config_dir()), &message);
    }
    emit_float_note_changed(&app, &note_id, 0, FloatNoteChangeKind::Deleted, None);
    Ok(())
}

/* ---------- images ---------- */

/* Stores one image of a note: file first, then its record, then the mirror; an identical image
already in the note is returned instead of a second copy */
fn add_image_bytes(
    state: &AppState,
    note_id: &str,
    display_name: &str,
    bytes: &[u8],
) -> Result<FloatNoteImage, AppError> {
    let mut session = state.lock_session();
    let vault_root = session.bootstrap.active_vault_dir.clone();
    ensure_note_write_targets(&vault_root, note_id)?;
    if float_notes_repo::get_float_note_row(&session.db, note_id)?.is_none() {
        return Err(AppError::Validation(
            "This floating note no longer exists".to_string(),
        ));
    }
    let hash = blake3::hash(bytes).to_hex().to_string();
    if let Some(existing) =
        float_notes_repo::find_float_note_image_by_hash(&session.db, note_id, &hash)?
    {
        return Ok(image_to_model(&vault_root, &existing));
    }
    if float_notes_repo::count_float_note_images(&session.db, note_id)? >= FLOAT_NOTE_MAX_IMAGES {
        return Err(AppError::Validation(format!(
            "A floating note holds at most {FLOAT_NOTE_MAX_IMAGES} images"
        )));
    }
    let existed_before = float_note_store::sniff_image(bytes)
        .and_then(|s| note_image_path(&vault_root, note_id, &hash, s.ext).ok())
        .is_some_and(|p| p.exists());
    let stored = store_note_image_bytes(&vault_root, note_id, bytes)?;
    let row = FloatNoteImageRow {
        note_id: note_id.to_string(),
        id: float_notes_repo::new_record_id(),
        blake3_hash: stored.blake3_hash.clone(),
        file_ext: stored.ext.to_string(),
        mime_type: stored.mime.to_string(),
        original_name: sanitize_image_display_name(display_name, stored.ext),
        byte_size: stored.byte_size,
        pixel_width: stored.width,
        pixel_height: stored.height,
        sort_order: 0,
        created_at: now_ms(),
    };
    if let Err(err) = float_notes_repo::insert_float_note_image(&mut session.db, &row) {
        if !existed_before {
            let _ = std::fs::remove_file(&stored.path);
        }
        return Err(err);
    }
    let note = get_note_or_missing(&session.db, &vault_root, note_id)?;
    let _ = write_mirror_with_root(state, &vault_root, &note);
    drop(session);
    state.note_vault_write();
    Ok(image_to_model(&vault_root, &row))
}

fn finish_image_change(app: &AppHandle, state: &AppState, note_id: &str, source: Option<String>) {
    let revision = {
        let session = state.lock_session();
        float_notes_repo::get_float_note_row(&session.db, note_id)
            .ok()
            .flatten()
            .map(|row| row.revision)
            .unwrap_or(0)
    };
    emit_float_note_changed(app, note_id, revision, FloatNoteChangeKind::Images, source);
}

fn add_image_files(
    state: &AppState,
    note_id: &str,
    paths: &[String],
) -> Result<Vec<FloatNoteImage>, AppError> {
    let mut added = Vec::new();
    for raw in paths {
        let path = Path::new(raw.trim());
        let bytes = read_source_image_file(path)?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        added.push(add_image_bytes(state, note_id, &name, &bytes)?);
    }
    Ok(added)
}

/// Adds images the user dropped in from Windows Explorer (approved by the drop event).
#[tauri::command]
pub async fn add_float_note_images_from_paths_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    paths: Vec<String>,
) -> Result<Vec<FloatNoteImage>, AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&note_id)?;
    if paths.is_empty() || paths.len() > 50 {
        return Err(AppError::Validation(
            "Drop between 1 and 50 images at a time".to_string(),
        ));
    }
    state.ensure_source_files_approved(
        paths.iter().map(String::as_str),
        crate::domain::source_registry::UNAPPROVED_ATTACHMENT_MESSAGE,
    )?;
    let source = Some(window.label().to_string());
    let state_cloned = state.inner().clone();
    let id = note_id.clone();
    let result = run_blocking(move || add_image_files(&state_cloned, &id, &paths)).await;
    finish_image_change(&app, &state, &note_id, source);
    result
}

/// Lets the user pick images with the Windows file dialog and adds them to the note.
#[tauri::command]
pub async fn pick_float_note_images_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    title: Option<String>,
) -> Result<Vec<FloatNoteImage>, AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&note_id)?;
    let dialog_title = title
        .map(|t| t.chars().take(120).collect::<String>())
        .unwrap_or_else(|| "Add images".to_string());
    let parent = window.clone();
    let picked: Vec<String> = run_blocking(move || {
        let chosen = rfd::FileDialog::new()
            .set_parent(&parent)
            .set_title(&dialog_title)
            .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp", "bmp"])
            .pick_files();
        Ok(chosen
            .unwrap_or_default()
            .into_iter()
            .take(50)
            .map(|p| p.to_string_lossy().to_string())
            .collect())
    })
    .await?;
    if picked.is_empty() {
        return Ok(Vec::new());
    }
    state.approve_source_files(&picked);
    let source = Some(window.label().to_string());
    let state_cloned = state.inner().clone();
    let id = note_id.clone();
    let result = run_blocking(move || add_image_files(&state_cloned, &id, &picked)).await;
    finish_image_change(&app, &state, &note_id, source);
    result
}

fn header_text(request: &tauri::ipc::Request<'_>, name: &str) -> Option<String> {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
}

/* File names travel percent encoded (encodeURIComponent) because header values are ASCII */
fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Adds an image pasted from the clipboard. The page sends the raw bytes as the request body and
/// the note id and file name as headers; the bytes are checked like any other image.
#[tauri::command]
pub async fn add_float_note_image_bytes_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<FloatNoteImage, AppError> {
    state.ensure_unlocked()?;
    let note_id = header_text(&request, NOTE_ID_HEADER)
        .ok_or_else(|| AppError::Validation("The note id is missing".to_string()))?;
    ensure_note_id(&note_id)?;
    let name = header_text(&request, FILE_NAME_HEADER)
        .map(|raw| percent_decode(&raw))
        .unwrap_or_default();
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::Validation(
            "The pasted image did not arrive as raw bytes".to_string(),
        ));
    };
    let bytes = bytes.clone();
    let source = Some(window.label().to_string());
    let state_cloned = state.inner().clone();
    let id = note_id.clone();
    let result = run_blocking(move || add_image_bytes(&state_cloned, &id, &name, &bytes)).await;
    finish_image_change(&app, &state, &note_id, source);
    result
}

#[tauri::command]
pub async fn remove_float_note_image_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    image_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&note_id)?;
    ensure_image_id(&image_id)?;
    let source = Some(window.label().to_string());
    let state_cloned = state.inner().clone();
    let id = note_id.clone();
    run_blocking(move || {
        let mut session = state_cloned.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        ensure_note_write_targets(&vault_root, &id)?;
        let Some(removed) =
            float_notes_repo::delete_float_note_image(&mut session.db, &id, &image_id, now_ms())?
        else {
            return Ok(());
        };
        if let Err(err) = float_note_store::remove_note_image_file(
            &vault_root,
            &id,
            &removed.blake3_hash,
            &removed.file_ext,
        ) {
            append_startup_diagnostic_log(
                Some(state_cloned.app_config_dir()),
                &format!("An image of floating note {id} was removed, but its file stays: {err}"),
            );
        }
        let note = get_note_or_missing(&session.db, &vault_root, &id)?;
        let _ = write_mirror_with_root(&state_cloned, &vault_root, &note);
        drop(session);
        state_cloned.note_vault_write();
        Ok(())
    })
    .await?;
    finish_image_change(&app, &state, &note_id, source);
    Ok(())
}

#[tauri::command]
pub async fn reorder_float_note_images_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    ordered_ids: Vec<String>,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&note_id)?;
    if ordered_ids.len() > FLOAT_NOTE_MAX_IMAGES as usize {
        return Err(AppError::Validation("Too many images".to_string()));
    }
    for id in &ordered_ids {
        ensure_image_id(id)?;
    }
    let source = Some(window.label().to_string());
    let state_cloned = state.inner().clone();
    let id = note_id.clone();
    run_blocking(move || {
        let mut session = state_cloned.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        float_notes_repo::reorder_float_note_images(&mut session.db, &id, &ordered_ids)?;
        let note = get_note_or_missing(&session.db, &vault_root, &id)?;
        let _ = write_mirror_with_root(&state_cloned, &vault_root, &note);
        drop(session);
        state_cloned.note_vault_write();
        Ok(())
    })
    .await?;
    finish_image_change(&app, &state, &note_id, source);
    Ok(())
}

/// Image bytes for plugin views, which get them over postMessage instead of a file URL.
#[tauri::command]
pub async fn read_float_note_image_cmd(
    state: State<'_, AppState>,
    note_id: String,
    image_id: String,
) -> Result<tauri::ipc::Response, AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&note_id)?;
    ensure_image_id(&image_id)?;
    let state_cloned = state.inner().clone();
    let bytes = run_blocking(move || {
        let (vault_root, image) = {
            let session = state_cloned.lock_session();
            let image = float_notes_repo::get_float_note_image(&session.db, &note_id, &image_id)?
                .ok_or_else(|| AppError::Validation("This image is not part of the note".to_string()))?;
            (session.bootstrap.active_vault_dir.clone(), image)
        };
        float_note_store::read_note_image_bytes(
            &vault_root,
            &note_id,
            &image_id,
            &image.blake3_hash,
            &image.file_ext,
        )
    })
    .await?;
    Ok(tauri::ipc::Response::new(bytes))
}

/* ---------- plugin documents ---------- */

#[tauri::command]
pub async fn get_float_plugin_doc_cmd(
    state: State<'_, AppState>,
    note_id: String,
    plugin_id: String,
    view_id: String,
) -> Result<Option<FloatPluginDoc>, AppError> {
    state.ensure_unlocked()?;
    let state_cloned = state.inner().clone();
    run_blocking(move || {
        let session = state_cloned.lock_session();
        float_notes_repo::get_float_note_plugin_doc(&session.db, &note_id, &plugin_id, &view_id)
    })
    .await
}

/// Saves the document of a plugin view (opaque JSON, at most 4 MiB) with the same revision rule
/// as the note text, mirrors it to `plugins\<plugin>.<view>.json` and tells the other windows.
#[tauri::command]
pub async fn save_float_plugin_doc_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    input: SaveFloatPluginDocInput,
) -> Result<FloatPluginDocSaveOutcome, AppError> {
    state.ensure_unlocked()?;
    ensure_note_id(&input.note_id)?;
    let source_label = window.label().to_string();
    let state_cloned = state.inner().clone();
    let event_key = (
        input.note_id.clone(),
        input.plugin_id.clone(),
        input.view_id.clone(),
    );
    let outcome = run_blocking(move || {
        let mut session = state_cloned.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        ensure_note_write_targets(&vault_root, &input.note_id)?;
        let (outcome, stored_doc) =
            float_notes_repo::save_float_note_plugin_doc(&mut session.db, &input, now_ms())?;
        if let Some(doc) = stored_doc {
            if let Err(err) = float_note_store::write_plugin_doc_mirror(
                &vault_root,
                &input.note_id,
                &input.plugin_id,
                &input.view_id,
                &doc,
            ) {
                append_startup_diagnostic_log(
                    Some(state_cloned.app_config_dir()),
                    &format!(
                        "A plugin document of floating note {} was saved, but its mirror file could not be written: {err}",
                        input.note_id
                    ),
                );
            }
            drop(session);
            state_cloned.note_vault_write();
        }
        Ok(outcome)
    })
    .await?;
    if let FloatPluginDocSaveOutcome::Saved { revision } = &outcome {
        let _ = app.emit(
            FLOAT_PLUGIN_DOC_CHANGED_EVENT,
            FloatPluginDocChangedEvent {
                note_id: event_key.0,
                plugin_id: event_key.1,
                view_id: event_key.2,
                revision: *revision,
                source_label: Some(source_label),
            },
        );
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_only_float_window_labels() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(note_id_of_float_label(&format!("float_{id}_1")), Some(id));
        assert_eq!(note_id_of_float_label(&format!("float_{id}_123")), Some(id));
        assert!(note_id_of_float_label(&format!("float_{id}_")).is_none());
        assert!(note_id_of_float_label(&format!("float_{id}")).is_none());
        assert!(note_id_of_float_label("main").is_none());
        assert!(note_id_of_float_label("project_plan").is_none());
        assert!(note_id_of_float_label("float_x_1").is_none());
        assert!(note_id_of_float_label(&format!("float_{id}_1a")).is_none());
        let label = next_float_window_label(id);
        assert!(is_float_window_label(&label));
    }

    #[test]
    fn decodes_percent_encoded_file_names() {
        assert_eq!(percent_decode("Bildschirmfoto%20(1).png"), "Bildschirmfoto (1).png");
        assert_eq!(percent_decode("%C3%BCber.png"), "über.png");
        assert_eq!(percent_decode("broken%2"), "broken%2");
        assert_eq!(percent_decode("%zz.png"), "%zz.png");
    }
}

// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tauri IPC commands for universal Win32 display affinity, Argon2id App Password Lock,
//! switchable protections (Privacy Veil, auto-lock, lock triggers, clipboard clearing),
//! optional per project and per channel passwords, and Ambient Workspace Seed management.

use crate::commands::window_cmds::{emit_security_changed, emit_workspace_sync};
use crate::db::content_locks_repo;
use crate::db::theme_repo::{
    clear_password_lock, get_screen_protection_preference, get_stored_security_record,
    set_password_lock_hash, set_screen_protection_preference, set_security_preferences,
};
use crate::domain::models::{
    AmbientSeedSummary, ContentLockKind, ContentLockState, SecurityPreferencesInput,
    SecuritySettings, WorkspaceSyncScope,
};
use crate::domain::password_lock::{hash_app_password, verify_app_password};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::ambient_workspace_seed::{
    apply_ambient_workspace_seed, remove_ambient_workspace_seed,
};
use savetheplan_security::{get_window_capture_protection, set_window_capture_protection};
use tauri::{AppHandle, Manager, State, WebviewWindow};

pub fn extract_raw_window_hwnd(window: &WebviewWindow) -> Result<isize, AppError> {
    let win_hwnd = window
        .hwnd()
        .map_err(|err| AppError::Security(format!("Failed to read native window HWND: {err}")))?;
    Ok(win_hwnd.0 as isize)
}

pub fn apply_saved_window_protection(
    window: &WebviewWindow,
    state: &AppState,
) -> Result<(), AppError> {
    let (enabled, _) = {
        let session = state.lock_session();
        get_screen_protection_preference(&session.db)?
    };
    let raw_hwnd = extract_raw_window_hwnd(window)?;
    set_window_capture_protection(raw_hwnd, enabled)?;
    Ok(())
}

pub fn apply_window_protection_to_all_open_windows(
    app: &AppHandle,
    enabled: bool,
) -> Result<bool, AppError> {
    let windows = app.webview_windows();
    if windows.is_empty() {
        return Ok(false);
    }

    let mut all_protected = true;
    for win in windows.values() {
        let raw_hwnd = extract_raw_window_hwnd(win)?;
        let status = set_window_capture_protection(raw_hwnd, enabled)?;
        if !status.is_protected {
            all_protected = false;
        }
    }
    Ok(enabled && all_protected)
}

pub fn query_all_open_windows_protected_live(app: &AppHandle) -> bool {
    let windows = app.webview_windows();
    if windows.is_empty() {
        return false;
    }

    for win in windows.values() {
        let Ok(raw_hwnd) = extract_raw_window_hwnd(win) else {
            return false;
        };
        let Ok(status) = get_window_capture_protection(raw_hwnd) else {
            return false;
        };
        if !status.is_protected {
            return false;
        }
    }
    true
}

pub fn build_security_settings_snapshot(
    app: &AppHandle,
    state: &AppState,
) -> Result<SecuritySettings, AppError> {
    let rec = {
        let session = state.lock_session();
        get_stored_security_record(&session.db)?
    };
    let live_protected = query_all_open_windows_protected_live(app);
    let is_locked = rec.password_lock_enabled && !state.is_unlocked();

    Ok(SecuritySettings {
        screen_protection_enabled: rec.screen_protection_enabled,
        is_window_protected_live: live_protected,
        password_lock_enabled: rec.password_lock_enabled,
        is_app_locked: is_locked,
        ambient_seed_enabled: rec.ambient_seed_enabled,
        last_ambient_seed_at: rec.last_ambient_seed_at,
        privacy_veil_enabled: rec.privacy_veil_enabled,
        auto_lock_minutes: rec.auto_lock_minutes,
        lock_on_minimize: rec.lock_on_minimize,
        lock_on_session_lock: rec.lock_on_session_lock,
        clipboard_clear_seconds: rec.clipboard_clear_seconds,
        updated_at: rec.updated_at,
    })
}

#[tauri::command]
pub fn get_security_settings_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SecuritySettings, AppError> {
    build_security_settings_snapshot(&app, &state)
}

#[tauri::command]
pub fn set_screen_capture_protection_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<SecuritySettings, AppError> {
    state.ensure_unlocked()?;

    let _ = apply_window_protection_to_all_open_windows(&app, enabled)?;
    {
        let session = state.lock_session();
        set_screen_protection_preference(&session.db, enabled)?;
    }

    emit_security_changed(&app);
    build_security_settings_snapshot(&app, &state)
}

#[tauri::command]
pub fn set_app_password_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    current_password: Option<String>,
    new_password: String,
) -> Result<SecuritySettings, AppError> {
    state.ensure_unlocked()?;

    let existing = {
        let session = state.lock_session();
        get_stored_security_record(&session.db)?
    };

    if existing.password_lock_enabled {
        let provided_current = current_password.unwrap_or_default();
        /* The session lock above is already released; the back-off lock is taken last */
        if !state.verify_password_with_backoff(|| {
            verify_app_password(provided_current, &existing.password_hash)
        })? {
            return Err(AppError::Security(
                "Current password is incorrect".to_string(),
            ));
        }
    }

    let phc_hash = hash_app_password(new_password)?;
    {
        let session = state.lock_session();
        set_password_lock_hash(&session.db, &phc_hash)?;
    }
    state.set_unlocked(true);

    emit_security_changed(&app);
    build_security_settings_snapshot(&app, &state)
}

#[tauri::command]
pub fn remove_app_password_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    current_password: String,
) -> Result<SecuritySettings, AppError> {
    state.ensure_unlocked()?;

    let existing = {
        let session = state.lock_session();
        get_stored_security_record(&session.db)?
    };

    if existing.password_lock_enabled
        && !state.verify_password_with_backoff(|| {
            verify_app_password(current_password, &existing.password_hash)
        })?
    {
        return Err(AppError::Security(
            "Current password is incorrect".to_string(),
        ));
    }

    {
        let session = state.lock_session();
        clear_password_lock(&session.db)?;
    }
    state.set_unlocked(true);

    emit_security_changed(&app);
    build_security_settings_snapshot(&app, &state)
}

#[tauri::command]
pub fn unlock_app_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
) -> Result<SecuritySettings, AppError> {
    let rec = {
        let session = state.lock_session();
        get_stored_security_record(&session.db)?
    };

    /* Wrong passwords start an exponential back-off shared with the change and remove commands */
    if rec.password_lock_enabled
        && !state
            .verify_password_with_backoff(|| verify_app_password(password, &rec.password_hash))?
    {
        return Err(AppError::Security(
            "Incorrect password. Please try again.".to_string(),
        ));
    }

    state.set_unlocked(true);
    emit_security_changed(&app);
    emit_workspace_sync(&app, WorkspaceSyncScope::Projects, None, None);
    build_security_settings_snapshot(&app, &state)
}

#[tauri::command]
pub fn lock_app_now_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SecuritySettings, AppError> {
    let rec = {
        let session = state.lock_session();
        get_stored_security_record(&session.db)?
    };

    if !rec.password_lock_enabled {
        return Err(AppError::Validation(
            "Configure an app password before locking the workspace".to_string(),
        ));
    }

    state.set_unlocked(false);
    emit_security_changed(&app);
    build_security_settings_snapshot(&app, &state)
}

/// Locks everything a lock trigger covers (minimizing, Win+L, standby, inactivity): the app if
/// an App Password is set, and every project and channel opened with its password. Does nothing
/// visible when neither is the case. Never takes the session mutex while the unlock set is held.
pub fn lock_workspace_for_trigger(app: &AppHandle, state: &AppState) {
    let password_lock_enabled = {
        let session = state.lock_session();
        get_stored_security_record(&session.db)
            .map(|rec| rec.password_lock_enabled)
            .unwrap_or(true)
    };
    let had_open_content = {
        let unlocks = state.0.content_unlocks.lock();
        !unlocks.projects.is_empty() || !unlocks.categories.is_empty()
    };
    let app_was_unlocked = state.is_unlocked();
    if password_lock_enabled && app_was_unlocked {
        state.set_unlocked(false);
    } else {
        state.relock_all_content();
    }
    if (password_lock_enabled && app_was_unlocked) || had_open_content {
        emit_security_changed(app);
        emit_workspace_sync(app, WorkspaceSyncScope::Projects, None, None);
        emit_workspace_sync(app, WorkspaceSyncScope::Kanban, None, None);
    }
}

#[tauri::command]
pub fn update_security_preferences_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SecurityPreferencesInput,
) -> Result<SecuritySettings, AppError> {
    state.ensure_unlocked()?;
    let rec = {
        let session = state.lock_session();
        set_security_preferences(&session.db, &input)?
    };
    state.cache_lock_triggers(rec.lock_on_minimize, rec.lock_on_session_lock);
    emit_security_changed(&app);
    build_security_settings_snapshot(&app, &state)
}

/// Locks the app (with an App Password) or at least every opened project and channel; used by
/// the inactivity timer of the frontend.
#[tauri::command]
pub fn lock_for_inactivity_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SecuritySettings, AppError> {
    lock_workspace_for_trigger(&app, &state);
    build_security_settings_snapshot(&app, &state)
}

/// Remembers the clipboard content SaveThePlan just copied and empties the clipboard after the
/// configured delay, unless anything was copied since. Off when the delay is 0.
#[tauri::command]
pub fn arm_clipboard_clear_cmd(state: State<'_, AppState>) -> Result<(), AppError> {
    let delay_secs = {
        let session = state.lock_session();
        get_stored_security_record(&session.db)?.clipboard_clear_seconds
    };
    if delay_secs <= 0 {
        return Ok(());
    }
    let sequence = savetheplan_security::clipboard_sequence_number();
    if sequence == 0 {
        return Ok(());
    }
    let delay = std::time::Duration::from_secs(delay_secs.unsigned_abs());
    std::thread::Builder::new()
        .name("savetheplan_clipboard_clear".to_string())
        .spawn(move || {
            std::thread::sleep(delay);
            /* A failure only means the clipboard stays as it is */
            let _ = savetheplan_security::clear_clipboard_if_unchanged(sequence);
        })
        .map_err(|err| AppError::Security(format!("Cannot schedule clipboard clearing: {err}")))?;
    Ok(())
}

#[tauri::command]
pub fn get_content_locks_cmd(state: State<'_, AppState>) -> Result<ContentLockState, AppError> {
    state.ensure_unlocked()?;
    let session = state.lock_session();
    state.content_lock_state(&session.db)
}

fn validate_lock_target(target_id: &str) -> Result<&str, AppError> {
    let trimmed = target_id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(AppError::Validation(
            "Invalid project or channel id".to_string(),
        ));
    }
    Ok(trimmed)
}

/// Checks a project or channel password with the shared back-off. `Ok(true)` when the item has
/// no password at all.
fn verify_content_password(
    state: &AppState,
    kind: ContentLockKind,
    target_id: &str,
    password: String,
) -> Result<bool, AppError> {
    let stored = {
        let session = state.lock_session();
        content_locks_repo::get_lock_hash(&session.db, kind, target_id)?
    };
    let Some(stored_hash) = stored else {
        return Ok(true);
    };
    /* The session lock above is already released; the back-off lock is taken last */
    state.verify_password_with_backoff(|| verify_app_password(password, &stored_hash))
}

fn announce_content_lock_change(app: &AppHandle, kind: ContentLockKind, target_id: &str) {
    emit_security_changed(app);
    match kind {
        ContentLockKind::Project => emit_workspace_sync(
            app,
            WorkspaceSyncScope::Projects,
            Some(target_id.to_string()),
            None,
        ),
        ContentLockKind::Category => {
            emit_workspace_sync(
                app,
                WorkspaceSyncScope::Entries,
                None,
                Some(target_id.to_string()),
            );
            /* Tasks tied to the channel appear on or vanish from the plan */
            emit_workspace_sync(app, WorkspaceSyncScope::Kanban, None, None);
        }
    }
}

/// Sets or changes the password of one project (server) or channel. Changing it needs the
/// current one; a channel inside a closed project needs the project opened first.
#[tauri::command]
pub fn set_content_password_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ContentLockKind,
    target_id: String,
    current_password: Option<String>,
    new_password: String,
) -> Result<ContentLockState, AppError> {
    state.ensure_unlocked()?;
    let target_id = validate_lock_target(&target_id)?.to_string();
    {
        let session = state.lock_session();
        let item = match kind {
            ContentLockKind::Project => content_locks_repo::ContentRef::Project(&target_id),
            ContentLockKind::Category => content_locks_repo::ContentRef::Category(&target_id),
        };
        /* An item that is already locked is checked through its current password below */
        if content_locks_repo::get_lock_hash(&session.db, kind, &target_id)?.is_none() {
            state.ensure_content_access(&session.db, item)?;
        }
    }
    if !verify_content_password(
        &state,
        kind,
        &target_id,
        current_password.unwrap_or_default(),
    )? {
        return Err(AppError::Security(
            "Current password is incorrect".to_string(),
        ));
    }

    let phc_hash = hash_app_password(new_password)?;
    {
        let session = state.lock_session();
        content_locks_repo::set_lock_hash(&session.db, kind, &target_id, &phc_hash)?;
    }
    /* Whoever just set the password keeps the item open until it is locked again */
    state.mark_content_unlocked(kind, &target_id);
    announce_content_lock_change(&app, kind, &target_id);
    let session = state.lock_session();
    state.content_lock_state(&session.db)
}

#[tauri::command]
pub fn remove_content_password_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ContentLockKind,
    target_id: String,
    current_password: String,
) -> Result<ContentLockState, AppError> {
    state.ensure_unlocked()?;
    let target_id = validate_lock_target(&target_id)?.to_string();
    if !verify_content_password(&state, kind, &target_id, current_password)? {
        return Err(AppError::Security(
            "Current password is incorrect".to_string(),
        ));
    }
    {
        let session = state.lock_session();
        content_locks_repo::clear_lock(&session.db, kind, &target_id)?;
    }
    state.relock_content(kind, &target_id);
    announce_content_lock_change(&app, kind, &target_id);
    let session = state.lock_session();
    state.content_lock_state(&session.db)
}

#[tauri::command]
pub fn unlock_content_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ContentLockKind,
    target_id: String,
    password: String,
) -> Result<ContentLockState, AppError> {
    state.ensure_unlocked()?;
    let target_id = validate_lock_target(&target_id)?.to_string();
    if !verify_content_password(&state, kind, &target_id, password)? {
        return Err(AppError::Security(
            "Incorrect password. Please try again.".to_string(),
        ));
    }
    state.mark_content_unlocked(kind, &target_id);
    announce_content_lock_change(&app, kind, &target_id);
    let session = state.lock_session();
    state.content_lock_state(&session.db)
}

/// Closes one opened project or channel again, or all of them when no item is named.
#[tauri::command]
pub fn relock_content_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: Option<ContentLockKind>,
    target_id: Option<String>,
) -> Result<ContentLockState, AppError> {
    state.ensure_unlocked()?;
    match (kind, target_id.as_deref()) {
        (Some(kind), Some(raw_id)) => {
            let target_id = validate_lock_target(raw_id)?.to_string();
            state.relock_content(kind, &target_id);
            announce_content_lock_change(&app, kind, &target_id);
        }
        _ => {
            state.relock_all_content();
            emit_security_changed(&app);
            emit_workspace_sync(&app, WorkspaceSyncScope::Projects, None, None);
            emit_workspace_sync(&app, WorkspaceSyncScope::Kanban, None, None);
        }
    }
    let session = state.lock_session();
    state.content_lock_state(&session.db)
}

#[tauri::command]
pub async fn apply_ambient_workspace_seed_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AmbientSeedSummary, AppError> {
    state.ensure_unlocked()?;

    let state_cloned = state.inner().clone();
    let summary = tauri::async_runtime::spawn_blocking(move || {
        let app_cfg = state_cloned.app_config_dir().to_path_buf();
        let mut session = state_cloned.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        apply_ambient_workspace_seed(&mut session.db, &vault_root, &app_cfg)
    })
    .await
    .map_err(|err| AppError::Storage(format!("Ambient workspace seed worker error: {err}")))??;

    emit_workspace_sync(&app, WorkspaceSyncScope::Projects, None, None);
    emit_security_changed(&app);
    Ok(summary)
}

#[tauri::command]
pub async fn remove_ambient_workspace_seed_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SecuritySettings, AppError> {
    state.ensure_unlocked()?;

    let state_cloned = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let app_cfg = state_cloned.app_config_dir().to_path_buf();
        let mut session = state_cloned.lock_session();
        let vault_root = session.bootstrap.active_vault_dir.clone();
        remove_ambient_workspace_seed(&mut session.db, &vault_root, &app_cfg)
    })
    .await
    .map_err(|err| AppError::Storage(format!("Ambient workspace cleanup worker error: {err}")))??;

    emit_workspace_sync(&app, WorkspaceSyncScope::Projects, None, None);
    emit_security_changed(&app);
    build_security_settings_snapshot(&app, &state)
}

/// Locks on minimize when that protection is on. Called from the window event handler for every
/// window (main window and plan window); a resize that leaves the window visible does nothing.
pub fn handle_window_resized(window: &tauri::Window) {
    let Some(state) = window.try_state::<AppState>() else {
        return;
    };
    if !state.lock_on_minimize() || !window.is_minimized().unwrap_or(false) {
        return;
    }
    lock_workspace_for_trigger(window.app_handle(), state.inner());
}

/// Watches for Win+L and standby while the protection "lock on Windows lock or standby" is on.
/// A locked session shows the Winlogon desktop, which this process cannot open; standby is seen
/// as a jump of the wall clock between two ticks of this thread. Polls every 2 seconds, needs no
/// window message hook and no administrator rights, and ends when the app shuts down.
pub fn spawn_session_lock_watcher(app: AppHandle, state: AppState) {
    const TICK: std::time::Duration = std::time::Duration::from_secs(2);
    const RESUME_GAP: std::time::Duration = std::time::Duration::from_secs(30);
    let spawned = std::thread::Builder::new()
        .name("savetheplan_session_watch".to_string())
        .spawn(move || {
            let mut desktop_was_accessible = savetheplan_security::is_input_desktop_accessible();
            let mut last_tick = std::time::SystemTime::now();
            loop {
                std::thread::sleep(TICK);
                if state.is_shutting_down() {
                    return;
                }
                let now = std::time::SystemTime::now();
                let resumed_from_standby = now
                    .duration_since(last_tick)
                    .map(|gap| gap > RESUME_GAP)
                    .unwrap_or(false);
                last_tick = now;
                let desktop_accessible = savetheplan_security::is_input_desktop_accessible();
                let session_was_locked = desktop_was_accessible && !desktop_accessible;
                desktop_was_accessible = desktop_accessible;
                if state.lock_on_session_lock() && (session_was_locked || resumed_from_standby) {
                    lock_workspace_for_trigger(&app, &state);
                }
            }
        });
    if let Err(err) = spawned {
        eprintln!("SaveThePlan could not start the session lock watcher: {err}");
    }
}

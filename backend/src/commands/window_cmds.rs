// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Main and Project Plan window manager, self healing WebView2 data directory setup,
//! dynamic asset scope registration, and live cross window events.

use crate::commands::security_cmds;
use crate::domain::models::{WorkspaceSyncEvent, WorkspaceSyncScope};
use crate::error::AppError;
use crate::instance_guard::{
    append_startup_diagnostic_log, cleanup_stale_session_webview_dirs,
    remove_instance_lock_for_current_process, resolve_fallback_webview_data_dir,
    resolve_preferred_webview_data_dir,
};
use crate::state::AppState;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

static EXIT_WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);
const EXIT_WATCHDOG_TIMEOUT: Duration = Duration::from_millis(1_200);
/* How long the watchdog lets a vault write that holds the session lock (a save with its mirror
files, a large attachment, a relocation) finish before it ends the process. Windows gives a
closing app about 5 s at sign out or shutdown, so this stays below that */
const EXIT_WRITE_DRAIN_TIMEOUT: Duration = Duration::from_millis(3_500);

pub const MAIN_WINDOW_LABEL: &str = "main";
pub const PROJECT_PLAN_WINDOW_LABEL: &str = "project_plan";
pub const WORKSPACE_SYNC_EVENT_NAME: &str = "workspace:sync";
pub const SECURITY_CHANGED_EVENT_NAME: &str = "workspace:security_changed";
pub const FOCUS_PROJECT_PLAN_EVENT_NAME: &str = "workspace:focus_project_plan";
/* Edge of a taskbar icon at 100 % display scaling on Windows 10 and 11 */
#[cfg(windows)]
const TASKBAR_ICON_EDGE_AT_100_PERCENT: f64 = 24.0;

pub fn emit_workspace_sync(
    app: &AppHandle,
    scope: WorkspaceSyncScope,
    project_id: Option<String>,
    category_id: Option<String>,
) {
    /* Every vault write announces itself here once it has finished; a running backup compares
    this count before and after its copy */
    if let Some(state) = app.try_state::<AppState>() {
        state.note_vault_write();
    }
    let payload = WorkspaceSyncEvent {
        scope,
        project_id,
        category_id,
    };
    let _ = app.emit(WORKSPACE_SYNC_EVENT_NAME, payload);
}

pub fn emit_security_changed(app: &AppHandle) {
    let _ = app.emit(SECURITY_CHANGED_EVENT_NAME, ());
}

/// Grants asset protocol read access to the vault folders that hold displayable files: project
/// icons and entry attachments below `<vault>\projects`, the legacy `<vault>\attachments`, and
/// the floating notes with their images below `<vault>\notes`.
/// The vault root is never granted, so webview scripts cannot read `<vault>\index` (the SQLite
/// index with the App Password hash) or the vault trash `<vault>\.savetheplan-trash`
/// ([`VAULT_TRASH_DIR_NAME`](crate::storage::vault_trash::VAULT_TRASH_DIR_NAME)). Each folder is
/// granted only if it is a plain folder when this runs (at startup and after a relocation), see
/// `plain_asset_folders`; one that becomes plain later is granted at the next start, which the
/// vault path refusal for a linked projects folder asks for.
pub fn allow_vault_directory_in_asset_scope(app: &AppHandle, vault_dir: &Path) {
    for dir in plain_asset_folders(vault_dir) {
        let _ = app.asset_protocol_scope().allow_directory(&dir, true);
    }
}

/// Withdraws asset protocol access to a vault's `projects`, `attachments` and `notes` folders, for the
/// old folder after a relocation. Forbidden paths win over allowed ones in Tauri's scope.
pub fn forbid_vault_directory_in_asset_scope(app: &AppHandle, vault_dir: &Path) {
    for sub in ["projects", "attachments", "notes"] {
        let _ = app
            .asset_protocol_scope()
            .forbid_directory(vault_dir.join(sub), true);
    }
}

/// Creates `<vault>\projects`, `<vault>\attachments` and `<vault>\notes` when they are missing and returns those
/// that are plain folders. Requests are matched by their canonical path, and Tauri canonicalizes
/// only the existing part of a granted path, so each folder is created first. Tauri would also
/// canonicalize a junction or symbolic link and grant whatever it points to, recursively, so such
/// a folder is never returned (symlink_metadata reports a link, not a folder).
fn plain_asset_folders(vault_dir: &Path) -> Vec<PathBuf> {
    ["projects", "attachments", "notes"]
        .into_iter()
        .map(|sub| vault_dir.join(sub))
        .filter(|dir| {
            let _ = fs::create_dir_all(dir);
            fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir())
        })
        .collect()
}

pub fn focus_main_window(app: &AppHandle) {
    if let Some(main_win) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
    }
}

/// Initiates a deterministic, non-blocking full application exit. Hides open windows immediately
/// for instant visual feedback, arms a failsafe watchdog thread against hung drivers or WebView2
/// COM teardown stalls, and requests event loop termination so `RunEvent::Exit` flushes SQLite WAL.
pub fn begin_application_exit(app: &AppHandle, state: &AppState) {
    state.mark_shutting_down();

    if !EXIT_WATCHDOG_STARTED.swap(true, Ordering::SeqCst) {
        let watchdog_state = state.clone();
        let _ = thread::Builder::new()
            .name("savetheplan_exit_watchdog".to_string())
            .spawn(move || {
                thread::sleep(EXIT_WATCHDOG_TIMEOUT);
                /* A write still holding the session lock commits its database change and writes
                its mirror files under that lock: wait for it, so the exit never falls between
                the commit and the files. The guard is released before shutdown_cleanly takes the
                lock itself */
                drop(watchdog_state.0.session.try_lock_for(EXIT_WRITE_DRAIN_TIMEOUT));
                watchdog_state.shutdown_cleanly();
                remove_instance_lock_for_current_process(watchdog_state.app_config_dir());
                std::process::exit(0);
            });
    }

    if let Some(plan_win) = app.get_webview_window(PROJECT_PLAN_WINDOW_LABEL) {
        let _ = plan_win.hide();
        let _ = plan_win.destroy();
    }
    /* Floating note windows keep their "open" mark, so they come back at the next start */
    for (label, float_win) in app.webview_windows() {
        if crate::commands::float_note_cmds::is_float_window_label(&label) {
            let _ = float_win.hide();
            let _ = float_win.destroy();
        }
    }
    if let Some(main_win) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = main_win.hide();
    }

    app.exit(0);
}

#[tauri::command]
pub async fn close_window_cmd(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    /* Only the main window ends the app; a floating note window closes just itself */
    if window.label() == PROJECT_PLAN_WINDOW_LABEL
        || crate::commands::float_note_cmds::is_float_window_label(window.label())
    {
        let _ = window.hide();
        let _ = window.destroy();
        return Ok(());
    }

    let state_cloned = state.inner().clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        begin_application_exit(&app, &state_cloned);
    });
    Ok(())
}

fn try_build_webview_window(
    app: &AppHandle,
    label: &str,
    relative_url: &str,
    title: &str,
    width: f64,
    height: f64,
    data_dir: &Path,
) -> Result<WebviewWindow, String> {
    let _ = fs::create_dir_all(data_dir);

    let mut builder = WebviewWindowBuilder::new(
        app,
        label,
        WebviewUrl::App(relative_url.into()),
    )
    .title(title)
    .inner_size(width, height)
    .min_inner_size(960.0, 620.0)
    .resizable(true)
    .decorations(false)
    .visible(false)
    .center()
    .data_directory(data_dir.to_path_buf());

    if let Some(default_icon) = app.default_window_icon() {
        builder = builder
            .icon(default_icon.clone())
            .map_err(|err| format!("Unable to assign window icon: {err}"))?;
    }

    let window = builder
        .build()
        .map_err(|err| format!("WebView2 window build error: {err}"))?;
    use_taskbar_sized_icon(&window);
    Ok(window)
}

/// Loads the frame of the app icon drawn for the taskbar at this display scale (24 px at 100 %,
/// 30 px at 125 %, 36 px at 150 %). Windows shows the window icon in the taskbar and shrinks
/// whatever it gets, and Tauri's default window icon is the larger 32 px frame.
#[cfg(windows)]
fn taskbar_sized_window_icon(scale_factor: f64) -> Result<tauri::image::Image<'static>, String> {
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let edge = (TASKBAR_ICON_EDGE_AT_100_PERCENT * scale)
        .round()
        .clamp(16.0, 256.0) as u32;
    tauri::image::Image::from_icon_resource(
        tauri::utils::platform::WINDOWS_APP_ICON_RESOURCE_ID,
        edge,
        edge,
    )
    .map_err(|err| format!("Unable to load the {edge} px taskbar icon: {err}"))
}

/// Gives the window its taskbar sized icon now and again whenever it moves to a display with
/// another scale. The default window icon stays when a frame cannot be loaded.
pub(crate) fn use_taskbar_sized_icon(window: &WebviewWindow) {
    #[cfg(windows)]
    {
        let initial = window
            .scale_factor()
            .map_err(|err| format!("Unable to read the window scale: {err}"))
            .and_then(taskbar_sized_window_icon)
            .and_then(|icon| {
                window
                    .set_icon(icon)
                    .map_err(|err| format!("Unable to set the taskbar icon: {err}"))
            });
        if let Err(details) = initial {
            append_startup_diagnostic_log(None, &details);
        }

        /* Looks the window up by label instead of capturing it, so the handler holds no
        reference to its own window */
        let app = window.app_handle().clone();
        let label = window.label().to_string();
        window.on_window_event(move |event| {
            if let tauri::WindowEvent::ScaleFactorChanged { scale_factor, .. } = event {
                let Some(target) = app.get_webview_window(&label) else {
                    return;
                };
                let updated = taskbar_sized_window_icon(*scale_factor).and_then(|icon| {
                    target
                        .set_icon(icon)
                        .map_err(|err| format!("Unable to set the taskbar icon: {err}"))
                });
                if let Err(details) = updated {
                    append_startup_diagnostic_log(None, &details);
                }
            }
        });
    }
    #[cfg(not(windows))]
    let _ = window;
}

pub fn create_main_window(
    app: &AppHandle,
    state: &AppState,
    desktop_name: &str,
) -> Result<WebviewWindow, AppError> {
    cleanup_stale_session_webview_dirs();

    let preferred_dir = resolve_preferred_webview_data_dir(desktop_name);
    let mut last_error = String::new();
    let mut built_pair: Option<(WebviewWindow, PathBuf)> = None;

    for attempt in 0..4u8 {
        match try_build_webview_window(
            app,
            MAIN_WINDOW_LABEL,
            "index.html",
            "SaveThePlan",
            1360.0,
            860.0,
            &preferred_dir,
        ) {
            Ok(win) => {
                built_pair = Some((win, preferred_dir.clone()));
                break;
            }
            Err(err_msg) => {
                last_error = err_msg;
                if attempt < 3 {
                    thread::sleep(Duration::from_millis(250));
                }
            }
        }
    }

    let (main_window, active_data_dir) = match built_pair {
        Some(pair) => pair,
        None => {
            let fallback_dir = resolve_fallback_webview_data_dir();
            append_startup_diagnostic_log(
                Some(state.app_config_dir()),
                &format!(
                    "Primary WebView2 profile busy ({last_error}); falling back to {}",
                    fallback_dir.display()
                ),
            );
            let win = try_build_webview_window(
                app,
                MAIN_WINDOW_LABEL,
                "index.html",
                "SaveThePlan",
                1360.0,
                860.0,
                &fallback_dir,
            )
            .map_err(|fallback_err| {
                AppError::Storage(format!(
                    "Unable to initialize SaveThePlan WebView2 window (primary: {last_error}; fallback: {fallback_err})"
                ))
            })?;
            (win, fallback_dir)
        }
    };

    state.set_webview_data_dir(active_data_dir);
    let _ = security_cmds::apply_saved_window_protection(&main_window, state);
    let _ = main_window.show();
    let _ = main_window.set_focus();

    Ok(main_window)
}

#[tauri::command]
pub async fn open_project_plan_window_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: Option<String>,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let state_cloned = state.inner().clone();

    /* Creating or focusing a WebView2 window on Windows must run off the main UI IPC thread
    to avoid deadlocking WebView2's synchronous WebMessageReceived callback */
    tauri::async_runtime::spawn_blocking(move || {
        open_or_focus_project_plan_window(&app, &state_cloned, project_id)
    })
    .await
    .map_err(|err| AppError::Storage(format!("Project Plan window worker failed: {err}")))?
}

pub fn open_or_focus_project_plan_window(
    app: &AppHandle,
    state: &AppState,
    project_id: Option<String>,
) -> Result<(), AppError> {
    if state.is_shutting_down() {
        return Ok(());
    }
    state.ensure_unlocked()?;

    let clean_project_id = project_id
        .map(|raw| raw.trim().to_string())
        .filter(|s| !s.is_empty());

    if let Some(existing) = app.get_webview_window(PROJECT_PLAN_WINDOW_LABEL) {
        if state.is_shutting_down() {
            return Ok(());
        }
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        let _ = security_cmds::apply_saved_window_protection(&existing, state);
        let _ = app.emit(FOCUS_PROJECT_PLAN_EVENT_NAME, clean_project_id);
        return Ok(());
    }

    let relative_url = match &clean_project_id {
        Some(pid) => format!("index.html?window=project_plan&projectId={pid}"),
        None => "index.html?window=project_plan".to_string(),
    };

    let data_dir = state
        .webview_data_dir()
        .unwrap_or_else(|| resolve_preferred_webview_data_dir("Default"));

    let created_window = try_build_webview_window(
        app,
        PROJECT_PLAN_WINDOW_LABEL,
        &relative_url,
        "SaveThePlan · Project Plan",
        1440.0,
        900.0,
        &data_dir,
    )
    .map_err(|err| AppError::Storage(format!("Unable to open dedicated Project Plan window: {err}")))?;

    if state.is_shutting_down() {
        let _ = created_window.hide();
        let _ = created_window.destroy();
        return Ok(());
    }

    let _ = security_cmds::apply_saved_window_protection(&created_window, state);
    let _ = created_window.show();
    let _ = created_window.set_focus();

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::plain_asset_folders;
    use std::env;
    use std::fs;
    use std::process::Command;
    use uuid::Uuid;

    #[test]
    fn grants_only_plain_vault_folders() {
        let sandbox = env::temp_dir().join(format!(
            "stp_scope_{}",
            &Uuid::new_v4().simple().to_string()[..12]
        ));
        let vault = sandbox.join("Vault");
        let projects = vault.join("projects");
        let attachments = vault.join("attachments");
        let notes = vault.join("notes");
        fs::create_dir_all(&vault).unwrap();

        /* Missing folders are created first, then granted */
        assert_eq!(
            plain_asset_folders(&vault),
            vec![projects.clone(), attachments.clone(), notes.clone()]
        );
        assert!(projects.is_dir() && attachments.is_dir() && notes.is_dir());

        /* Granting a junction would grant its target, so it is left out */
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::remove_dir(&projects).unwrap();
        let made_link = Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(projects.as_os_str())
            .arg(outside.as_os_str())
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        if !made_link {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }
        assert_eq!(plain_asset_folders(&vault), vec![attachments, notes]);

        let _ = fs::remove_dir(&projects);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

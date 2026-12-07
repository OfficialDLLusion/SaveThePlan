// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Plugin manager commands: list, install from a `.stpplugin` file the user picks (validated,
//! then confirmed with a one-time token), and remove. The app never downloads plugins.

use crate::commands::float_note_cmds::FLOAT_PLUGINS_CHANGED_EVENT;
use crate::error::AppError;
use crate::plugin_host::package::MAX_PACKAGE_BYTES;
use crate::plugin_host::registry::{PluginInfo, PluginInstallPreview, PluginRuntime};
use crate::state::AppState;
use std::fs;
use std::io::Read;
use tauri::{AppHandle, Emitter, State, WebviewWindow};

#[tauri::command]
pub fn list_float_plugins_cmd(
    state: State<'_, AppState>,
    plugins: State<'_, PluginRuntime>,
) -> Result<Vec<PluginInfo>, AppError> {
    state.ensure_unlocked()?;
    Ok(plugins.list())
}

/// Opens the Windows file dialog for a `.stpplugin` file and validates it. Nothing is installed
/// yet: the answer carries the manifest for the confirmation dialog and a one-time token.
#[tauri::command]
pub async fn pick_float_plugin_file_cmd(
    window: WebviewWindow,
    state: State<'_, AppState>,
    plugins: State<'_, PluginRuntime>,
    title: Option<String>,
) -> Result<Option<PluginInstallPreview>, AppError> {
    state.ensure_unlocked()?;
    let dialog_title = title
        .map(|t| t.chars().take(120).collect::<String>())
        .unwrap_or_else(|| "Install plugin".to_string());
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = rfd::FileDialog::new()
            .set_parent(&window)
            .set_title(&dialog_title)
            .add_filter("SaveThePlan plugin", &["stpplugin"])
            .pick_file()
        else {
            return Ok::<_, AppError>(None);
        };
        let meta = fs::metadata(&path)?;
        if !meta.is_file() || meta.len() > MAX_PACKAGE_BYTES as u64 {
            return Err(AppError::Validation(
                "This plugin file is not valid: the file is larger than 12 MB".to_string(),
            ));
        }
        let mut raw = Vec::with_capacity(meta.len() as usize);
        fs::File::open(&path)?
            .take(MAX_PACKAGE_BYTES as u64 + 1)
            .read_to_end(&mut raw)?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        Ok(Some((name, raw)))
    })
    .await
    .map_err(|err| AppError::Storage(format!("Plugin file picker failed: {err}")))??;
    match picked {
        Some((name, raw)) => plugins.stage_install(&name, raw).map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
pub fn install_float_plugin_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    plugins: State<'_, PluginRuntime>,
    token: String,
) -> Result<PluginInfo, AppError> {
    state.ensure_unlocked()?;
    let info = plugins.commit_install(token.trim())?;
    let _ = app.emit(FLOAT_PLUGINS_CHANGED_EVENT, ());
    Ok(info)
}

#[tauri::command]
pub fn remove_float_plugin_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    plugins: State<'_, PluginRuntime>,
    plugin_id: String,
) -> Result<(), AppError> {
    state.ensure_unlocked()?;
    let result = plugins.remove(plugin_id.trim());
    let _ = app.emit(FLOAT_PLUGINS_CHANGED_EVENT, ());
    result.map(|_| ())
}

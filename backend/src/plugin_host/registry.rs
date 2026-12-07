// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Installed plugins: validated packages kept in memory and stored as
//! `%LOCALAPPDATA%\SaveThePlan\plugins\<id>.stpplugin`. Installing is two steps: the picked file
//! is validated and parked under a one-time token, and only the confirmed token is written and
//! activated. Plugins are app extensions, not vault data: their documents live in the vault,
//! the packages themselves stay out of vault backups and can be installed again from the file.

use crate::error::AppError;
use crate::plugin_host::package::{parse_package, PluginManifest, PluginPackage};
use crate::storage::atomic_io::write_bytes_atomically;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

pub const PLUGINS_DIR_NAME: &str = "plugins";
pub const PLUGIN_FILE_EXTENSION: &str = "stpplugin";
const MAX_PENDING_INSTALLS: usize = 4;

#[derive(Debug)]
pub struct InstalledPlugin {
    pub package: PluginPackage,
    pub sha256: String,
}

/// What the plugin manager shows for an installed plugin.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub manifest: PluginManifest,
    pub sha256: String,
}

/// What the confirmation step shows before a picked plugin file is installed.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginInstallPreview {
    pub token: String,
    pub file_name: String,
    pub manifest: PluginManifest,
    pub sha256: String,
    pub byte_size: usize,
    pub installed_version: Option<String>,
}

struct PendingInstall {
    package: PluginPackage,
    raw: Vec<u8>,
    sha256: String,
}

pub struct PluginRuntime {
    plugins_dir: PathBuf,
    app_version: String,
    installed: RwLock<BTreeMap<String, Arc<InstalledPlugin>>>,
    pending: Mutex<Vec<(String, PendingInstall)>>,
}

fn sha256_hex(raw: &[u8]) -> String {
    hex::encode(Sha256::digest(raw))
}

impl PluginRuntime {
    /// Loads every valid package from `<app_config_dir>\plugins`. Invalid or unreadable files are
    /// skipped and returned as messages for the diagnostic log; they are never deleted.
    pub fn load(app_config_dir: &Path, app_version: &str) -> (Self, Vec<String>) {
        let plugins_dir = app_config_dir.join(PLUGINS_DIR_NAME);
        let runtime = Self {
            plugins_dir: plugins_dir.clone(),
            app_version: app_version.to_string(),
            installed: RwLock::new(BTreeMap::new()),
            pending: Mutex::new(Vec::new()),
        };
        let mut warnings = Vec::new();
        let Ok(entries) = fs::read_dir(&plugins_dir) else {
            return (runtime, warnings);
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_package_file = entry.file_type().is_ok_and(|t| t.is_file())
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(PLUGIN_FILE_EXTENSION));
            if !is_package_file {
                continue;
            }
            let loaded = fs::read(&path)
                .map_err(AppError::from)
                .and_then(|raw| {
                    let package = parse_package(&raw, app_version)?;
                    Ok((package, sha256_hex(&raw)))
                });
            match loaded {
                Ok((package, sha256)) => {
                    /* The stored file name must match the id inside, so removing by id is exact */
                    let expected = format!("{}.{PLUGIN_FILE_EXTENSION}", package.manifest.id);
                    let name_matches = path
                        .file_name()
                        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&expected));
                    if !name_matches {
                        warnings.push(format!(
                            "Skipped plugin file {}: its name does not match the plugin id {}",
                            path.display(),
                            package.manifest.id
                        ));
                        continue;
                    }
                    runtime.installed.write().insert(
                        package.manifest.id.clone(),
                        Arc::new(InstalledPlugin { package, sha256 }),
                    );
                }
                Err(err) => warnings.push(format!(
                    "Skipped plugin file {}: {err}",
                    path.display()
                )),
            }
        }
        (runtime, warnings)
    }

    pub fn list(&self) -> Vec<PluginInfo> {
        self.installed
            .read()
            .values()
            .map(|plugin| PluginInfo {
                manifest: plugin.package.manifest.clone(),
                sha256: plugin.sha256.clone(),
            })
            .collect()
    }

    pub fn get(&self, plugin_id: &str) -> Option<Arc<InstalledPlugin>> {
        self.installed.read().get(plugin_id).cloned()
    }

    /// Validates a picked package file and parks it under a one-time token for confirmation.
    pub fn stage_install(&self, file_name: &str, raw: Vec<u8>) -> Result<PluginInstallPreview, AppError> {
        let package = parse_package(&raw, &self.app_version)?;
        let sha256 = sha256_hex(&raw);
        let token = Uuid::new_v4().simple().to_string();
        let installed_version = self
            .get(&package.manifest.id)
            .map(|plugin| plugin.package.manifest.version.clone());
        let preview = PluginInstallPreview {
            token: token.clone(),
            file_name: file_name.chars().take(200).collect(),
            manifest: package.manifest.clone(),
            sha256: sha256.clone(),
            byte_size: raw.len(),
            installed_version,
        };
        let mut pending = self.pending.lock();
        while pending.len() >= MAX_PENDING_INSTALLS {
            pending.remove(0);
        }
        pending.push((
            token,
            PendingInstall {
                package,
                raw,
                sha256,
            },
        ));
        Ok(preview)
    }

    /// Writes the parked package to the plugins folder (replacing an older version of the same
    /// plugin) and activates it.
    pub fn commit_install(&self, token: &str) -> Result<PluginInfo, AppError> {
        let pending = {
            let mut list = self.pending.lock();
            let index = list
                .iter()
                .position(|(t, _)| t == token)
                .ok_or_else(|| {
                    AppError::Validation(
                        "This plugin installation expired. Choose the plugin file again."
                            .to_string(),
                    )
                })?;
            list.remove(index).1
        };
        fs::create_dir_all(&self.plugins_dir)?;
        let target = self.plugins_dir.join(format!(
            "{}.{PLUGIN_FILE_EXTENSION}",
            pending.package.manifest.id
        ));
        write_bytes_atomically(&target, &pending.raw)?;
        let info = PluginInfo {
            manifest: pending.package.manifest.clone(),
            sha256: pending.sha256.clone(),
        };
        self.installed.write().insert(
            pending.package.manifest.id.clone(),
            Arc::new(InstalledPlugin {
                package: pending.package,
                sha256: pending.sha256,
            }),
        );
        Ok(info)
    }

    /// Deactivates a plugin and deletes its package file. The documents its views saved stay in
    /// the vault and come back when the plugin is installed again.
    pub fn remove(&self, plugin_id: &str) -> Result<bool, AppError> {
        if !crate::db::float_notes_repo::is_valid_plugin_id(plugin_id) {
            return Err(AppError::Validation("Invalid plugin id".to_string()));
        }
        let was_installed = self.installed.write().remove(plugin_id).is_some();
        let target = self
            .plugins_dir
            .join(format!("{plugin_id}.{PLUGIN_FILE_EXTENSION}"));
        match fs::remove_file(&target) {
            Ok(()) => Ok(true),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(was_installed),
            Err(err) => Err(AppError::Storage(format!(
                "The plugin is turned off, but its file {} could not be deleted: {err}",
                target.display()
            ))),
        }
    }

    /// Files of active plugins by plugin id and lower case path, for the protocol handler.
    pub fn file(&self, plugin_id: &str, lower_path: &str) -> Option<(&'static str, Vec<u8>)> {
        let plugin = self.get(plugin_id)?;
        let file = plugin.package.files.get(lower_path)?;
        Some((file.mime, file.bytes.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn sample_package(version: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "format": "savetheplan-plugin",
            "formatVersion": 1,
            "manifest": {
                "id": "whiteboard",
                "name": "Whiteboard",
                "version": version,
                "apiVersion": 1,
                "minAppVersion": "1.0.0",
                "description": { "en": "Board" },
                "entry": "index.html",
                "contributes": { "floatNoteViews": [
                    { "id": "board", "icon": "board", "title": { "en": "Whiteboard" } }
                ] }
            },
            "files": [ { "path": "index.html", "content": "<!doctype html>" } ]
        }))
        .unwrap()
    }

    #[test]
    fn installs_after_confirmation_reloads_and_removes() {
        let config = env::temp_dir().join(format!(
            "stp_plugins_{}",
            &Uuid::new_v4().simple().to_string()[..12]
        ));
        fs::create_dir_all(&config).unwrap();
        let (runtime, warnings) = PluginRuntime::load(&config, "1.3.0");
        assert!(warnings.is_empty());
        assert!(runtime.list().is_empty());

        let preview = runtime
            .stage_install("whiteboard-1.0.0.stpplugin", sample_package("1.0.0"))
            .unwrap();
        assert_eq!(preview.installed_version, None);
        assert!(runtime.list().is_empty(), "nothing is active before confirmation");
        assert!(runtime.commit_install("unknown").is_err());
        runtime.commit_install(&preview.token).unwrap();
        assert!(runtime.commit_install(&preview.token).is_err(), "tokens are one-time");
        assert_eq!(
            runtime.file("whiteboard", "index.html").unwrap().1,
            b"<!doctype html>".to_vec()
        );

        let update = runtime
            .stage_install("whiteboard-1.1.0.stpplugin", sample_package("1.1.0"))
            .unwrap();
        assert_eq!(update.installed_version.as_deref(), Some("1.0.0"));
        runtime.commit_install(&update.token).unwrap();

        /* A stray file whose name does not match its id is skipped, never loaded */
        fs::write(
            config.join(PLUGINS_DIR_NAME).join("other.stpplugin"),
            sample_package("1.0.0"),
        )
        .unwrap();
        let (reloaded, warnings) = PluginRuntime::load(&config, "1.3.0");
        assert_eq!(warnings.len(), 1);
        assert_eq!(reloaded.list()[0].manifest.version, "1.1.0");

        assert!(reloaded.remove("whiteboard").unwrap());
        assert!(reloaded.get("whiteboard").is_none());
        assert!(reloaded.remove("../x").is_err());
        let _ = fs::remove_dir_all(&config);
    }
}

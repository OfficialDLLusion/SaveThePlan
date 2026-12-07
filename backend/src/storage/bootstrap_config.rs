// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Tiny AppData bootstrap configuration pointing to the active Local Vault directory.
//! Defaults to LocalAppData SaveThePlan vault while letting the user relocate or open the folder.

use crate::error::AppError;
use crate::storage::atomic_io::write_string_atomically;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BOOTSTRAP_FILE_NAME: &str = "bootstrap.json";
const SENTINEL_ENDPOINTS_FILE_NAME: &str = "sentinel_endpoints.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BootstrapConfig {
    pub schema_version: u32,
    pub active_vault_dir: PathBuf,
    pub updated_at_ms: i64,
}

impl BootstrapConfig {
    pub fn resolve_default_app_config_dir() -> Result<PathBuf, AppError> {
        let local_app_data = dirs::data_local_dir().ok_or_else(|| {
            AppError::Storage("Unable to locate Windows LocalAppData directory".to_string())
        })?;
        Ok(local_app_data.join("SaveThePlan"))
    }

    pub fn bootstrap_file_path(app_config_dir: &Path) -> PathBuf {
        app_config_dir.join(BOOTSTRAP_FILE_NAME)
    }

    pub fn sentinel_endpoints_file_path(app_config_dir: &Path) -> PathBuf {
        app_config_dir.join(SENTINEL_ENDPOINTS_FILE_NAME)
    }

    pub fn default_vault_dir(app_config_dir: &Path) -> PathBuf {
        app_config_dir.join("vault")
    }

    pub fn load_or_initialize(app_config_dir: &Path) -> Result<Self, AppError> {
        let config = Self::load_or_write_default(app_config_dir)?;
        config.ensure_vault_directories()?;
        Ok(config)
    }

    /// Reads bootstrap.json, or writes one that points at the default vault, without creating
    /// any vault folder, so the caller can check the configured vault before anything exists.
    pub fn load_or_write_default(app_config_dir: &Path) -> Result<Self, AppError> {
        fs::create_dir_all(app_config_dir)?;
        let config_path = Self::bootstrap_file_path(app_config_dir);

        let config = if config_path.exists() {
            let raw = fs::read_to_string(&config_path)?;
            serde_json::from_str::<BootstrapConfig>(&raw)?
        } else {
            let initial = Self {
                schema_version: 1,
                active_vault_dir: Self::default_vault_dir(app_config_dir),
                updated_at_ms: Utc::now().timestamp_millis(),
            };
            initial.save_atomically(app_config_dir)?;
            initial
        };
        Ok(config)
    }

    pub fn relocate_vault_root(
        app_config_dir: &Path,
        new_vault_dir: &Path,
    ) -> Result<Self, AppError> {
        if new_vault_dir.as_os_str().is_empty() {
            return Err(AppError::Validation(
                "New Local Vault directory path cannot be empty".to_string(),
            ));
        }

        let updated = Self {
            schema_version: 1,
            active_vault_dir: new_vault_dir.to_path_buf(),
            updated_at_ms: Utc::now().timestamp_millis(),
        };

        updated.ensure_vault_directories()?;
        updated.save_atomically(app_config_dir)?;
        Ok(updated)
    }

    pub fn save_atomically(&self, app_config_dir: &Path) -> Result<(), AppError> {
        fs::create_dir_all(app_config_dir)?;
        let serialized = serde_json::to_string_pretty(self)?;
        let config_path = Self::bootstrap_file_path(app_config_dir);
        write_string_atomically(&config_path, &serialized)
    }

    pub fn ensure_vault_directories(&self) -> Result<(), AppError> {
        fs::create_dir_all(&self.active_vault_dir)?;
        fs::create_dir_all(self.projects_root_dir())?;
        fs::create_dir_all(self.attachments_root_dir())?;
        fs::create_dir_all(self.index_root_dir())?;
        Ok(())
    }

    pub fn projects_root_dir(&self) -> PathBuf {
        self.active_vault_dir.join("projects")
    }

    pub fn attachments_root_dir(&self) -> PathBuf {
        self.active_vault_dir.join("attachments")
    }

    pub fn index_root_dir(&self) -> PathBuf {
        self.active_vault_dir.join("index")
    }

    pub fn sqlite_index_path(&self) -> PathBuf {
        self.index_root_dir().join("savetheplan.db")
    }

    pub fn open_active_vault_in_explorer(&self) -> Result<(), AppError> {
        self.ensure_vault_directories()?;
        Command::new("explorer.exe")
            .arg(&self.active_vault_dir)
            .spawn()
            .map_err(|err| {
                AppError::Storage(format!(
                    "Failed to open Local Vault folder in Windows Explorer: {err}"
                ))
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use uuid::Uuid;

    #[test]
    fn initializes_default_vault_and_supports_relocating_vault_root() {
        let sandbox = env::temp_dir().join(format!("stp_bootstrap_test_{}", Uuid::new_v4()));
        let simulated_appdata = sandbox.join("AppDataLocal").join("SaveThePlan");
        let relocated_vault = sandbox.join("CustomDriveD").join("MySaveThePlanVault");

        let initial = BootstrapConfig::load_or_initialize(&simulated_appdata).unwrap();
        assert_eq!(
            initial.active_vault_dir,
            simulated_appdata.join("vault")
        );
        assert!(initial.projects_root_dir().exists());
        assert!(initial.attachments_root_dir().exists());
        assert!(initial.index_root_dir().exists());
        assert!(BootstrapConfig::bootstrap_file_path(&simulated_appdata).exists());

        let relocated =
            BootstrapConfig::relocate_vault_root(&simulated_appdata, &relocated_vault).unwrap();
        assert_eq!(relocated.active_vault_dir, relocated_vault);
        assert!(relocated.projects_root_dir().exists());

        let reloaded = BootstrapConfig::load_or_initialize(&simulated_appdata).unwrap();
        assert_eq!(reloaded.active_vault_dir, relocated_vault);

        let endpoints_file = BootstrapConfig::sentinel_endpoints_file_path(&simulated_appdata);
        assert!(!endpoints_file.starts_with(&reloaded.active_vault_dir));

        let _ = fs::remove_dir_all(&sandbox);
    }
}

// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SaveThePlan Tauri v2 backend library entry point, startup security hook, asset scope setup, and IPC registration.

pub mod backup;
pub mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod instance_guard;
pub mod plugin_host;
pub mod state;
pub mod storage;

use commands::{
    backup_cmds, category_cmds, entry_cmds, float_note_cmds, kanban_cmds, metadata_cmds,
    plugin_cmds, project_cmds, search_cmds, security_cmds, sentinel_cmds, theme_cmds,
    window_cmds,
};
use instance_guard::{
    acquire_instance_or_handoff, append_startup_diagnostic_log, detect_current_desktop_name,
    report_fatal_startup_error, InstanceCommand, InstanceOutcome,
};
use state::AppState;
use std::env;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use storage::bootstrap_config::BootstrapConfig;
use tauri::{Manager, RunEvent, WindowEvent};

fn resolve_startup_config_dir() -> Result<PathBuf, error::AppError> {
    /* Test/automation override: only debug builds honour it, release builds always use AppData */
    if let Some(custom_dir) = env::var("SAVETHEPLAN_CONFIG_DIR")
        .ok()
        .filter(|_| cfg!(debug_assertions))
    {
        let trimmed = custom_dir.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    BootstrapConfig::resolve_default_app_config_dir()
}

fn install_startup_panic_hook(app_config_dir: Option<PathBuf>) {
    std::panic::set_hook(Box::new(move |panic_info| {
        let location = panic_info
            .location()
            .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let payload = if let Some(s) = panic_info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = panic_info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        append_startup_diagnostic_log(
            app_config_dir.as_deref(),
            &format!("PANIC at {location}: {payload}"),
        );
    }));
}

pub fn run() {
    let desktop_name = detect_current_desktop_name();
    let app_config_dir = match resolve_startup_config_dir() {
        Ok(dir) => dir,
        Err(err) => {
            install_startup_panic_hook(None);
            report_fatal_startup_error(
                "SaveThePlan Startup Error",
                &format!("Failed to locate local AppData configuration folder:\n{err}"),
                None,
                &desktop_name,
            );
            return;
        }
    };

    install_startup_panic_hook(Some(app_config_dir.clone()));

    let primary_guard = match acquire_instance_or_handoff(&app_config_dir) {
        Ok(InstanceOutcome::ActivatedExisting | InstanceOutcome::YieldToInteractive) => {
            return;
        }
        Ok(InstanceOutcome::Primary(guard)) => guard,
        Err(err) => {
            report_fatal_startup_error(
                "SaveThePlan Startup Error",
                &format!("Failed to coordinate single-instance startup:\n{err}"),
                Some(&app_config_dir),
                &desktop_name,
            );
            return;
        }
    };

    let app_state = match AppState::initialize_with_config_dir(app_config_dir.clone(), true) {
        Ok(state) => state,
        Err(err) => {
            primary_guard.release_lock_file();
            report_fatal_startup_error(
                "SaveThePlan Vault Error",
                &format!("Failed to initialize local SaveThePlan vault and SQLite index:\n{err}"),
                Some(&app_config_dir),
                &desktop_name,
            );
            return;
        }
    };

    /* Installed plugins for floating notes; a broken package file is skipped and logged */
    let (plugin_runtime, plugin_warnings) = plugin_host::registry::PluginRuntime::load(
        &app_config_dir,
        env!("CARGO_PKG_VERSION"),
    );
    for warning in &plugin_warnings {
        append_startup_diagnostic_log(Some(&app_config_dir), warning);
    }

    let setup_state = app_state.clone();
    let build_fail_state = app_state.clone();
    let exit_state = app_state.clone();
    let setup_desktop_name = primary_guard.desktop_name().to_string();

    let build_result = tauri::Builder::default()
        .manage(app_state)
        .manage(plugin_runtime)
        /* Plugin files for floating note windows only, under a policy without any network */
        .register_uri_scheme_protocol(plugin_host::protocol::PLUGIN_URI_SCHEME, |ctx, request| {
            plugin_host::protocol::handle_plugin_request(ctx, request)
        })
        .on_window_event(|window, event| {
            /* A floating note window saves its last changes before it closes: the page gets
            the request and closes itself; a page that does not answer is closed after 3 s */
            if float_note_cmds::is_float_window_label(window.label()) {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let label = window.label().to_string();
                    let app = window.app_handle().clone();
                    let _ = tauri::Emitter::emit_to(
                        &app,
                        label.as_str(),
                        float_note_cmds::FLOAT_CLOSE_REQUESTED_EVENT,
                        (),
                    );
                    let _ = thread::Builder::new()
                        .name("savetheplan_float_close".to_string())
                        .spawn(move || {
                            thread::sleep(Duration::from_secs(3));
                            if let Some(stuck) = app.get_webview_window(&label) {
                                let _ = stuck.destroy();
                            }
                        });
                    return;
                }
            }

            if window.label() == window_cmds::MAIN_WINDOW_LABEL {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        if let Some(app_state) = window.try_state::<AppState>() {
                            window_cmds::begin_application_exit(
                                window.app_handle(),
                                app_state.inner(),
                            );
                        } else {
                            window.app_handle().exit(0);
                        }
                        return;
                    }
                    WindowEvent::Destroyed => {
                        if let Some(app_state) = window.try_state::<AppState>() {
                            window_cmds::begin_application_exit(
                                window.app_handle(),
                                app_state.inner(),
                            );
                        } else {
                            window.app_handle().exit(0);
                        }
                        return;
                    }
                    _ => {}
                }
            }

            /* Optional protection: minimizing any SaveThePlan window locks the workspace */
            if let WindowEvent::Resized(_) = event {
                security_cmds::handle_window_resized(window);
            }

            /* Dropped regular files (never folders) become approved import and preview sources */
            /* Tauri emitted the drop in this same event loop callback, so this beats any IPC call */
            if let WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                if let Some(drop_state) = window.try_state::<AppState>() {
                    drop_state.approve_source_files(paths);
                }
            }
        })
        .setup(move |app| {
            /* Only the vault's projects and attachments folders are asset readable, never its
            index or trash (also for the default vault inside the config folder) */
            let active_vault_dir = setup_state.get_vault_status().active_vault_dir;
            window_cmds::allow_vault_directory_in_asset_scope(
                app.handle(),
                Path::new(&active_vault_dir),
            );

            window_cmds::create_main_window(app.handle(), &setup_state, &setup_desktop_name)?;

            /* Optional protection: Win+L and standby lock the workspace (off unless enabled) */
            security_cmds::spawn_session_lock_watcher(app.handle().clone(), setup_state.clone());

            /* Automation hook for test runs: only debug builds honour it */
            if let Some(raw_ms) = env::var("SAVETHEPLAN_AUTOCLOSE_MS")
                .ok()
                .filter(|_| cfg!(debug_assertions))
            {
                if let Ok(wait_ms) = raw_ms.trim().parse::<u64>() {
                    if wait_ms > 0 {
                        let auto_handle = app.handle().clone();
                        let auto_state = setup_state.clone();
                        let _ = thread::Builder::new()
                            .name("savetheplan_autoclose".to_string())
                            .spawn(move || {
                                thread::sleep(Duration::from_millis(wait_ms));
                                auto_state.shutdown_cleanly();
                                auto_handle.exit(0);
                            });
                    }
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            project_cmds::list_projects_cmd,
            project_cmds::get_project_cmd,
            project_cmds::get_project_overview_stats_cmd,
            project_cmds::create_project_cmd,
            project_cmds::update_project_cmd,
            project_cmds::update_project_theme_cmd,
            project_cmds::update_project_overview_cmd,
            project_cmds::set_project_archived_cmd,
            project_cmds::reorder_projects_cmd,
            project_cmds::delete_project_cmd,
            project_cmds::get_vault_status_cmd,
            project_cmds::relocate_vault_root_cmd,
            project_cmds::open_vault_folder_cmd,
            project_cmds::pick_local_folder_cmd,
            project_cmds::pick_local_files_cmd,
            project_cmds::pick_local_image_cmd,
            project_cmds::allow_local_asset_paths_cmd,
            category_cmds::list_category_groups_cmd,
            category_cmds::create_category_group_cmd,
            category_cmds::update_category_group_cmd,
            category_cmds::set_category_group_collapsed_cmd,
            category_cmds::set_category_group_color_cmd,
            category_cmds::reorder_category_groups_cmd,
            category_cmds::delete_category_group_cmd,
            category_cmds::list_categories_cmd,
            category_cmds::create_category_cmd,
            category_cmds::update_category_cmd,
            category_cmds::set_category_highlighted_cmd,
            category_cmds::set_category_color_cmd,
            category_cmds::reorder_categories_cmd,
            category_cmds::move_and_reorder_categories_cmd,
            category_cmds::delete_category_cmd,
            metadata_cmds::list_contexts_cmd,
            metadata_cmds::list_project_contexts_cmd,
            metadata_cmds::create_context_cmd,
            metadata_cmds::update_context_cmd,
            metadata_cmds::delete_context_cmd,
            metadata_cmds::list_entry_types_cmd,
            metadata_cmds::create_entry_type_cmd,
            metadata_cmds::update_entry_type_cmd,
            metadata_cmds::delete_entry_type_cmd,
            entry_cmds::list_entries_cmd,
            entry_cmds::list_pinned_entries_cmd,
            entry_cmds::get_entry_cmd,
            entry_cmds::create_entry_cmd,
            entry_cmds::update_entry_cmd,
            entry_cmds::set_entry_pinned_cmd,
            entry_cmds::delete_entry_cmd,
            entry_cmds::list_category_backlinks_cmd,
            entry_cmds::list_project_topics_cmd,
            entry_cmds::list_entry_ids_by_topic_cmd,
            entry_cmds::reveal_vault_file_in_explorer_cmd,
            search_cmds::search_workspace_cmd,
            search_cmds::list_recent_activity_cmd,
            kanban_cmds::list_kanban_columns_cmd,
            kanban_cmds::create_kanban_column_cmd,
            kanban_cmds::update_kanban_column_cmd,
            kanban_cmds::reorder_kanban_columns_cmd,
            kanban_cmds::delete_kanban_column_cmd,
            kanban_cmds::list_kanban_tasks_cmd,
            kanban_cmds::create_kanban_task_cmd,
            kanban_cmds::update_kanban_task_cmd,
            kanban_cmds::move_kanban_task_cmd,
            kanban_cmds::link_entry_to_kanban_task_cmd,
            kanban_cmds::set_entry_kanban_column_cmd,
            kanban_cmds::delete_kanban_task_cmd,
            window_cmds::open_project_plan_window_cmd,
            window_cmds::close_window_cmd,
            float_note_cmds::open_float_note_cmd,
            float_note_cmds::duplicate_float_note_window_cmd,
            float_note_cmds::restore_float_note_windows_cmd,
            float_note_cmds::close_float_note_window_cmd,
            float_note_cmds::focus_main_window_cmd,
            float_note_cmds::set_float_note_prefs_cmd,
            float_note_cmds::save_float_window_geometry_cmd,
            float_note_cmds::list_float_notes_cmd,
            float_note_cmds::get_float_note_cmd,
            float_note_cmds::save_float_note_cmd,
            float_note_cmds::delete_float_note_cmd,
            float_note_cmds::add_float_note_images_from_paths_cmd,
            float_note_cmds::pick_float_note_images_cmd,
            float_note_cmds::add_float_note_image_bytes_cmd,
            float_note_cmds::remove_float_note_image_cmd,
            float_note_cmds::reorder_float_note_images_cmd,
            float_note_cmds::read_float_note_image_cmd,
            float_note_cmds::get_float_plugin_doc_cmd,
            float_note_cmds::save_float_plugin_doc_cmd,
            plugin_cmds::list_float_plugins_cmd,
            plugin_cmds::pick_float_plugin_file_cmd,
            plugin_cmds::install_float_plugin_cmd,
            plugin_cmds::remove_float_plugin_cmd,
            theme_cmds::get_theme_studio_bundle_cmd,
            theme_cmds::update_theme_settings_cmd,
            backup_cmds::list_backup_targets_cmd,
            backup_cmds::create_backup_target_cmd,
            backup_cmds::update_backup_target_cmd,
            backup_cmds::delete_backup_target_cmd,
            backup_cmds::list_backup_snapshots_cmd,
            backup_cmds::run_backup_now_cmd,
            backup_cmds::run_all_enabled_backups_cmd,
            security_cmds::get_security_settings_cmd,
            security_cmds::set_screen_capture_protection_cmd,
            security_cmds::set_app_password_cmd,
            security_cmds::remove_app_password_cmd,
            security_cmds::unlock_app_cmd,
            security_cmds::lock_app_now_cmd,
            security_cmds::apply_ambient_workspace_seed_cmd,
            security_cmds::remove_ambient_workspace_seed_cmd,
            security_cmds::update_security_preferences_cmd,
            security_cmds::lock_for_inactivity_cmd,
            security_cmds::arm_clipboard_clear_cmd,
            security_cmds::get_content_locks_cmd,
            security_cmds::set_content_password_cmd,
            security_cmds::remove_content_password_cmd,
            security_cmds::unlock_content_cmd,
            security_cmds::relock_content_cmd,
            sentinel_cmds::list_sentinel_nodes_cmd,
            sentinel_cmds::deploy_sentinel_node_cmd,
            sentinel_cmds::refresh_sentinel_node_cmd,
            sentinel_cmds::remove_sentinel_node_cmd,
        ])
        .build(tauri::generate_context!());

    let app = match build_result {
        Ok(built_app) => built_app,
        Err(err) => {
            build_fail_state.shutdown_cleanly();
            primary_guard.release_lock_file();
            report_fatal_startup_error(
                "SaveThePlan Window Error",
                &format!("Failed to initialize SaveThePlan desktop window:\n{err}"),
                Some(&app_config_dir),
                &desktop_name,
            );
            return;
        }
    };

    let ipc_handle = app.handle().clone();
    let ipc_state = exit_state.clone();
    primary_guard.attach_command_handler(move |cmd| match cmd {
        InstanceCommand::Activate => {
            window_cmds::focus_main_window(&ipc_handle);
        }
        InstanceCommand::Shutdown => {
            window_cmds::begin_application_exit(&ipc_handle, &ipc_state);
        }
    });

    app.run(move |app_handle, event| {
        if let RunEvent::Exit = event {
            exit_state.shutdown_cleanly();
            primary_guard.release_lock_file();
            app_handle.cleanup_before_exit();
            std::process::exit(0);
        }
    });
}

#[cfg(test)]
mod step3_integration_tests {
    use crate::backup::snapshot_engine::{run_all_enabled_backups, run_snapshot_for_target};
    use crate::db::backups_repo::{create_backup_target, list_snapshots_for_target};
    use crate::db::categories_repo::create_category;
    use crate::db::entries_repo::{create_entry, get_entry_by_id};
    use crate::db::projects_repo::create_project;
    use crate::db::search_repo::search_workspace;
    use crate::db::theme_repo::{
        clear_password_lock, get_stored_security_record, set_password_lock_hash,
    };
    use crate::domain::models::{
        NewBackupTargetInput, NewCategoryInput, NewEntryInput, NewProjectInput,
    };
    use crate::domain::password_lock::{hash_app_password, verify_app_password};
    use crate::state::AppState;
    use crate::storage::atomic_io::write_string_atomically;
    use savetheplan_sentinel::deploy_sentinel_endpoint;
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use uuid::Uuid;

    #[test]
    fn verifies_multi_resolution_icons_and_argon2id_startup_lock_gate() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let png_bytes = fs::read(manifest_dir.join("icons").join("icon.png")).unwrap();
        assert!(png_bytes.len() > 1000);
        assert_eq!(&png_bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert_eq!(&png_bytes[12..16], b"IHDR");
        let width = u32::from_be_bytes([png_bytes[16], png_bytes[17], png_bytes[18], png_bytes[19]]);
        let height = u32::from_be_bytes([png_bytes[20], png_bytes[21], png_bytes[22], png_bytes[23]]);
        assert_eq!(width, 256);
        assert_eq!(height, 256);
        assert_eq!(png_bytes[24], 8);
        assert_eq!(png_bytes[25], 6);

        let ico_bytes = fs::read(manifest_dir.join("icons").join("icon.ico")).unwrap();
        assert!(ico_bytes.len() > 8000);
        let reserved = u16::from_le_bytes([ico_bytes[0], ico_bytes[1]]);
        let icon_type = u16::from_le_bytes([ico_bytes[2], ico_bytes[3]]);
        let frame_count = u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]);
        assert_eq!(reserved, 0);
        assert_eq!(icon_type, 1);
        assert_eq!(frame_count, 9);

        /* Tauri takes the first frame as window and taskbar icon, so 48 px comes first */
        let expected_dim_bytes = [48u8, 16u8, 20u8, 24u8, 32u8, 40u8, 64u8, 128u8, 0u8];
        for (i, &expected_dim) in expected_dim_bytes.iter().enumerate() {
            let entry_base = 6 + (i * 16);
            assert_eq!(ico_bytes[entry_base], expected_dim);
            assert_eq!(ico_bytes[entry_base + 1], expected_dim);
            let bpp = u16::from_le_bytes([ico_bytes[entry_base + 6], ico_bytes[entry_base + 7]]);
            assert_eq!(bpp, 32);
            let size = u32::from_le_bytes([
                ico_bytes[entry_base + 8],
                ico_bytes[entry_base + 9],
                ico_bytes[entry_base + 10],
                ico_bytes[entry_base + 11],
            ]) as usize;
            let offset = u32::from_le_bytes([
                ico_bytes[entry_base + 12],
                ico_bytes[entry_base + 13],
                ico_bytes[entry_base + 14],
                ico_bytes[entry_base + 15],
            ]) as usize;
            assert!(size > 0);
            assert!(offset + size <= ico_bytes.len());
        }

        /* Startup password lock gate lifecycle */
        let sandbox = env::temp_dir().join(format!("stp_lock_gate_{}", Uuid::new_v4()));
        let app_config = sandbox.join("AppConfig");

        {
            let state_initial = AppState::initialize_with_config_dir(app_config.clone(), false).unwrap();
            assert!(state_initial.is_unlocked());
            state_initial.ensure_unlocked().unwrap();

            let phc = hash_app_password("VaultMasterKey88".to_string()).unwrap();
            {
                let session = state_initial.lock_session();
                set_password_lock_hash(&session.db, &phc).unwrap();
            }
        }

        /* Reopening AppState with password_lock_enabled starts locked */
        {
            let state_reopened = AppState::initialize_with_config_dir(app_config.clone(), false).unwrap();
            assert!(!state_reopened.is_unlocked());
            assert!(state_reopened.ensure_unlocked().is_err());

            let stored_hash = {
                let session = state_reopened.lock_session();
                get_stored_security_record(&session.db).unwrap().password_hash
            };
            assert!(!verify_app_password("BadKey".to_string(), &stored_hash).unwrap());
            assert!(verify_app_password("VaultMasterKey88".to_string(), &stored_hash).unwrap());

            state_reopened.set_unlocked(true);
            state_reopened.ensure_unlocked().unwrap();

            {
                let session = state_reopened.lock_session();
                clear_password_lock(&session.db).unwrap();
            }
        }

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn verifies_incremental_multi_path_backups_pruning_and_concurrent_run_guard() {
        let sandbox = env::temp_dir().join(format!("stp_step3_bkp_{}", Uuid::new_v4()));
        let app_config = sandbox.join("AppConfig");
        let drive_one = sandbox.join("BackupDriveOne");
        let drive_two = sandbox.join("BackupDriveTwo");
        let sample_file = sandbox.join("incoming").join("spec.txt");

        write_string_atomically(&sample_file, "Immutable BLAKE3 attachment payload").unwrap();

        let state = AppState::initialize_with_config_dir(app_config, false).unwrap();

        let (project, cat) = {
            let mut session = state.lock_session();
            let vault_root = session.bootstrap.active_vault_dir.clone();
            let proj = create_project(
                &mut session.db,
                &vault_root,
                &NewProjectInput {
                    name: "Backup Verification Project".to_string(),
                    overview_markdown: Some("Initial project overview".to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
            let cat = create_category(
                &mut session.db,
                &NewCategoryInput {
                    project_id: proj.id.clone(),
                    name: "Engineering".to_string(),
                    ..Default::default()
                },
            )
            .unwrap();
            create_entry(
                &mut session.db,
                &NewEntryInput {
                    project_id: proj.id.clone(),
                    category_id: cat.id.clone(),
                    context_id: None,
                    entry_type_id: None,
                    body_markdown: "First entry with attachment #backup_test".to_string(),
                    attachment_source_paths: vec![sample_file.to_string_lossy().to_string()],
                },
            )
            .unwrap();
            (proj, cat)
        };

        let (target_one, target_two) = {
            let session = state.lock_session();
            let guard_one = state.build_guard_for_backup_target(&session, None).unwrap();
            let t1 = create_backup_target(
                &session.db,
                &guard_one,
                &NewBackupTargetInput {
                    label: "Primary SSD".to_string(),
                    target_path: drive_one.to_string_lossy().to_string(),
                    interval_minutes: Some(15),
                    max_snapshots: Some(2),
                },
            )
            .unwrap();

            let guard_two = state.build_guard_for_backup_target(&session, None).unwrap();
            let t2 = create_backup_target(
                &session.db,
                &guard_two,
                &NewBackupTargetInput {
                    label: "External USB".to_string(),
                    target_path: drive_two.to_string_lossy().to_string(),
                    interval_minutes: Some(30),
                    max_snapshots: Some(5),
                },
            )
            .unwrap();
            (t1, t2)
        };

        let first_batch = run_all_enabled_backups(&state).unwrap();
        assert_eq!(first_batch.len(), 2);
        assert!(first_batch.iter().all(|s| s.is_hash_verified));
        assert!(first_batch.iter().all(|s| s.files_copied_count >= 4));
        assert!(first_batch.iter().all(|s| s.files_reused_count == 0));

        {
            let mut session = state.lock_session();
            create_entry(
                &mut session.db,
                &NewEntryInput {
                    project_id: project.id.clone(),
                    category_id: cat.id.clone(),
                    context_id: None,
                    entry_type_id: None,
                    body_markdown: "Second incremental entry".to_string(),
                    attachment_source_paths: Vec::new(),
                },
            )
            .unwrap();
        }

        let snap_two = run_snapshot_for_target(&state, &target_one.id, true)
            .unwrap()
            .unwrap();
        assert!(snap_two.is_hash_verified);
        assert!(snap_two.files_reused_count >= 3);
        assert!(snap_two.files_copied_count >= 2);

        let snap_three = run_snapshot_for_target(&state, &target_one.id, true)
            .unwrap()
            .unwrap();
        assert!(snap_three.is_hash_verified);

        {
            let session = state.lock_session();
            let retained = list_snapshots_for_target(&session.db, &target_one.id, 20).unwrap();
            assert_eq!(retained.len(), 2);
        }
        let disk_snap_dirs: Vec<_> = fs::read_dir(drive_one.join("snapshots"))
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(disk_snap_dirs.len(), 2);

        {
            let held_lease = state.try_acquire_backup_lease(&target_one.id).unwrap();
            let manual_conflict = run_snapshot_for_target(&state, &target_one.id, true);
            assert!(manual_conflict.is_err());

            let scheduled_skip = run_snapshot_for_target(&state, &target_one.id, false).unwrap();
            assert!(scheduled_skip.is_none());

            let concurrent_other_target = run_snapshot_for_target(&state, &target_two.id, true)
                .unwrap();
            assert!(concurrent_other_target.is_some());
            drop(held_lease);
        }

        state.shutdown_scheduler();
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn enforces_three_root_mutual_exclusion_and_relocates_vault_releasing_windows_handles() {
        let sandbox = env::temp_dir().join(format!("stp_step3_reloc_{}", Uuid::new_v4()));
        let app_config = sandbox.join("AppConfig");
        let backup_folder = sandbox.join("BackupFolder");
        let sentinel_folder = sandbox.join("SentinelFolder");
        let relocated_vault = sandbox.join("RelocatedPortableVault");

        let state = AppState::initialize_with_config_dir(app_config.clone(), true).unwrap();
        let initial_vault = PathBuf::from(state.get_vault_status().active_vault_dir);

        let entry_id = {
            let mut session = state.lock_session();
            let proj = create_project(
                &mut session.db,
                &initial_vault,
                &NewProjectInput {
                    name: "Portable Alpha".to_string(),
                    ..Default::default()
                },
            )
            .unwrap();
            let cat = create_category(
                &mut session.db,
                &NewCategoryInput {
                    project_id: proj.id.clone(),
                    name: "General".to_string(),
                    ..Default::default()
                },
            )
            .unwrap();
            let entry = create_entry(
                &mut session.db,
                &NewEntryInput {
                    project_id: proj.id,
                    category_id: cat.id,
                    context_id: None,
                    entry_type_id: None,
                    body_markdown: "Portable vault test message #relocation_ok".to_string(),
                    attachment_source_paths: Vec::new(),
                },
            )
            .unwrap();
            entry.id
        };

        {
            let session = state.lock_session();
            let bkp_guard = state.build_guard_for_backup_target(&session, None).unwrap();

            assert!(create_backup_target(
                &session.db,
                &bkp_guard,
                &NewBackupTargetInput {
                    label: "Inside Vault".to_string(),
                    target_path: initial_vault.join("nested_bkp").to_string_lossy().to_string(),
                    interval_minutes: None,
                    max_snapshots: None,
                },
            )
            .is_err());

            create_backup_target(
                &session.db,
                &bkp_guard,
                &NewBackupTargetInput {
                    label: "Safe Backup".to_string(),
                    target_path: backup_folder.to_string_lossy().to_string(),
                    interval_minutes: None,
                    max_snapshots: None,
                },
            )
            .unwrap();
        }

        {
            let (reg_path, snt_guard) = {
                let session = state.lock_session();
                (
                    state.sentinel_endpoints_path(),
                    state.build_guard_for_sentinel_target(&session).unwrap(),
                )
            };

            assert!(deploy_sentinel_endpoint(
                &reg_path,
                &snt_guard,
                "Node In Vault",
                &initial_vault.join("bad_node"),
            )
            .is_err());

            assert!(deploy_sentinel_endpoint(
                &reg_path,
                &snt_guard,
                "Node In Backup",
                &backup_folder.join("bad_node"),
            )
            .is_err());

            deploy_sentinel_endpoint(&reg_path, &snt_guard, "Valid Node", &sentinel_folder).unwrap();
        }

        {
            let session = state.lock_session();
            let bkp_guard_after_sentinel =
                state.build_guard_for_backup_target(&session, None).unwrap();
            assert!(create_backup_target(
                &session.db,
                &bkp_guard_after_sentinel,
                &NewBackupTargetInput {
                    label: "Backup Inside Node".to_string(),
                    target_path: sentinel_folder.join("sub").to_string_lossy().to_string(),
                    interval_minutes: None,
                    max_snapshots: None,
                },
            )
            .is_err());
        }

        assert!(state
            .relocate_vault_root(&backup_folder.join("reloc"))
            .is_err());
        assert!(state
            .relocate_vault_root(&sentinel_folder.join("reloc"))
            .is_err());
        assert!(state
            .relocate_vault_root(&app_config.join("reloc"))
            .is_err());

        let new_status = state.relocate_vault_root(&relocated_vault).unwrap();
        assert_eq!(
            Path::new(&new_status.active_vault_dir),
            relocated_vault.as_path()
        );
        assert!(relocated_vault.join("index").join("savetheplan.db").exists());

        fs::remove_dir_all(&initial_vault)
            .expect("Windows must release all SQLite db, wal, and shm file locks on old vault");

        {
            let session = state.lock_session();
            let moved_entry = get_entry_by_id(&session.db, &entry_id).unwrap();
            assert!(Path::new(&moved_entry.vault_file_path).starts_with(&relocated_vault));
            assert!(Path::new(&moved_entry.vault_file_path).exists());

            let search_hits =
                search_workspace(&session.db, "relocation_ok", None, 10).unwrap();
            assert_eq!(search_hits.entry_hits.len(), 1);
        }

        state.shutdown_scheduler();
        let _ = fs::remove_dir_all(&sandbox);
    }
}

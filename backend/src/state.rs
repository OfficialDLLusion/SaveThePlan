// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Thread safe application state, runtime password lock enforcement, three root mutual path exclusion,
//! concurrent backup target leases, and handle safe Local Vault relocation.

use crate::backup::scheduler::BackupSchedulerHandle;
use crate::backup::snapshot_engine::copy_file_flushed_atomic;
use crate::db::backups_repo::{list_backup_targets, reset_stale_running_backup_targets};
use crate::db::categories_repo::{list_categories_for_project, list_category_groups_for_project};
use crate::db::connection::open_database;
use crate::db::kanban_repo::{list_kanban_columns, list_kanban_tasks};
use crate::db::projects_repo::list_projects;
use crate::db::theme_repo::get_stored_security_record;
use crate::domain::models::{ContentLockKind, ContentLockState, VaultStatusInfo};
use crate::error::AppError;
use crate::storage::bootstrap_config::BootstrapConfig;
use crate::storage::vault_lock::VaultLock;
use crate::storage::vault_sync::{
    sync_category_groups_to_vault, sync_category_to_vault, sync_kanban_columns_to_vault,
    sync_kanban_task_to_vault, sync_project_to_vault,
};
use parking_lot::{Mutex, MutexGuard};
use rusqlite::{params, Connection};
use savetheplan_sentinel::{
    load_sentinel_endpoints, normalize_windows_path, remove_sentinel_endpoint,
    remove_unresolved_sentinel_record, ForbiddenRootGuard, SentinelRemoval,
};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use walkdir::WalkDir;

pub struct VaultSession {
    pub bootstrap: BootstrapConfig,
    pub db: Connection,
    /* Keeps every other process away from this vault for as long as the session uses it */
    pub vault_lock: VaultLock,
}

pub struct AppStateInner {
    pub app_config_dir: PathBuf,
    pub session: Mutex<VaultSession>,
    pub is_unlocked: AtomicBool,
    pub is_shutting_down: AtomicBool,
    pub shutdown_completed: AtomicBool,
    pub running_backup_targets: Mutex<HashSet<String>>,
    pub scheduler: Mutex<Option<BackupSchedulerHandle>>,
    pub webview_data_dir: Mutex<Option<PathBuf>>,
    /* Files the user picked or dropped in from Explorer this session; a short leaf lock */
    pub approved_source_files: Mutex<crate::domain::source_registry::SourceFileRegistry>,
    /* App Password back-off; a leaf lock held across one verification, never with the session */
    pub unlock_throttle: Mutex<crate::domain::unlock_throttle::UnlockThrottle>,
    /* Counts finished vault writes (each announced by a workspace sync event), so a backup run
    can tell whether the vault changed while it copied */
    pub vault_write_generation: AtomicU64,
    /* Projects and channels whose password was entered this session; a leaf lock, may be taken
    while the session mutex is held but never the other way round */
    pub content_unlocks: Mutex<ContentUnlocks>,
    /* Cached copies of two stored protections, read by the window event handler and the
    session watcher without taking the session mutex */
    pub lock_on_minimize: AtomicBool,
    pub lock_on_session_lock: AtomicBool,
}

#[derive(Debug, Default)]
pub struct ContentUnlocks {
    pub projects: HashSet<String>,
    pub categories: HashSet<String>,
}

/// Projects and channels that are password protected and still closed in this session.
#[derive(Debug, Default, Clone)]
pub struct ContentAccess {
    pub closed_projects: HashSet<String>,
    pub closed_categories: HashSet<String>,
}

impl ContentAccess {
    pub fn is_project_closed(&self, project_id: &str) -> bool {
        self.closed_projects.contains(project_id)
    }

    /// A channel is closed by its own password or by its project's.
    pub fn is_category_closed(&self, project_id: &str, category_id: &str) -> bool {
        self.is_project_closed(project_id) || self.closed_categories.contains(category_id)
    }

    pub fn ensure_scope(
        &self,
        scope: &crate::db::content_locks_repo::ContentScope,
    ) -> Result<(), AppError> {
        if self.is_project_closed(&scope.project_id) {
            return Err(AppError::Security(
                "This project is password protected. Enter its password to open it.".to_string(),
            ));
        }
        if let Some(category_id) = scope.category_id.as_deref() {
            if self.closed_categories.contains(category_id) {
                return Err(AppError::Security(
                    "This channel is password protected. Enter its password to open it."
                        .to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct AppState(pub Arc<AppStateInner>);

pub struct ActiveBackupTargetLease {
    state: AppState,
    target_id: String,
}

impl Drop for ActiveBackupTargetLease {
    fn drop(&mut self) {
        let mut active = self.state.0.running_backup_targets.lock();
        active.remove(&self.target_id);
    }
}

impl AppState {
    pub fn initialize_default() -> Result<Self, AppError> {
        let app_config_dir = BootstrapConfig::resolve_default_app_config_dir()?;
        Self::initialize_with_config_dir(app_config_dir, true)
    }

    pub fn initialize_with_config_dir(
        app_config_dir: PathBuf,
        spawn_scheduler: bool,
    ) -> Result<Self, AppError> {
        let bootstrap = BootstrapConfig::load_or_write_default(&app_config_dir)?;
        /* Nothing is created, recovered or opened in a vault folder that fails this check */
        Self::ensure_configured_vault_is_usable(&app_config_dir, &bootstrap.active_vault_dir)?;
        bootstrap.ensure_vault_directories()?;
        /* Before the index is opened or anything below the vault is recovered or migrated */
        let vault_lock = VaultLock::acquire(&bootstrap.index_root_dir())?;
        let mut db = open_database(&bootstrap.sqlite_index_path())?;
        /* Best effort, before the trash recovery judges stored paths against the vault root: a
        vault spelling that an earlier version saved as typed gets the one Windows uses */
        let bootstrap = migrate_legacy_vault_spelling(&app_config_dir, bootstrap, &mut db);
        /* Best effort, also before the trash recovery: an index copied back from a backup or from
        another PC stores the paths of the vault it was taken from */
        adopt_index_from_another_vault_root(&app_config_dir, &bootstrap.active_vault_dir, &mut db);
        /* Best effort, before anything else touches the vault (the single instance guard is held):
        finish interrupted vault deletions, the database tells which of them committed */
        crate::storage::vault_trash::recover_vault_trash(&bootstrap.active_vault_dir, &db);
        /* Best effort: temporary files of writes that a crash or forced exit interrupted, and
        the read-only flag of files copied back from a backup snapshot */
        crate::storage::atomic_io::sweep_vault_files_at_startup(&bootstrap.active_vault_dir);
        let _ = reset_stale_running_backup_targets(&db);
        let security_rec = get_stored_security_record(&db)?;
        let initially_unlocked = !security_rec.password_lock_enabled;

        let state = Self(Arc::new(AppStateInner {
            app_config_dir,
            session: Mutex::new(VaultSession {
                bootstrap,
                db,
                vault_lock,
            }),
            is_unlocked: AtomicBool::new(initially_unlocked),
            is_shutting_down: AtomicBool::new(false),
            shutdown_completed: AtomicBool::new(false),
            running_backup_targets: Mutex::new(HashSet::new()),
            scheduler: Mutex::new(None),
            webview_data_dir: Mutex::new(None),
            approved_source_files: Mutex::default(),
            unlock_throttle: Mutex::default(),
            vault_write_generation: AtomicU64::new(0),
            content_unlocks: Mutex::default(),
            lock_on_minimize: AtomicBool::new(security_rec.lock_on_minimize),
            lock_on_session_lock: AtomicBool::new(security_rec.lock_on_session_lock),
        }));

        if spawn_scheduler {
            state.start_scheduler();
        }

        Ok(state)
    }

    /// bootstrap.json is plain user writable JSON, so the vault folder it names is checked before
    /// anything is created, recovered or opened there. The default `<app config>\vault` is always
    /// accepted; any other folder must be absolute, must not be a drive or share root, and must
    /// neither be, contain, nor lie inside the app config folder. Vault relocation refuses the
    /// same roots and overlaps, so a vault relocated through the app passes, and so does a spelling
    /// that an earlier version saved as typed and Windows rewrites (`E:\Vault.`), which
    /// `migrate_legacy_vault_spelling` changes once the index is open. A spelling for which the
    /// folder guard would judge another folder than the one that holds the vault files is refused:
    /// leading or trailing blanks, and a last name whose trailing dots or spaces Windows drops
    /// only when nothing follows it (`E:\Vault..`); a `\\?\` path is opened as spelled, and the
    /// guard resolves its literal names. A folder that cannot be resolved right now, or whose drive
    /// or share is not connected, also stops the startup, with an error that does not blame
    /// bootstrap.json (`configured_vault_refusal`); the drive is checked first, as the spelling
    /// checks may need to look into the folder.
    fn ensure_configured_vault_is_usable(
        app_config_dir: &Path,
        vault_dir: &Path,
    ) -> Result<(), AppError> {
        let default_vault_dir = BootstrapConfig::default_vault_dir(app_config_dir);
        if vault_dir == default_vault_dir {
            return Ok(());
        }
        let bootstrap_file = BootstrapConfig::bootstrap_file_path(app_config_dir);
        /* A drive or share that is not connected right now is no reason to edit bootstrap.json, and
        nothing can tell then whether a padded spelling names the folder that holds the vault */
        if vault_dir.is_absolute() && !vault_dir.ancestors().last().is_some_and(Path::exists) {
            return Err(AppError::Storage(format!(
                "The Local Vault folder {} named in {} cannot be reached. If it is on a removable drive or a network share, connect it and start SaveThePlan again.",
                vault_dir.display(),
                bootstrap_file.display()
            )));
        }
        /* The folder guard reads a padded spelling trimmed, which may be another folder than the
        one every file of the session is opened in */
        if let Err(err) = savetheplan_sentinel::ensure_unpadded_path(vault_dir) {
            /* Windows keeps a trailing no-break or ideographic space in a folder name, so an
            earlier version that used such a spelling as stored kept the vault in that very
            folder, where its index then lies. A relative (leading blank) spelling is not probed */
            let holds_the_vault =
                vault_dir.is_absolute() && vault_dir.join("index").join("savetheplan.db").is_file();
            return Err(if holds_the_vault {
                padded_vault_folder_in_use(app_config_dir, vault_dir)
            } else {
                refused_configured_vault(app_config_dir, vault_dir, &err.to_string())
            });
        }
        /* The folder guard resolves the vault folder itself, every vault file is opened below it */
        if let Some(opened_below) = vault_dir
            .is_absolute()
            .then(|| folder_opened_below_if_different(vault_dir))
            .flatten()
        {
            return Err(refused_configured_vault(
                app_config_dir,
                vault_dir,
                &format!(
                    "Windows would open the vault files below it in another folder, {}, because its last folder name ends in dots or spaces",
                    opened_below.display()
                ),
            ));
        }

        /* Another spelling of the default vault (letter case, separators, a verbatim prefix) */
        if vault_dir.is_absolute()
            && matches!(
                (normalize_windows_path(vault_dir), normalize_windows_path(&default_vault_dir)),
                (Ok(configured), Ok(default)) if configured == default
            )
        {
            return Ok(());
        }
        if !vault_dir.is_absolute() {
            return Err(refused_configured_vault(
                app_config_dir,
                vault_dir,
                "the path is not absolute",
            ));
        }
        /* Resolved on its own: a failure here is about the app data folder, not the vault */
        let guard = ForbiddenRootGuard::new(&[app_config_dir.to_path_buf()])
            .map_err(|err| cannot_resolve_folder("the app data folder", app_config_dir, &err))?;
        match guard.validate_candidate(vault_dir) {
            Ok(_) => Ok(()),
            Err(err) => Err(configured_vault_refusal(app_config_dir, vault_dir, &err)),
        }
    }

    pub fn note_vault_write(&self) {
        self.0.vault_write_generation.fetch_add(1, Ordering::SeqCst);
    }

    pub fn vault_write_generation(&self) -> u64 {
        self.0.vault_write_generation.load(Ordering::SeqCst)
    }

    pub fn lock_session(&self) -> MutexGuard<'_, VaultSession> {
        self.0.session.lock()
    }

    pub fn is_unlocked(&self) -> bool {
        self.0.is_unlocked.load(Ordering::SeqCst)
    }

    pub fn set_unlocked(&self, unlocked: bool) {
        self.0.is_unlocked.store(unlocked, Ordering::SeqCst);
        if !unlocked {
            /* Locking the app also closes every project and channel opened with its password */
            self.relock_all_content();
        }
    }

    pub fn relock_all_content(&self) {
        let mut unlocks = self.0.content_unlocks.lock();
        unlocks.projects.clear();
        unlocks.categories.clear();
    }

    pub fn relock_content(&self, kind: ContentLockKind, target_id: &str) {
        let mut unlocks = self.0.content_unlocks.lock();
        match kind {
            ContentLockKind::Project => unlocks.projects.remove(target_id),
            ContentLockKind::Category => unlocks.categories.remove(target_id),
        };
    }

    pub fn mark_content_unlocked(&self, kind: ContentLockKind, target_id: &str) {
        let mut unlocks = self.0.content_unlocks.lock();
        match kind {
            ContentLockKind::Project => unlocks.projects.insert(target_id.to_string()),
            ContentLockKind::Category => unlocks.categories.insert(target_id.to_string()),
        };
    }

    /// Locked items whose password was not entered this session. `conn` is the session's
    /// connection, so the caller already holds the session mutex; the unlock set is a leaf lock.
    pub fn content_access(&self, conn: &Connection) -> Result<ContentAccess, AppError> {
        let locked = crate::db::content_locks_repo::list_locked_ids(conn)?;
        let unlocks = self.0.content_unlocks.lock();
        Ok(ContentAccess {
            closed_projects: locked
                .projects
                .into_iter()
                .filter(|id| !unlocks.projects.contains(id))
                .collect(),
            closed_categories: locked
                .categories
                .into_iter()
                .filter(|id| !unlocks.categories.contains(id))
                .collect(),
        })
    }

    /// Refuses a command on an item inside a project or channel that has a password which was
    /// not entered this session. Items that do not exist pass, so the command reports its usual
    /// not-found error.
    pub fn ensure_content_access(
        &self,
        conn: &Connection,
        item: crate::db::content_locks_repo::ContentRef<'_>,
    ) -> Result<(), AppError> {
        let Some(scope) = crate::db::content_locks_repo::resolve_scope(conn, item)? else {
            return Ok(());
        };
        self.content_access(conn)?.ensure_scope(&scope)
    }

    pub fn content_lock_state(&self, conn: &Connection) -> Result<ContentLockState, AppError> {
        let locked = crate::db::content_locks_repo::list_locked_ids(conn)?;
        let unlocks = self.0.content_unlocks.lock();
        let mut state = ContentLockState {
            unlocked_project_ids: locked
                .projects
                .iter()
                .filter(|id| unlocks.projects.contains(*id))
                .cloned()
                .collect(),
            unlocked_category_ids: locked
                .categories
                .iter()
                .filter(|id| unlocks.categories.contains(*id))
                .cloned()
                .collect(),
            locked_project_ids: locked.projects.into_iter().collect(),
            locked_category_ids: locked.categories.into_iter().collect(),
        };
        state.locked_project_ids.sort();
        state.locked_category_ids.sort();
        state.unlocked_project_ids.sort();
        state.unlocked_category_ids.sort();
        Ok(state)
    }

    pub fn lock_on_minimize(&self) -> bool {
        self.0.lock_on_minimize.load(Ordering::SeqCst)
    }

    pub fn lock_on_session_lock(&self) -> bool {
        self.0.lock_on_session_lock.load(Ordering::SeqCst)
    }

    pub fn cache_lock_triggers(&self, on_minimize: bool, on_session_lock: bool) {
        self.0.lock_on_minimize.store(on_minimize, Ordering::SeqCst);
        self.0
            .lock_on_session_lock
            .store(on_session_lock, Ordering::SeqCst);
    }

    pub fn ensure_unlocked(&self) -> Result<(), AppError> {
        if !self.is_unlocked() {
            return Err(AppError::Security(
                "Workspace is locked. Enter your password to continue.".to_string(),
            ));
        }
        Ok(())
    }

    pub fn app_config_dir(&self) -> &Path {
        &self.0.app_config_dir
    }

    pub fn sentinel_endpoints_path(&self) -> PathBuf {
        BootstrapConfig::sentinel_endpoints_file_path(&self.0.app_config_dir)
    }

    pub fn start_scheduler(&self) {
        let mut sched_slot = self.0.scheduler.lock();
        if sched_slot.is_none() {
            *sched_slot = Some(BackupSchedulerHandle::spawn(self.clone()));
        }
    }

    pub fn notify_backup_schedule_changed(&self) {
        let sched_slot = self.0.scheduler.lock();
        if let Some(ref handle) = *sched_slot {
            handle.notify_schedule_changed();
        }
    }

    pub fn shutdown_scheduler(&self) {
        let mut sched_slot = self.0.scheduler.lock();
        if let Some(mut handle) = sched_slot.take() {
            handle.shutdown();
        }
    }

    pub fn set_webview_data_dir(&self, dir: PathBuf) {
        *self.0.webview_data_dir.lock() = Some(dir);
    }

    pub fn webview_data_dir(&self) -> Option<PathBuf> {
        self.0.webview_data_dir.lock().clone()
    }

    pub fn mark_shutting_down(&self) {
        self.0.is_shutting_down.store(true, Ordering::SeqCst);
    }

    pub fn is_shutting_down(&self) -> bool {
        self.0.is_shutting_down.load(Ordering::SeqCst)
    }

    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.0.is_shutting_down
    }

    pub fn shutdown_cleanly(&self) {
        self.mark_shutting_down();
        if self.0.shutdown_completed.swap(true, Ordering::SeqCst) {
            return;
        }
        self.shutdown_scheduler();
        if let Some(session) = self.0.session.try_lock_for(Duration::from_millis(250)) {
            let _ = session.db.busy_timeout(Duration::from_millis(200));
            if session
                .db
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
                .is_err()
            {
                let _ = session
                    .db
                    .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()));
            }
        }
    }

    pub fn try_acquire_backup_lease(&self, target_id: &str) -> Option<ActiveBackupTargetLease> {
        let mut active = self.0.running_backup_targets.lock();
        if active.contains(target_id) {
            return None;
        }
        active.insert(target_id.to_string());
        Some(ActiveBackupTargetLease {
            state: self.clone(),
            target_id: target_id.to_string(),
        })
    }

    pub fn has_any_running_backup(&self) -> bool {
        !self.0.running_backup_targets.lock().is_empty()
    }

    pub fn get_vault_status(&self) -> VaultStatusInfo {
        let session = self.lock_session();
        VaultStatusInfo {
            app_config_dir: self.0.app_config_dir.to_string_lossy().to_string(),
            active_vault_dir: session
                .bootstrap
                .active_vault_dir
                .to_string_lossy()
                .to_string(),
            sqlite_index_path: session
                .bootstrap
                .sqlite_index_path()
                .to_string_lossy()
                .to_string(),
        }
    }

    pub fn build_guard_for_vault_relocation(
        &self,
        session: &VaultSession,
    ) -> Result<ForbiddenRootGuard, AppError> {
        let own = vec![self.0.app_config_dir.clone()];
        let mut others = Vec::new();
        for target in list_backup_targets(&session.db)? {
            others.push(PathBuf::from(target.target_path));
        }
        for sentinel in load_sentinel_endpoints(&self.sentinel_endpoints_path())? {
            others.push(PathBuf::from(sentinel.target_path));
        }
        guard_for_protected_folders(own, others)
    }

    pub fn build_guard_for_backup_target(
        &self,
        session: &VaultSession,
        exclude_target_id: Option<&str>,
    ) -> Result<ForbiddenRootGuard, AppError> {
        let own = vec![
            self.0.app_config_dir.clone(),
            session.bootstrap.active_vault_dir.clone(),
        ];
        let mut others = Vec::new();
        for target in list_backup_targets(&session.db)? {
            if exclude_target_id.is_some_and(|ex| ex == target.id) {
                continue;
            }
            others.push(PathBuf::from(target.target_path));
        }
        for sentinel in load_sentinel_endpoints(&self.sentinel_endpoints_path())? {
            others.push(PathBuf::from(sentinel.target_path));
        }
        guard_for_protected_folders(own, others)
    }

    pub fn build_guard_for_sentinel_target(
        &self,
        session: &VaultSession,
    ) -> Result<ForbiddenRootGuard, AppError> {
        let own = vec![
            self.0.app_config_dir.clone(),
            session.bootstrap.active_vault_dir.clone(),
        ];
        let mut others = Vec::new();
        for target in list_backup_targets(&session.db)? {
            others.push(PathBuf::from(target.target_path));
        }
        guard_for_protected_folders(own, others)
    }

    /// Removes the decoy workspace stored as `target_dir`, the spelling the list passes. Whether
    /// only its list entry can go is decided before the guard over the protected folders is built,
    /// which reads the stored backup targets: one whose spelling that guard refuses would
    /// otherwise keep a record in the list whose removal touches nothing on disk.
    pub fn remove_sentinel_target(&self, target_dir: &Path) -> Result<SentinelRemoval, AppError> {
        let index_path = self.sentinel_endpoints_path();
        if let Some(removal) = remove_unresolved_sentinel_record(&index_path, target_dir)? {
            return Ok(removal);
        }
        let guard = {
            let session = self.lock_session();
            self.build_guard_for_sentinel_target(&session)?
        };
        Ok(remove_sentinel_endpoint(&index_path, &guard, target_dir)?)
    }

    pub fn relocate_vault_root(&self, new_vault_dir: &Path) -> Result<VaultStatusInfo, AppError> {
        self.ensure_unlocked()?;
        ensure_vault_destination_syntax(new_vault_dir)?;
        let new_vault_dir = lexical_vault_destination(new_vault_dir)?;
        let new_vault_dir = new_vault_dir.as_path();

        /* Check the backup leases while holding the session lock: a snapshot takes its lease
        before it locks the session to read the vault and index paths, so a run either shows up
        here or waits for the relocation and then reads the new paths (lock order: session,
        then the lease set) */
        let mut session = self.lock_session();
        if self.has_any_running_backup() {
            return Err(AppError::Validation(
                "Please wait for running backup snapshots to finish before relocating the Local Vault"
                    .to_string(),
            ));
        }
        let old_vault_dir = session.bootstrap.active_vault_dir.clone();

        let old_key = normalize_windows_path(&old_vault_dir).map_err(|err| {
            cannot_resolve_folder("the current Local Vault folder", &old_vault_dir, &err)
        })?;
        let new_key = normalize_windows_path(new_vault_dir).map_err(|err| {
            cannot_resolve_folder("the new Local Vault folder", new_vault_dir, &err)
        })?;
        if old_key == new_key {
            return Ok(VaultStatusInfo {
                app_config_dir: self.0.app_config_dir.to_string_lossy().to_string(),
                active_vault_dir: session
                    .bootstrap
                    .active_vault_dir
                    .to_string_lossy()
                    .to_string(),
                sqlite_index_path: session
                    .bootstrap
                    .sqlite_index_path()
                    .to_string_lossy()
                    .to_string(),
            });
        }

        let guard = self.build_guard_for_vault_relocation(&session)?;
        guard.validate_candidate(new_vault_dir).map_err(|err| {
            crate::error::folder_guard_refusal("New Local Vault folder", new_vault_dir, &err)
        })?;

        if is_strict_subpath_or_parent(&old_key, &new_key) {
            return Err(AppError::Validation(
                "New Local Vault folder cannot be nested inside or wrap the current Local Vault folder"
                    .to_string(),
            ));
        }

        ensure_destination_vault_folder_is_empty(new_vault_dir)?;

        fs::create_dir_all(new_vault_dir.join("projects"))?;
        fs::create_dir_all(new_vault_dir.join("attachments"))?;
        fs::create_dir_all(new_vault_dir.join("index"))?;
        /* The destination is locked before anything is copied into it; the old vault's lock
        is released with the old session below */
        let new_vault_lock = VaultLock::acquire(&new_vault_dir.join("index"))?;

        /* "notes": floating notes (schema v8); missing in vaults that never had one */
        for sub in ["projects", "attachments", "notes"] {
            let src_sub = old_vault_dir.join(sub);
            let dst_sub = new_vault_dir.join(sub);
            copy_directory_tree_atomically(&src_sub, &dst_sub)?;
        }

        let new_db_path = new_vault_dir.join("index").join("savetheplan.db");
        {
            let mut dest_conn = Connection::open(&new_db_path)?;
            let online_backup = rusqlite::backup::Backup::new(&session.db, &mut dest_conn)?;
            online_backup.run_to_completion(256, Duration::from_millis(0), None)?;
        }

        let mut new_conn = open_database(&new_db_path)?;
        rewrite_relocated_vault_paths_in_tx(&mut new_conn, &old_vault_dir, new_vault_dir, false)?;
        resync_relocated_json_metadata(&new_conn)?;

        let new_bootstrap =
            BootstrapConfig::relocate_vault_root(&self.0.app_config_dir, new_vault_dir)?;

        let _ = session
            .db
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));

        let old_session = std::mem::replace(
            &mut *session,
            VaultSession {
                bootstrap: new_bootstrap.clone(),
                db: new_conn,
                vault_lock: new_vault_lock,
            },
        );
        drop(old_session);

        Ok(VaultStatusInfo {
            app_config_dir: self.0.app_config_dir.to_string_lossy().to_string(),
            active_vault_dir: new_bootstrap.active_vault_dir.to_string_lossy().to_string(),
            sqlite_index_path: new_bootstrap
                .sqlite_index_path()
                .to_string_lossy()
                .to_string(),
        })
    }

    /* Picked or Explorer dropped regular files become import sources; file I/O runs unlocked */
    pub fn approve_source_files<P: AsRef<Path>>(&self, paths: &[P]) -> usize {
        crate::domain::source_registry::approve_regular_files(&self.0.approved_source_files, paths)
    }

    pub fn is_source_file_approved(&self, path: &Path) -> bool {
        crate::domain::source_registry::is_approved_source_file(&self.0.approved_source_files, path)
    }

    /* Validation error with `refusal` for the first non-empty path that was never approved */
    pub fn ensure_source_files_approved<'a, I>(
        &self,
        raw_paths: I,
        refusal: &str,
    ) -> Result<(), AppError>
    where
        I: IntoIterator<Item = &'a str>,
    {
        crate::domain::source_registry::ensure_approved_source_files(
            &self.0.approved_source_files,
            raw_paths,
            refusal,
        )
    }

    /* One App Password check; while a back-off runs, `verify` is not called at all */
    /* Lock order: read the stored hash under the session mutex first; `verify` takes no lock */
    pub fn verify_password_with_backoff<F>(&self, verify: F) -> Result<bool, AppError>
    where
        F: FnOnce() -> Result<bool, AppError>,
    {
        crate::domain::unlock_throttle::verify_with_backoff(
            &self.0.unlock_throttle,
            std::time::Instant::now,
            verify,
        )
    }
}

/// Startup error for a configured Local Vault folder that the folder guard refused. Only a folder
/// that breaks the Local Vault folder rules is blamed on bootstrap.json. A folder that cannot be
/// resolved (access denied, or storage that cannot report the folder's final path) may still hold
/// the real vault: the startup fails all the same, but the text only asks to make the folder
/// available. It gives no advice to edit or delete bootstrap.json, after which relocation (it only
/// accepts an empty destination) could never select that vault again.
fn configured_vault_refusal(
    app_config_dir: &Path,
    vault_dir: &Path,
    err: &savetheplan_sentinel::PathGuardError,
) -> AppError {
    use savetheplan_sentinel::PathGuardError as Refusal;
    match err {
        Refusal::IoResolutionFailed(detail) => AppError::Storage(format!(
            "The Local Vault folder {} named in {} cannot be resolved ({detail}). Check that the folder and its drive or share are available and that your Windows account can open it, then start SaveThePlan again.",
            vault_dir.display(),
            BootstrapConfig::bootstrap_file_path(app_config_dir).display()
        )),
        /* Every other refusal is about the folder's form or place (empty, '..', a drive or share
        root, an overlap with the app data folder), and so is any form a newer guard refuses */
        _ => refused_configured_vault(app_config_dir, vault_dir, &err.to_string()),
    }
}

/// Startup error for a configured vault folder whose name ends with a blank that Windows keeps
/// and that holds the vault. A path ending with a backslash names that folder for every check, and
/// relocation then moves the vault to a clean folder; renaming the folder would not help, as the
/// index stores every item path with the current name.
fn padded_vault_folder_in_use(app_config_dir: &Path, vault_dir: &Path) -> AppError {
    AppError::Validation(format!(
        "{} names {} as the Local Vault folder. Your Local Vault is in that folder, whose name ends with a blank character, and SaveThePlan opens such a folder only when its path ends with a backslash. Close SaveThePlan, add a backslash at the end of active_vault_dir in bootstrap.json (written \\\\ there) without removing the blank character, and start SaveThePlan again. Then move the Local Vault to an empty folder whose name does not end with a blank: open Multi Path Backups, choose an empty folder under Active Local Vault Location and click Relocate Local Vault. Do not rename the folder instead, because the index stores the paths of your projects with its current name.",
        BootstrapConfig::bootstrap_file_path(app_config_dir).display(),
        vault_dir.display()
    ))
}

/// Startup error for a configured folder that breaks the Local Vault folder rules.
fn refused_configured_vault(app_config_dir: &Path, vault_dir: &Path, reason: &str) -> AppError {
    AppError::Validation(format!(
        "{} names {} as the Local Vault folder, which SaveThePlan refuses to use: {reason}. A Local Vault folder must be an absolute path, must not be a drive or share root, and must neither be, contain, nor lie inside the app data folder {}. Set active_vault_dir in bootstrap.json back to your Local Vault folder, or delete bootstrap.json to start with the default vault folder {}.",
        BootstrapConfig::bootstrap_file_path(app_config_dir).display(),
        vault_dir.display(),
        app_config_dir.display(),
        BootstrapConfig::default_vault_dir(app_config_dir).display()
    ))
}

/// The original version saved a relocation destination exactly as typed. Windows rewrites a name
/// such as `E:\Vault.` or `E:\Data\..\Vault` whenever it opens the path, so that vault lives in
/// `E:\Vault` and kept working, but bootstrap.json and every stored path still carry the typed
/// spelling, whose segments the vault path checks refuse, so no write would work. Such a spelling
/// is changed once, at startup, to the one Windows opens (GetFullPathNameW) when that one passes
/// the relocation rules and names the same folder; nothing on disk moves. Every row below the
/// typed spelling is rebased in one transaction, also one whose folder the vault checks refuse
/// right now (a junction, a folder the account cannot open), as no later relocation could match
/// the typed spelling. The JSON files are rewritten (best effort) before bootstrap.json is saved,
/// so a crash in between repeats the migration on the next start, where rebasing rows that
/// already carry the new spelling changes nothing. Failures are reported (also in the startup
/// diagnostic log of the app data folder) and never stop the startup; until the rows have changed
/// the configured spelling stays, as it does for a spelling that Windows keeps as it is (a parent
/// folder whose name really ends in a space). Trash markers need no rebase: only this version
/// writes them, and it stages nothing whose path breaks these rules; interrupted deletions are
/// recovered right after the rows changed, before the JSON files are rewritten. Returns the
/// bootstrap for the session.
fn migrate_legacy_vault_spelling(
    app_config_dir: &Path,
    bootstrap: BootstrapConfig,
    conn: &mut Connection,
) -> BootstrapConfig {
    let configured = bootstrap.active_vault_dir.as_path();
    if configured == BootstrapConfig::default_vault_dir(app_config_dir)
        || ensure_vault_destination_syntax(configured).is_ok()
    {
        return bootstrap;
    }
    /* Release builds have no console, so every report also goes to the startup diagnostic log */
    let report = |details: String| {
        eprintln!("{details}");
        crate::instance_guard::append_startup_diagnostic_log(Some(app_config_dir), &details);
    };
    let Some(respelled) = windows_vault_spelling(configured) else {
        report(format!(
            "Keeping the Local Vault folder spelling {}: no spelling of that folder that Windows opens passes the vault path checks",
            configured.display()
        ));
        return bootstrap;
    };
    if let Err(err) = rewrite_relocated_vault_paths_in_tx(conn, configured, &respelled, true) {
        report(format!(
            "Keeping the Local Vault folder spelling {}: its stored paths could not be changed to {}: {err}",
            configured.display(),
            respelled.display()
        ));
        return bootstrap;
    }
    /* Interrupted deletions are finished first: the resync re-creates the folder of every listed
    item and would take the place that a staged folder must return to. The recovery after the
    migration then finds nothing left to do */
    crate::storage::vault_trash::recover_vault_trash(&respelled, conn);
    if let Err(err) = resync_relocated_json_metadata(conn) {
        report(format!(
            "The JSON files of the Local Vault {} could not all be rewritten: {err}",
            respelled.display()
        ));
    }
    /* The rows carry the new spelling now, so the session uses it even when bootstrap.json cannot
    be saved, and the next start repeats the migration */
    BootstrapConfig::relocate_vault_root(app_config_dir, &respelled).unwrap_or_else(|err| {
        report(format!(
            "bootstrap.json could not be updated to the Local Vault folder spelling {}: {err}",
            respelled.display()
        ));
        BootstrapConfig {
            active_vault_dir: respelled,
            ..bootstrap
        }
    })
}

/// The index stores absolute paths. When a vault is copied back from a backup snapshot or moved
/// by hand (a new PC, another Windows account, another drive), every stored path still names the
/// old vault folder and every write below it is refused as outside the vault. When all project
/// rows lie below one `<other root>\projects` and every one of their folders exists below the
/// active vault, the rows are rebased onto the active vault exactly like a relocation does, and
/// the JSON files are rewritten. Anything less certain (mixed roots, a missing project folder)
/// changes nothing and is only reported, also in the startup diagnostic log; the startup goes on.
fn adopt_index_from_another_vault_root(
    app_config_dir: &Path,
    vault_dir: &Path,
    conn: &mut Connection,
) {
    let report = |details: String| {
        eprintln!("{details}");
        crate::instance_guard::append_startup_diagnostic_log(Some(app_config_dir), &details);
    };
    let folders: Vec<String> = match list_projects(conn, true) {
        Ok(projects) => projects.into_iter().map(|p| p.vault_folder_path).collect(),
        Err(err) => {
            report(format!(
                "The stored project folders could not be read to check the Local Vault root: {err}"
            ));
            return;
        }
    };
    let Some(foreign_root) = common_foreign_vault_root(vault_dir, &folders) else {
        return;
    };
    let missing: Vec<&String> = folders
        .iter()
        .filter(|folder| {
            !Path::new(&rebase_vault_path_string(&foreign_root, vault_dir, folder)).is_dir()
        })
        .collect();
    if !missing.is_empty() {
        report(format!(
            "The index stores the Local Vault folder {} while {} is active, but {} project folder(s) are missing there (first: {}). The stored paths were left unchanged.",
            foreign_root.display(),
            vault_dir.display(),
            missing.len(),
            missing[0]
        ));
        return;
    }
    if let Err(err) = rewrite_relocated_vault_paths_in_tx(conn, &foreign_root, vault_dir, false) {
        report(format!(
            "The stored paths of the Local Vault folder {} could not be changed to {}: {err}",
            foreign_root.display(),
            vault_dir.display()
        ));
        return;
    }
    report(format!(
        "The index stored the Local Vault folder {}; its paths now name the active Local Vault {}",
        foreign_root.display(),
        vault_dir.display()
    ));
    if let Err(err) = resync_relocated_json_metadata(conn) {
        report(format!(
            "The JSON files of the Local Vault {} could not all be rewritten: {err}",
            vault_dir.display()
        ));
    }
}

/// The vault folder that every stored project folder (`<root>\projects\<slug>`) lies in, when
/// they all share one and it is not `vault_dir`. Compared without case and without touching the
/// disk: the old folder usually no longer exists.
fn common_foreign_vault_root(vault_dir: &Path, folders: &[String]) -> Option<PathBuf> {
    let mut common: Option<PathBuf> = None;
    for folder in folders {
        let projects_dir = Path::new(folder).parent()?;
        let is_projects_dir = projects_dir
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("projects"));
        if !is_projects_dir {
            return None;
        }
        let root = projects_dir.parent()?.to_path_buf();
        match &common {
            None => common = Some(root),
            Some(known) if lexical_root_key(known) == lexical_root_key(&root) => {}
            Some(_) => return None,
        }
    }
    let root = common?;
    (lexical_root_key(&root) != lexical_root_key(vault_dir)).then_some(root)
}

fn lexical_root_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .chars()
        .map(simple_lowercase)
        .collect()
}

/// The spelling that Windows opens for the configured vault folder, when it passes the relocation
/// rules and still names the same folder. It is read below the folder, the way the index and
/// every vault item are opened (`folder_opened_below`).
fn windows_vault_spelling(configured: &Path) -> Option<PathBuf> {
    let respelled = lexical_vault_destination(&folder_opened_below(configured)?).ok()?;
    ensure_vault_destination_syntax(&respelled).ok()?;
    let same_folder = matches!(
        (normalize_windows_path(configured), normalize_windows_path(&respelled)),
        (Ok(configured_key), Ok(respelled_key)) if configured_key == respelled_key
    );
    same_folder.then_some(respelled)
}

/// The folder that Windows opens for the paths below `folder`. There GetFullPathNameW collapses
/// '.' and '..', drops the trailing dot of a name that ends in a single dot and keeps the dots of
/// a name ending in two or more as well as trailing spaces, while the last name of a path loses
/// all of its trailing dots and spaces.
/* std::path::absolute is stable since Rust 1.79; tauri 2.12 already requires Rust 1.90 */
#[allow(clippy::incompatible_msrv)]
fn folder_opened_below(folder: &Path) -> Option<PathBuf> {
    let opened_index_dir = std::path::absolute(folder.join("index")).ok()?;
    opened_index_dir.parent().map(Path::to_path_buf)
}

/// `folder_opened_below(folder)` when Windows opens another folder for `folder` itself, as for
/// `E:\Vault..` (the files lie in a literal `E:\Vault..`) or `E:\Vault .` (in `E:\Vault `), but
/// not for `E:\Vault.` or `E:\Vault\`. A `\\?\` or `\??\` path is opened as spelled either way,
/// and the folder guard resolves its literal names too.
#[allow(clippy::incompatible_msrv)]
pub(crate) fn folder_opened_below_if_different(folder: &Path) -> Option<PathBuf> {
    if savetheplan_sentinel::is_verbatim_spelling(folder) {
        return None;
    }
    let opened_below = folder_opened_below(folder)?;
    (std::path::absolute(folder).ok()? != opened_below).then_some(opened_below)
}

fn ensure_destination_vault_folder_is_empty(new_vault_dir: &Path) -> Result<(), AppError> {
    if !new_vault_dir.exists() {
        return Ok(());
    }
    if !new_vault_dir.is_dir() {
        return Err(AppError::Validation(
            "Local Vault destination must be a directory".to_string(),
        ));
    }
    if fs::read_dir(new_vault_dir)?.next().is_some() {
        return Err(AppError::Validation(
            "Selected Local Vault destination folder must be empty before relocation".to_string(),
        ));
    }
    Ok(())
}

fn is_strict_subpath_or_parent(key_a: &str, key_b: &str) -> bool {
    let a_prefix = format!(r"{key_a}\");
    let b_prefix = format!(r"{key_b}\");
    key_b.starts_with(&a_prefix) || key_a.starts_with(&b_prefix)
}

/// Refuses a relocation destination that is not absolute or that names '.' or '..', a ':' after
/// the drive letter, or a folder ending in a dot or a space. Windows rewrites such names while it
/// opens a path, and the vault path checks (the same rules as `path_safety`) refuse them below
/// the stored vault root, so every later delete in that vault would fail.
fn ensure_vault_destination_syntax(new_vault_dir: &Path) -> Result<(), AppError> {
    let refuse = |reason: &str| {
        Err(AppError::Validation(format!(
            "New Local Vault folder {} {reason}",
            new_vault_dir.display()
        )))
    };
    let Some(raw) = new_vault_dir.to_str() else {
        return refuse("is not a valid Unicode path");
    };
    if !new_vault_dir.is_absolute() {
        return refuse(r"must be a full path such as D:\SaveThePlan\Vault");
    }

    let unified = raw.replace('/', r"\");
    let body = unified
        .strip_prefix(r"\\?\UNC\")
        .or_else(|| unified.strip_prefix(r"\\?\"))
        .unwrap_or(&unified);
    let mut segments = body.split('\\').filter(|s| !s.is_empty()).peekable();
    if segments.peek().is_some_and(|first| {
        let bytes = first.as_bytes();
        bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
    }) {
        segments.next();
    }
    for segment in segments {
        if segment == "." || segment == ".." {
            return refuse("must not contain '.' or '..' folder names");
        }
        if segment.contains(':') {
            return refuse("must not contain ':' after the drive letter");
        }
        if segment.ends_with('.') || segment.ends_with(' ') {
            return refuse("must not contain a folder name that ends with a dot or a space");
        }
    }
    Ok(())
}

/// The relocation destination as the user chose it, only spelled with '\' (no '/', repeated or
/// trailing separators, or \\?\ prefix) and with an upper case drive letter. Unlike
/// fs::canonicalize it keeps a mapped or subst drive letter, a junction and 8.3 names as they
/// are, so bootstrap.json never names a different spelling than the user picked (a mapped drive
/// is not turned into its UNC share). Expects a path that passed `ensure_vault_destination_syntax`
/// and refuses drive or share roots and other prefixes such as \\?\Volume{...}.
fn lexical_vault_destination(new_vault_dir: &Path) -> Result<PathBuf, AppError> {
    use std::path::{Component, Prefix};
    let refuse = || {
        AppError::Validation(format!(
            r"New Local Vault folder {} must be a folder on a drive such as D:\SaveThePlan\Vault or on a network share such as \\server\share\Vault",
            new_vault_dir.display()
        ))
    };

    let mut components = new_vault_dir.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(refuse());
    };
    let mut spelled = match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            format!("{}:", char::from(letter).to_ascii_uppercase())
        }
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => format!(
            r"\\{}\{}",
            server.to_str().ok_or_else(refuse)?,
            share.to_str().ok_or_else(refuse)?
        ),
        _ => return Err(refuse()),
    };
    let mut named_folders = 0;
    for component in components {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => {
                let name = name.to_str().ok_or_else(refuse)?;
                /* Only a \\?\ path can carry a separator inside one name */
                if name.contains(['/', '\\']) {
                    return Err(refuse());
                }
                spelled.push('\\');
                spelled.push_str(name);
                named_folders += 1;
            }
            _ => return Err(refuse()),
        }
    }
    if named_folders == 0 {
        return Err(refuse());
    }
    Ok(PathBuf::from(spelled))
}

/// Guard over the app's `own` folders (app data, Local Vault) and the `others` (backup targets,
/// decoy workspaces). Each folder is resolved on its own, so a failure names it. A folder of
/// `others` whose whole drive or share is absent right now (unplugged, ejected, offline) is left
/// out: a candidate on that drive or share cannot be resolved and is refused, and a resolved
/// candidate lies on a present drive or share, so it cannot equal, lie inside or contain that
/// folder. (Storage that stays reachable under another name while its drive letter is missing,
/// through a subst or mapped drive or a folder mount point, is checked again by every backup
/// run and decoy refresh or removal.) Any other resolution failure, and every failure of an
/// `own` folder, still refuses; for a folder of `others` stored with a spelling the guard refuses,
/// the text points to that entry instead of the drive.
fn guard_for_protected_folders(
    own: Vec<PathBuf>,
    others: Vec<PathBuf>,
) -> Result<ForbiddenRootGuard, AppError> {
    let mut reachable = Vec::with_capacity(own.len() + others.len());
    let folders = own.into_iter().map(|folder| (folder, false));
    for (folder, skippable) in folders.chain(others.into_iter().map(|folder| (folder, true))) {
        /* normalize_windows_path reads a padded spelling trimmed, which may be another folder */
        if let Err(err) = savetheplan_sentinel::ensure_unpadded_path(&folder) {
            return Err(if skippable {
                stored_folder_spelling_refused(&folder, &err)
            } else {
                cannot_resolve_folder("protected folder", &folder, &err)
            });
        }
        match normalize_windows_path(&folder) {
            Ok(_) => reachable.push(folder),
            Err(_) if skippable && is_on_absent_drive_or_share(&folder) => {}
            Err(err) if skippable && err.is_refused_spelling() => {
                return Err(stored_folder_spelling_refused(&folder, &err))
            }
            Err(err) => return Err(cannot_resolve_folder("protected folder", &folder, &err)),
        }
    }
    ForbiddenRootGuard::new(&reachable)
        .map_err(|err| AppError::Validation(format!("Cannot resolve the protected folders: {err}")))
}

/// True when the drive or UNC share that `path` starts with does not exist at all right now, as
/// opposed to a missing folder on a present drive.
fn is_on_absent_drive_or_share(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    match prefix.kind() {
        Prefix::Disk(_) | Prefix::VerbatimDisk(_) | Prefix::UNC(..) | Prefix::VerbatimUNC(..) => {
            let mut root = prefix.as_os_str().to_os_string();
            root.push(r"\");
            !Path::new(&root).exists()
        }
        _ => false,
    }
}

/// Error for a stored backup target or decoy folder whose spelling the folder guard refuses (a
/// `\\?\` or `\??\` form without a drive or share or with a `.`, `..` or empty name, which an
/// earlier version accepted, or leading or trailing blanks from a hand edited entry). It is no
/// drive problem: the entry itself must be changed, deleted or removed from the list.
fn stored_folder_spelling_refused(
    folder: &Path,
    err: &savetheplan_sentinel::PathGuardError,
) -> AppError {
    AppError::Validation(format!(
        "A backup target or decoy AI agent workspace is stored with the folder path {}, which SaveThePlan no longer accepts ({err}). Change or delete that backup target in Multi Path Backups, or remove that decoy workspace under Workspace Lock and Privacy (for such a path only its list entry is removed), then try again.",
        folder.display()
    ))
}

/// Neutral error for a folder that cannot be resolved, such as one on an unplugged drive.
fn cannot_resolve_folder(
    what: &str,
    folder: &Path,
    err: &savetheplan_sentinel::PathGuardError,
) -> AppError {
    AppError::Validation(format!(
        "Cannot resolve {what} {}. Is the drive or share available? ({err})",
        folder.display()
    ))
}

fn copy_directory_tree_atomically(src_root: &Path, dst_root: &Path) -> Result<(), AppError> {
    if !src_root.exists() {
        return Ok(());
    }
    for entry_res in WalkDir::new(src_root).follow_links(false) {
        let entry = entry_res.map_err(|e| AppError::Storage(e.to_string()))?;
        let rel = entry
            .path()
            .strip_prefix(src_root)
            .map_err(|e| AppError::Storage(e.to_string()))?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target_path = dst_root.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target_path)?;
        } else if entry.file_type().is_file() {
            if entry.file_name().to_string_lossy().ends_with(".tmp") {
                continue;
            }
            copy_file_flushed_atomic(entry.path(), &target_path)?;
        }
    }
    Ok(())
}

/// Moves a stored vault path from `old_root` to `new_root`. A path below the old root is matched
/// component by component, ignoring case, so another letter case, forward slashes or a verbatim
/// `\\?\` prefix on either side are recognised, and its remaining components are rebuilt below
/// the new root with backslash separators. The old root itself keeps its previous handling (only
/// its exact spelling maps to the new root) and every other path is returned unchanged.
fn rebase_vault_path_string(old_root: &Path, new_root: &Path, stored_path: &str) -> String {
    let stored_buf = PathBuf::from(stored_path);
    if let Some(tail) = strip_root_ignoring_case(old_root, &stored_buf) {
        if tail.clone().next().is_some() {
            let mut rebased = new_root.to_path_buf();
            for component in tail {
                rebased.push(component);
            }
            return rebased.to_string_lossy().to_string();
        }
    }

    if let Ok(rel) = stored_buf.strip_prefix(old_root) {
        return new_root.join(rel).to_string_lossy().to_string();
    }
    stored_path.to_string()
}

/// Returns the components of `stored` that follow `root` when `stored` lies at or below `root`.
fn strip_root_ignoring_case<'a>(
    root: &Path,
    stored: &'a Path,
) -> Option<std::path::Components<'a>> {
    if root.as_os_str().is_empty() {
        return None;
    }
    let mut stored_components = stored.components();
    for root_component in root.components() {
        let stored_component = stored_components.next()?;
        if !path_components_eq_ignoring_case(root_component, stored_component) {
            return None;
        }
    }
    Some(stored_components)
}

/// Drive letters, UNC server and share names and plain names compare without regard to case, and
/// a verbatim prefix (`\\?\C:`, `\\?\UNC\server\share`) equals its plain form.
fn path_components_eq_ignoring_case(
    a: std::path::Component<'_>,
    b: std::path::Component<'_>,
) -> bool {
    use std::path::{Component, Prefix};
    match (a, b) {
        (Component::Prefix(a), Component::Prefix(b)) => match (a.kind(), b.kind()) {
            (
                Prefix::Disk(x) | Prefix::VerbatimDisk(x),
                Prefix::Disk(y) | Prefix::VerbatimDisk(y),
            ) => x.eq_ignore_ascii_case(&y),
            (
                Prefix::UNC(server_a, share_a) | Prefix::VerbatimUNC(server_a, share_a),
                Prefix::UNC(server_b, share_b) | Prefix::VerbatimUNC(server_b, share_b),
            ) => {
                path_names_eq_ignoring_case(server_a, server_b)
                    && path_names_eq_ignoring_case(share_a, share_b)
            }
            (Prefix::Verbatim(x), Prefix::Verbatim(y))
            | (Prefix::DeviceNS(x), Prefix::DeviceNS(y)) => path_names_eq_ignoring_case(x, y),
            _ => false,
        },
        (Component::Normal(a), Component::Normal(b)) => path_names_eq_ignoring_case(a, b),
        (a, b) => a == b,
    }
}

/// Equal when every character matches under simple Unicode lowercase mapping (which includes
/// ASCII). Works char by char and never slices, so no name can make it panic; names that are not
/// valid Unicode fall back to an ASCII case-insensitive comparison.
fn path_names_eq_ignoring_case(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    match (a.to_str(), b.to_str()) {
        (Some(a), Some(b)) => a
            .chars()
            .map(simple_lowercase)
            .eq(b.chars().map(simple_lowercase)),
        _ => a.eq_ignore_ascii_case(b),
    }
}

/// Simple one-to-one lowercase mapping: `char::to_lowercase` only expands 'İ' (U+0130), whose
/// simple mapping is the first char of that expansion ('i').
fn simple_lowercase(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn rewrite_relocated_vault_paths_in_tx(
    conn: &mut Connection,
    old_root: &Path,
    new_root: &Path,
    same_folder: bool,
) -> Result<(), AppError> {
    /* Project, category and task rows are rewritten as JSON by the resync, so on a relocation a
    row whose rebased path does not land strictly inside <new vault>\projects keeps its stored
    path and is skipped there; entries and attachments are never written by the resync, and every
    later write or deletion checks their paths on its own. When both roots name the same folder
    (`same_folder`, a new spelling of the vault folder) nothing moves on disk and every row below
    the old root is rebased: no later relocation could match a row left with the old spelling,
    and the resync and every write check containment themselves */
    let rebase_inside_new_vault = |stored: &str| -> Option<String> {
        let rebased = rebase_vault_path_string(old_root, new_root, stored);
        (same_folder
            || crate::storage::path_safety::ensure_inside_vault_projects(
                new_root,
                Path::new(&rebased),
            )
            .is_ok())
        .then_some(rebased)
    };
    let tx = conn.transaction()?;

    let project_rows: Vec<(String, String, Option<String>)> = {
        let mut stmt = tx.prepare("SELECT id, vault_folder_path, icon_image_path FROM projects")?;
        let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item?);
        }
        out
    };
    for (id, folder, icon_opt) in project_rows {
        let Some(new_folder) = rebase_inside_new_vault(&folder) else {
            continue;
        };
        let new_icon = icon_opt.map(|ic| rebase_vault_path_string(old_root, new_root, &ic));
        tx.execute(
            "UPDATE projects SET vault_folder_path = ?1, icon_image_path = ?2 WHERE id = ?3",
            params![new_folder, new_icon, id],
        )?;
    }

    let category_rows: Vec<(String, String)> = {
        let mut stmt = tx.prepare("SELECT id, vault_folder_path FROM categories")?;
        let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item?);
        }
        out
    };
    for (id, folder) in category_rows {
        let Some(new_folder) = rebase_inside_new_vault(&folder) else {
            continue;
        };
        tx.execute(
            "UPDATE categories SET vault_folder_path = ?1 WHERE id = ?2",
            params![new_folder, id],
        )?;
    }

    let entry_rows: Vec<(String, String)> = {
        let mut stmt = tx.prepare("SELECT id, vault_file_path FROM entries")?;
        let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item?);
        }
        out
    };
    for (id, file_path) in entry_rows {
        let new_file = rebase_vault_path_string(old_root, new_root, &file_path);
        tx.execute(
            "UPDATE entries SET vault_file_path = ?1 WHERE id = ?2",
            params![new_file, id],
        )?;
    }

    let att_rows: Vec<(String, String)> = {
        let mut stmt = tx.prepare("SELECT id, stored_vault_path FROM entry_attachments")?;
        let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item?);
        }
        out
    };
    for (id, stored_path) in att_rows {
        let new_stored = rebase_vault_path_string(old_root, new_root, &stored_path);
        tx.execute(
            "UPDATE entry_attachments SET stored_vault_path = ?1 WHERE id = ?2",
            params![new_stored, id],
        )?;
    }

    let task_rows: Vec<(String, String)> = {
        let mut stmt = tx.prepare("SELECT id, vault_file_path FROM kanban_tasks")?;
        let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut out = Vec::new();
        for item in mapped {
            out.push(item?);
        }
        out
    };
    for (id, file_path) in task_rows {
        let Some(new_file) = rebase_inside_new_vault(&file_path) else {
            continue;
        };
        tx.execute(
            "UPDATE kanban_tasks SET vault_file_path = ?1 WHERE id = ?2",
            params![new_file, id],
        )?;
    }

    tx.commit()?;
    Ok(())
}

fn resync_relocated_json_metadata(conn: &Connection) -> Result<(), AppError> {
    /* `conn` is the index inside the new vault: rows outside <new vault>\projects, which a
    relocation leaves unchanged, are skipped instead of written at their stored path */
    let vault_root = crate::storage::path_safety::vault_root_of_index(conn)?;
    let is_inside = |stored: &str| {
        crate::storage::path_safety::ensure_inside_vault_projects(&vault_root, Path::new(stored))
            .is_ok()
    };
    let projects = list_projects(conn, true)?;
    for proj in &projects {
        let project_dir = Path::new(&proj.vault_folder_path);
        if is_inside(&proj.vault_folder_path) {
            sync_project_to_vault(&vault_root, proj)?;
            let groups = list_category_groups_for_project(conn, &proj.id)?;
            sync_category_groups_to_vault(&vault_root, project_dir, &groups)?;
            let cols = list_kanban_columns(conn, &proj.id)?;
            sync_kanban_columns_to_vault(&vault_root, project_dir, &cols)?;
        }
        let cats = list_categories_for_project(conn, &proj.id, true)?;
        for cat in cats.iter().filter(|cat| is_inside(&cat.vault_folder_path)) {
            sync_category_to_vault(&vault_root, cat)?;
        }
        let tasks = list_kanban_tasks(conn, &proj.id, None)?;
        for task in tasks.iter().filter(|task| is_inside(&task.vault_file_path)) {
            sync_kanban_task_to_vault(&vault_root, task)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod startup_vault_check_tests {
    use super::AppState;
    use crate::error::AppError;
    use crate::storage::bootstrap_config::BootstrapConfig;
    use crate::storage::vault_trash::vault_trash_dir;
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use uuid::Uuid;

    fn new_sandbox(tag: &str) -> PathBuf {
        env::temp_dir().join(format!("stp_vroot_{tag}_{}", Uuid::new_v4().simple()))
    }

    fn write_bootstrap(app_config: &Path, vault_dir: &Path) {
        BootstrapConfig {
            schema_version: 1,
            active_vault_dir: vault_dir.to_path_buf(),
            updated_at_ms: 0,
        }
        .save_atomically(app_config)
        .unwrap();
    }

    fn vault_layout(dir: &Path) -> [bool; 3] {
        ["projects", "attachments", "index"].map(|name| dir.join(name).exists())
    }

    /* A tampered bootstrap.json fails the startup and leaves the folder it names as it was */
    fn assert_startup_refuses(app_config: &Path, vault_dir: &Path) {
        write_bootstrap(app_config, vault_dir);
        let layout_before = vault_layout(vault_dir);
        match AppState::initialize_with_config_dir(app_config.to_path_buf(), false) {
            Err(AppError::Validation(msg)) => {
                assert!(msg.contains("bootstrap.json"), "{msg}");
                assert!(msg.contains(&vault_dir.display().to_string()), "{msg}");
            }
            Err(other) => panic!("expected a refusal of {}, got {other}", vault_dir.display()),
            Ok(_) => panic!("the tampered vault {} was accepted", vault_dir.display()),
        }
        assert_eq!(
            vault_layout(vault_dir),
            layout_before,
            "{}",
            vault_dir.display()
        );
    }

    #[test]
    fn refuses_tampered_vault_folders_before_creating_anything() {
        let sandbox = new_sandbox("bad");
        let profile = sandbox.join("Profile");
        let app_config = profile.join("AppData").join("SaveThePlan");
        /* A committed leftover that the startup recovery would purge, had it run */
        let leftover = vault_trash_dir(&profile).join(format!("{}_old", "0f".repeat(16)));
        fs::create_dir_all(&leftover).unwrap();
        let relative = PathBuf::from(format!("stp_rel_{}", Uuid::new_v4().simple()));

        let drive_root = sandbox.ancestors().last().unwrap().to_path_buf();
        assert_startup_refuses(&app_config, &drive_root);
        assert_startup_refuses(&app_config, &profile);
        assert_startup_refuses(&app_config, &app_config);
        assert_startup_refuses(&app_config, &app_config.join("vault_copy"));
        assert_startup_refuses(&app_config, &relative);

        assert!(leftover.is_dir());
        assert!(!relative.exists());
        assert!(!app_config.join("vault").exists());
        assert!(!app_config.join("vault_copy").exists());

        let _ = fs::remove_dir_all(&sandbox);
    }

    /* The folder guard reads a padded spelling trimmed, while the vault files would be opened
    below the spelling as stored, where Windows keeps a trailing blank in the folder name */
    #[test]
    fn refuses_a_vault_folder_with_leading_or_trailing_blanks() {
        let sandbox = new_sandbox("pad");
        let app_config = sandbox.join("AppConfig");
        let vault = sandbox.join("Vault");
        fs::create_dir_all(&vault).unwrap();

        for padded in [
            format!("{} ", vault.display()),
            format!("{}\u{a0}", vault.display()),
            format!(" {}", vault.display()),
        ] {
            assert_startup_refuses(&app_config, Path::new(&padded));
        }
        assert_eq!(vault_layout(&vault), [false; 3]);

        let _ = fs::remove_dir_all(&sandbox);
    }

    /* An earlier version used a stored spelling with a trailing blank as it was, and Windows keeps
    that blank in a folder name that another name follows, so the vault lies in that very folder.
    The refusal names the spelling that opens it for every check instead of the default vault */
    #[test]
    fn points_a_padded_folder_that_holds_the_vault_to_its_backslash_spelling() {
        let sandbox = new_sandbox("padin");
        let app_config = sandbox.join("AppConfig");
        for blank in ["\u{a0}", " "] {
            let padded = format!("{}{blank}", sandbox.join("Vault").display());
            let with_backslash = PathBuf::from(format!(r"{padded}\"));
            write_bootstrap(&app_config, &with_backslash);
            drop(AppState::initialize_with_config_dir(app_config.clone(), false).unwrap());
            assert!(
                with_backslash
                    .join("index")
                    .join("savetheplan.db")
                    .is_file(),
                "{padded:?}"
            );

            write_bootstrap(&app_config, Path::new(&padded));
            match AppState::initialize_with_config_dir(app_config.clone(), false) {
                Err(AppError::Validation(msg)) => {
                    assert!(msg.contains(&padded), "{msg}");
                    assert!(
                        msg.contains("only when its path ends with a backslash"),
                        "{msg}"
                    );
                    assert!(!msg.contains("delete bootstrap.json"), "{msg}");
                }
                Err(other) => panic!("expected a refusal of {padded:?}, got {other}"),
                Ok(_) => panic!("the padded vault {padded:?} was accepted"),
            }
            assert!(!sandbox.join("Vault").exists(), "{padded:?}");

            /* The spelling the refusal points to opens the same vault again */
            write_bootstrap(&app_config, &with_backslash);
            drop(AppState::initialize_with_config_dir(app_config.clone(), false).unwrap());
        }

        /* A padded spelling without a vault below it keeps the general refusal */
        let empty = format!("{}\u{a0}", sandbox.join("Empty").display());
        assert_startup_refuses(&app_config, Path::new(&empty));

        let _ = fs::remove_dir_all(&sandbox);
    }

    /* Nothing can tell whether a padded spelling on a drive that is not connected names the
    folder that holds the vault, so the startup asks for the drive and does not suggest deleting
    bootstrap.json */
    #[test]
    fn asks_for_the_drive_of_a_padded_vault_folder_that_is_not_connected() {
        let Some(letter) = super::relocation_path_tests::absent_drive_letter() else {
            eprintln!("Skipping the check because every drive letter is in use");
            return;
        };
        let sandbox = new_sandbox("padoff");
        let app_config = sandbox.join("AppConfig");
        for padded in [
            format!("{letter}:\\Vault\u{a0}"),
            format!("{letter}:\\Vault "),
        ] {
            write_bootstrap(&app_config, Path::new(&padded));
            match AppState::initialize_with_config_dir(app_config.clone(), false) {
                Err(AppError::Storage(msg)) => {
                    assert!(msg.contains(&padded), "{msg}");
                    assert!(msg.contains("cannot be reached"), "{msg}");
                    assert!(!msg.contains("delete bootstrap.json"), "{msg}");
                }
                Err(other) => panic!("expected a storage error for {padded:?}, got {other}"),
                Ok(_) => panic!("the vault {padded:?} on a missing drive was accepted"),
            }
        }

        let _ = fs::remove_dir_all(&sandbox);
    }

    /* The folder guard resolves the vault folder itself, where Windows drops the trailing dots
    and spaces of the last name, while the vault files are opened below it, where they stay */
    #[test]
    fn refuses_a_vault_folder_whose_files_windows_opens_in_another_folder() {
        let sandbox = new_sandbox("dots");
        let app_config = sandbox.join("AppConfig");
        for odd in ["Vault..", "Vault .", "Vault. ."] {
            assert_startup_refuses(&app_config, &sandbox.join(odd));
        }
        assert!(!sandbox.join("Vault").exists());

        /* A single trailing dot names the same folder both ways, and the migration drops it */
        write_bootstrap(&app_config, &sandbox.join("Vault."));
        drop(AppState::initialize_with_config_dir(app_config.clone(), false).unwrap());
        assert!(sandbox
            .join("Vault")
            .join("index")
            .join("savetheplan.db")
            .is_file());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn accepts_the_default_vault_a_sibling_vault_and_a_relocated_vault() {
        let sandbox = new_sandbox("ok");
        let app_config = sandbox.join("AppConfig");

        /* A first start configures the default vault, which is only created after the check */
        let fresh = BootstrapConfig::load_or_write_default(&app_config).unwrap();
        assert_eq!(fresh.active_vault_dir, app_config.join("vault"));
        assert!(BootstrapConfig::bootstrap_file_path(&app_config).is_file());
        assert!(!fresh.active_vault_dir.exists());

        /* Another letter case still names the default vault */
        write_bootstrap(&app_config, &app_config.join("VAULT"));
        drop(AppState::initialize_with_config_dir(app_config.clone(), false).unwrap());
        assert!(app_config
            .join("vault")
            .join("index")
            .join("savetheplan.db")
            .is_file());

        let sibling = sandbox.join("SiblingVault");
        write_bootstrap(&app_config, &sibling);
        let state = AppState::initialize_with_config_dir(app_config.clone(), false).unwrap();
        assert_eq!(
            PathBuf::from(state.get_vault_status().active_vault_dir),
            sibling
        );
        assert_eq!(vault_layout(&sibling), [true; 3]);

        /* Relocation refuses the same roots and overlaps, so the relocated vault opens again */
        let relocated = sandbox.join("RelocatedVault");
        state.relocate_vault_root(&relocated).unwrap();
        drop(state);
        drop(AppState::initialize_with_config_dir(app_config.clone(), false).unwrap());
        assert!(relocated.join("index").join("savetheplan.db").is_file());

        let _ = fs::remove_dir_all(&sandbox);
    }

    /* Text checks only: a folder that cannot be resolved needs no ACL setup here */
    #[test]
    fn only_folder_rule_refusals_point_at_bootstrap_json() {
        use super::configured_vault_refusal;
        use savetheplan_sentinel::PathGuardError;

        let app_config = Path::new(r"C:\Users\Mia\AppData\Local\SaveThePlan");
        let vault = Path::new(r"\\nas\data\Vault");
        let denied = PathGuardError::IoResolutionFailed("Access is denied. (os error 5)".into());
        match configured_vault_refusal(app_config, vault, &denied) {
            AppError::Storage(msg) => {
                assert!(
                    msg.starts_with(r"The Local Vault folder \\nas\data\Vault"),
                    "{msg}"
                );
                assert!(msg.contains(r"SaveThePlan\bootstrap.json"), "{msg}");
                assert!(msg.contains("(Access is denied. (os error 5))"), "{msg}");
                assert!(!msg.contains("delete"), "{msg}");
                assert!(!msg.contains("refuses"), "{msg}");
            }
            other => panic!("expected a storage error, got {other:?}"),
        }

        for policy in [
            PathGuardError::EmptyOrInvalidPath,
            PathGuardError::ParentTraversalForbidden,
            PathGuardError::ShallowRootForbidden,
            PathGuardError::ExactProtectedMatch,
            PathGuardError::InsideProtectedDirectory,
            PathGuardError::ContainsProtectedDirectory,
        ] {
            match configured_vault_refusal(app_config, vault, &policy) {
                AppError::Validation(msg) => {
                    assert!(msg.contains(&format!("refuses to use: {policy}")), "{msg}");
                    assert!(msg.contains("delete bootstrap.json"), "{msg}");
                }
                other => panic!("expected a validation error, got {other:?}"),
            }
        }
    }
}

#[cfg(test)]
mod legacy_vault_spelling_tests {
    use super::{lexical_vault_destination, AppState};
    use crate::db::categories_repo::create_category;
    use crate::db::entries_repo::create_entry;
    use crate::db::kanban_repo::{create_kanban_task, list_kanban_columns};
    use crate::db::projects_repo::{
        create_project, delete_project, get_project_by_id, update_project_overview,
    };
    use crate::domain::models::{
        NewCategoryInput, NewEntryInput, NewKanbanTaskInput, NewProjectInput,
    };
    use crate::storage::bootstrap_config::BootstrapConfig;
    use crate::storage::vault_layout::project_metadata_path;
    use rusqlite::{params, Connection};
    use std::fs;
    use std::path::{Path, PathBuf};

    /* The stored paths that relocation rebases; the original version spelled each of them from
    the vault folder as typed */
    const PATH_COLUMNS: [(&str, &str); 6] = [
        ("projects", "vault_folder_path"),
        ("projects", "icon_image_path"),
        ("categories", "vault_folder_path"),
        ("entries", "vault_file_path"),
        ("entry_attachments", "stored_vault_path"),
        ("kanban_tasks", "vault_file_path"),
    ];

    /* (table.column, row id, stored path) */
    type StoredPath = (String, String, String);

    fn short_sandbox(tag: &str) -> PathBuf {
        let id = uuid::Uuid::new_v4().simple().to_string();
        std::env::temp_dir().join(format!("stp_{tag}_{}", &id[..12]))
    }

    fn write_bootstrap(config: &Path, vault_dir: &Path) {
        BootstrapConfig {
            schema_version: 1,
            active_vault_dir: vault_dir.to_path_buf(),
            updated_at_ms: 0,
        }
        .save_atomically(config)
        .unwrap();
    }

    fn saved_vault_dir(config: &Path) -> PathBuf {
        let raw = fs::read_to_string(BootstrapConfig::bootstrap_file_path(config)).unwrap();
        serde_json::from_str::<BootstrapConfig>(&raw)
            .unwrap()
            .active_vault_dir
    }

    fn stored_paths(conn: &Connection) -> Vec<StoredPath> {
        let mut out = Vec::new();
        for (table, column) in PATH_COLUMNS {
            let sql =
                format!("SELECT id, {column} FROM {table} WHERE {column} IS NOT NULL ORDER BY id");
            let mut stmt = conn.prepare(&sql).unwrap();
            let rows = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .unwrap();
            for row in rows {
                let (id, path): (String, String) = row.unwrap();
                out.push((format!("{table}.{column}"), id, path));
            }
        }
        out
    }

    /* The same rows with `to` instead of the vault folder `from` in front of every path */
    fn respelled(paths: &[StoredPath], from: &Path, to: &Path) -> Vec<StoredPath> {
        let (from, to) = (from.to_str().unwrap(), to.to_str().unwrap());
        paths
            .iter()
            .map(|(column, id, path)| {
                let rest = path
                    .strip_prefix(from)
                    .unwrap_or_else(|| panic!("{path} is not in {from}"));
                (column.clone(), id.clone(), format!("{to}{rest}"))
            })
            .collect()
    }

    fn store_paths(conn: &Connection, paths: &[StoredPath]) {
        for (column, id, path) in paths {
            let (table, column) = column.split_once('.').unwrap();
            let sql = format!("UPDATE {table} SET {column} = ?1 WHERE id = ?2");
            conn.execute(&sql, params![path, id]).unwrap();
        }
    }

    fn new_entry(project_id: &str, category_id: &str, attachments: Vec<String>) -> NewEntryInput {
        NewEntryInput {
            project_id: project_id.to_string(),
            category_id: category_id.to_string(),
            context_id: None,
            entry_type_id: None,
            body_markdown: "Written in the Local Vault".to_string(),
            attachment_source_paths: attachments,
        }
    }

    /* A project with an icon, a channel with an entry and an attachment, and a Kanban task;
    returns the project and channel ids */
    fn seed_workspace(state: &AppState, sources: &Path) -> (String, String) {
        fs::create_dir_all(sources).unwrap();
        let icon = sources.join("icon.png");
        let attachment = sources.join("notes.txt");
        fs::write(&icon, b"icon").unwrap();
        fs::write(&attachment, b"attachment").unwrap();

        let mut session = state.lock_session();
        let vault = session.bootstrap.active_vault_dir.clone();
        let project_input = NewProjectInput {
            name: "Legacy".to_string(),
            icon_image_source_path: Some(icon.to_string_lossy().into_owned()),
            ..Default::default()
        };
        let project = create_project(&mut session.db, &vault, &project_input).unwrap();
        let category_input = NewCategoryInput {
            project_id: project.id.clone(),
            name: "Notes".to_string(),
            ..Default::default()
        };
        let category = create_category(&mut session.db, &category_input).unwrap();
        let attachments = vec![attachment.to_string_lossy().into_owned()];
        let entry_input = new_entry(&project.id, &category.id, attachments);
        create_entry(&mut session.db, &entry_input).unwrap();
        let columns = list_kanban_columns(&session.db, &project.id).unwrap();
        let task_input = NewKanbanTaskInput {
            project_id: project.id.clone(),
            column_id: Some(columns[0].id.clone()),
            category_id: None,
            source_entry_id: None,
            context_id: None,
            title: "Check the upgrade".to_string(),
            description: None,
            status: None,
            priority: None,
        };
        create_kanban_task(&mut session.db, &task_input).unwrap();
        (project.id, category.id)
    }

    #[test]
    fn respells_only_names_that_windows_rewrites() {
        use super::windows_vault_spelling;

        let sandbox = short_sandbox("lw");
        let real = sandbox.join("Vault");
        fs::create_dir_all(&real).unwrap();
        let expected = lexical_vault_destination(&real).unwrap();
        for typed in [
            sandbox.join("Vault."),
            sandbox.join("x").join("..").join("Vault"),
            sandbox.join(".").join("Vault"),
        ] {
            let respelled = windows_vault_spelling(&typed);
            assert_eq!(respelled.as_deref(), Some(expected.as_path()), "{typed:?}");
        }
        /* Below the vault folder, where its files are opened, Windows keeps a trailing space and
        the dots of a name ending in two or more, so these name other folders; verbatim paths stay
        as they are */
        let verbatim = PathBuf::from(format!(r"\\?\{}", sandbox.join("Vault.").display()));
        for kept in [
            sandbox.join("Odd ").join("Vault"),
            sandbox.join("Vault "),
            sandbox.join("Vault..."),
            verbatim,
        ] {
            assert_eq!(windows_vault_spelling(&kept), None, "{kept:?}");
        }

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn migrates_vault_spellings_that_windows_rewrites() {
        for (tag, typed) in [("lt", &["Vault."][..]), ("lp", &["x", "..", "Vault"][..])] {
            let sandbox = short_sandbox(tag);
            let config = sandbox.join("cfg");
            let real = sandbox.join("Vault");
            let legacy = typed
                .iter()
                .fold(sandbox.clone(), |dir, name| dir.join(name));
            let expected = lexical_vault_destination(&real).unwrap();

            /* The vault as the original version left it: Windows created <sandbox>\Vault, while
            bootstrap.json and every stored path kept the typed spelling */
            write_bootstrap(&config, &real);
            let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
            let (project_id, category_id) = seed_workspace(&state, &sandbox.join("in"));
            let clean = stored_paths(&state.lock_session().db);
            for (table, column) in PATH_COLUMNS {
                let name = format!("{table}.{column}");
                assert!(clean.iter().any(|(seeded, _, _)| *seeded == name), "{name}");
            }
            {
                let mut session = state.lock_session();
                let project = get_project_by_id(&session.db, &project_id).unwrap();
                /* Removed, so that only the startup can write it again */
                fs::remove_file(project_metadata_path(Path::new(&project.vault_folder_path)))
                    .unwrap();
                store_paths(&session.db, &respelled(&clean, &real, &legacy));
                /* Every write refuses such rows */
                assert!(update_project_overview(&mut session.db, &project_id, "# x\n").is_err());
            }
            drop(state);
            write_bootstrap(&config, &legacy);

            let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
            assert_eq!(
                saved_vault_dir(&config).to_str(),
                expected.to_str(),
                "{tag}"
            );
            assert_eq!(
                state.get_vault_status().active_vault_dir,
                expected.to_string_lossy()
            );
            {
                let mut session = state.lock_session();
                assert_eq!(
                    stored_paths(&session.db),
                    respelled(&clean, &real, &expected)
                );
                let project = get_project_by_id(&session.db, &project_id).unwrap();
                let metadata = project_metadata_path(Path::new(&project.vault_folder_path));
                let json: serde_json::Value =
                    serde_json::from_str(&fs::read_to_string(metadata).unwrap()).unwrap();
                assert_eq!(json["vaultFolderPath"], project.vault_folder_path.as_str());

                /* Writes work again: a new project is built from the bootstrap.json spelling,
                edits check the stored rows, and a deletion goes through the vault trash */
                let vault = session.bootstrap.active_vault_dir.clone();
                let fresh_input = NewProjectInput {
                    name: "Fresh".to_string(),
                    ..Default::default()
                };
                let fresh = create_project(&mut session.db, &vault, &fresh_input).unwrap();
                update_project_overview(&mut session.db, &project_id, "# Edited\n").unwrap();
                let entry_input = new_entry(&project_id, &category_id, Vec::new());
                create_entry(&mut session.db, &entry_input).unwrap();
                delete_project(&mut session.db, &vault, &fresh.id).unwrap();
                assert!(!Path::new(&fresh.vault_folder_path).exists());
            }

            /* A crash before bootstrap.json was saved: the next start repeats the migration,
            which changes no row */
            let before_restart = stored_paths(&state.lock_session().db);
            drop(state);
            write_bootstrap(&config, &legacy);
            let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
            assert_eq!(
                saved_vault_dir(&config).to_str(),
                expected.to_str(),
                "{tag}"
            );
            assert_eq!(stored_paths(&state.lock_session().db), before_restart);

            /* A later relocation rebases every row */
            let moved = sandbox.join("Moved");
            state.relocate_vault_root(&moved).unwrap();
            for (column, _, path) in stored_paths(&state.lock_session().db) {
                assert!(Path::new(&path).starts_with(&moved), "{column}: {path}");
                assert!(Path::new(&path).exists(), "{column}: {path}");
            }

            drop(state);
            let _ = fs::remove_dir_all(&sandbox);
        }
    }

    /* Rows whose folder the vault checks refuse at the migrating start, here a project folder
    that is a junction, get the new spelling too: no later relocation could match the old one */
    #[cfg(windows)]
    #[test]
    fn migrates_the_rows_of_a_project_folder_that_is_a_junction() {
        use std::process::Command;

        /* A scanner may still hold a file that was just written */
        fn move_folder(from: &Path, to: &Path) {
            let mut attempts = 0;
            while let Err(err) = fs::rename(from, to) {
                attempts += 1;
                assert!(attempts < 50, "{}: {err}", from.display());
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }

        let sandbox = short_sandbox("lj");
        let config = sandbox.join("cfg");
        let real = sandbox.join("Vault");
        let legacy = sandbox.join("Vault.");
        let expected = lexical_vault_destination(&real).unwrap();

        write_bootstrap(&config, &real);
        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        let (project_id, category_id) = seed_workspace(&state, &sandbox.join("in"));
        let (clean, project_dir) = {
            let session = state.lock_session();
            let project = get_project_by_id(&session.db, &project_id).unwrap();
            let clean = stored_paths(&session.db);
            store_paths(&session.db, &respelled(&clean, &real, &legacy));
            (clean, PathBuf::from(project.vault_folder_path))
        };
        drop(state);
        write_bootstrap(&config, &legacy);

        /* The project's content moves out of the vault and a junction to it takes its place */
        let target = sandbox.join("target");
        move_folder(&project_dir, &target);
        let linked = Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(project_dir.as_os_str())
            .arg(target.as_os_str())
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        if !linked {
            eprintln!("Skipping the junction migration check because mklink /J is unavailable");
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }

        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        assert_eq!(saved_vault_dir(&config).to_str(), expected.to_str());
        assert_eq!(
            stored_paths(&state.lock_session().db),
            respelled(&clean, &real, &expected)
        );
        {
            let mut session = state.lock_session();
            /* Refused like a junction in any vault, and accepted once a plain folder replaces it */
            assert!(update_project_overview(&mut session.db, &project_id, "# x\n").is_err());
            fs::remove_dir(&project_dir).unwrap();
            move_folder(&target, &project_dir);
            update_project_overview(&mut session.db, &project_id, "# Plain\n").unwrap();
            let entry_input = new_entry(&project_id, &category_id, Vec::new());
            create_entry(&mut session.db, &entry_input).unwrap();
        }

        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn restores_an_interrupted_deletion_before_the_json_files_are_rewritten() {
        use crate::storage::vault_trash::stage_removal;

        let sandbox = short_sandbox("lr");
        let config = sandbox.join("cfg");
        let real = sandbox.join("Vault");
        write_bootstrap(&config, &real);
        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        let (project_id, _) = seed_workspace(&state, &sandbox.join("in"));
        let project_dir = {
            let session = state.lock_session();
            let project = get_project_by_id(&session.db, &project_id).unwrap();
            PathBuf::from(project.vault_folder_path)
        };
        /* Only the original folder holds this file */
        let keepsake = project_dir.join("attachments").join("keepsake.txt");
        fs::write(&keepsake, b"original").unwrap();
        /* A deletion that a crash interrupted after the folder was staged: the row still names it */
        let staged = stage_removal(&real, &project_dir)
            .unwrap()
            .expect("folder staged");
        let staged_path = staged.staged_path().to_path_buf();
        drop(staged);
        assert!(!project_dir.exists());
        drop(state);
        /* That session ran on the migrated rows while bootstrap.json kept the typed spelling, so
        this start repeats the migration, whose JSON rewrite would re-create the project folder */
        write_bootstrap(&config, &sandbox.join("Vault."));

        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        assert_eq!(fs::read(&keepsake).unwrap(), b"original");
        assert!(!staged_path.exists());
        assert!(project_metadata_path(&project_dir).is_file());
        assert_eq!(
            saved_vault_dir(&config).to_str(),
            lexical_vault_destination(&real).unwrap().to_str()
        );

        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn keeps_a_vault_spelling_that_windows_opens_as_it_is() {
        let sandbox = short_sandbox("lk");
        let config = sandbox.join("cfg");
        /* A folder name that really ends in a space: only a verbatim path creates one, and
        Windows keeps such a name when another one follows it */
        fs::create_dir_all(&sandbox).unwrap();
        fs::create_dir(format!(r"\\?\{}", sandbox.join("Odd ").display())).unwrap();
        let odd = sandbox.join("Odd ").join("Vault");
        write_bootstrap(&config, &odd);
        let bootstrap_file = BootstrapConfig::bootstrap_file_path(&config);
        let saved = fs::read(&bootstrap_file).unwrap();

        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        let project_dir = odd.join("projects").join("odd");
        state
            .lock_session()
            .db
            .execute(
                "INSERT INTO projects (id, name, slug, initials, vault_folder_path, created_at, updated_at)
                 VALUES ('proj_odd', 'Odd', 'odd', 'OD', ?1, 0, 0)",
                params![project_dir.to_str().unwrap()],
            )
            .unwrap();
        drop(state);

        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        assert_eq!(
            PathBuf::from(state.get_vault_status().active_vault_dir),
            odd
        );
        assert_eq!(fs::read(&bootstrap_file).unwrap(), saved);
        let row = (
            "projects.vault_folder_path".to_string(),
            "proj_odd".to_string(),
            project_dir.to_string_lossy().into_owned(),
        );
        assert_eq!(stored_paths(&state.lock_session().db), vec![row]);
        assert!(odd.join("index").join("savetheplan.db").is_file());
        /* Nothing was created under the name without the space */
        assert!(!sandbox.join("Odd").exists());
        /* Release builds have no console, so the report also lands in the diagnostic log */
        let log = fs::read_to_string(config.join("startup_error.log")).unwrap();
        assert!(
            log.contains("Keeping the Local Vault folder spelling"),
            "{log}"
        );

        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    fn copy_tree(from: &Path, to: &Path) {
        for entry in walkdir::WalkDir::new(from) {
            let entry = entry.unwrap();
            let target = to.join(entry.path().strip_prefix(from).unwrap());
            if entry.file_type().is_dir() {
                fs::create_dir_all(&target).unwrap();
            } else {
                fs::copy(entry.path(), &target).unwrap();
            }
        }
    }

    #[test]
    fn adopts_an_index_copied_back_into_another_vault_folder() {
        let sandbox = short_sandbox("ad");
        let config = sandbox.join("cfg");
        let old_vault = sandbox.join("OldVault");
        write_bootstrap(&config, &old_vault);
        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        let (project_id, _) = seed_workspace(&state, &sandbox.join("in"));
        let seeded = stored_paths(&state.lock_session().db);
        state.shutdown_cleanly();
        drop(state);

        /* A manual restore: the whole vault folder copied to a new place, the old one gone */
        let new_vault = sandbox.join("NewVault");
        copy_tree(&old_vault, &new_vault);
        fs::remove_dir_all(&old_vault).unwrap();
        write_bootstrap(&config, &new_vault);

        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        let adopted = stored_paths(&state.lock_session().db);
        assert_eq!(adopted.len(), seeded.len());
        let new_prefix = new_vault.to_string_lossy().to_lowercase();
        for (column, id, path) in &adopted {
            assert!(path.to_lowercase().starts_with(&new_prefix), "{column} {id} {path}");
        }
        /* Writes below the adopted paths work again */
        update_project_overview(&mut state.lock_session().db, &project_id, "# Restored").unwrap();
        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn keeps_stored_paths_when_project_folders_are_missing_in_the_active_vault() {
        let sandbox = short_sandbox("am");
        let config = sandbox.join("cfg");
        let old_vault = sandbox.join("OldVault");
        write_bootstrap(&config, &old_vault);
        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        seed_workspace(&state, &sandbox.join("in"));
        let seeded = stored_paths(&state.lock_session().db);
        state.shutdown_cleanly();
        drop(state);

        /* Only the index was copied: the project folders are not in the new vault */
        let new_vault = sandbox.join("NewVault");
        copy_tree(&old_vault.join("index"), &new_vault.join("index"));
        write_bootstrap(&config, &new_vault);

        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        assert_eq!(stored_paths(&state.lock_session().db), seeded);
        drop(state);
        assert!(config.join("startup_error.log").exists());
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn leaves_the_default_vault_and_a_clean_vault_untouched() {
        let sandbox = short_sandbox("lc");
        let config = sandbox.join("cfg");
        let bootstrap_file = BootstrapConfig::bootstrap_file_path(&config);
        for configured in [None, Some(sandbox.join("Clean"))] {
            if let Some(vault_dir) = &configured {
                write_bootstrap(&config, vault_dir);
            }
            let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
            seed_workspace(&state, &sandbox.join("in"));
            let seeded = stored_paths(&state.lock_session().db);
            drop(state);
            let saved = fs::read(&bootstrap_file).unwrap();

            let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
            assert_eq!(fs::read(&bootstrap_file).unwrap(), saved, "{configured:?}");
            assert_eq!(stored_paths(&state.lock_session().db), seeded);
            drop(state);
        }
        /* Nothing to report */
        assert!(!config.join("startup_error.log").exists());
        let _ = fs::remove_dir_all(&sandbox);
    }
}

#[cfg(test)]
mod relocation_path_tests {
    use super::rebase_vault_path_string;
    use std::path::Path;

    const OLD_ROOT: &str = r"C:\Users\Mia\AppData\Roaming\SaveThePlan\Vault";
    const NEW_ROOT: &str = r"D:\Portable\Vault";

    fn rebase(stored: &str) -> String {
        rebase_vault_path_string(Path::new(OLD_ROOT), Path::new(NEW_ROOT), stored)
    }

    #[test]
    fn exact_vault_paths_keep_their_previous_output() {
        assert_eq!(
            rebase(r"C:\Users\Mia\AppData\Roaming\SaveThePlan\Vault\projects\alpha\entries\e1.md"),
            r"D:\Portable\Vault\projects\alpha\entries\e1.md"
        );
        assert_eq!(
            rebase(r"C:\Users\Mia\AppData\Roaming\SaveThePlan\Vault\attachments\a1\scan.pdf"),
            r"D:\Portable\Vault\attachments\a1\scan.pdf"
        );
        let with_trailing_separator = rebase_vault_path_string(
            Path::new(r"C:\Users\Mia\AppData\Roaming\SaveThePlan\Vault\"),
            Path::new(NEW_ROOT),
            r"C:\Users\Mia\AppData\Roaming\SaveThePlan\Vault\projects\alpha\project.json",
        );
        assert_eq!(
            with_trailing_separator,
            r"D:\Portable\Vault\projects\alpha\project.json"
        );
    }

    #[test]
    fn ascii_case_differences_are_rebased() {
        assert_eq!(
            rebase(r"c:\users\mia\APPDATA\roaming\saveTheplan\vault\projects\Alpha\project.json"),
            r"D:\Portable\Vault\projects\Alpha\project.json"
        );
        assert_eq!(
            rebase(r"C:\USERS\MIA\APPDATA\ROAMING\SAVETHEPLAN\VAULT\attachments\x.png"),
            r"D:\Portable\Vault\attachments\x.png"
        );
    }

    #[test]
    fn forward_slashes_are_rebased_with_backslashes() {
        assert_eq!(
            rebase("C:/Users/Mia/AppData/Roaming/SaveThePlan/Vault/projects/alpha/icon.png"),
            r"D:\Portable\Vault\projects\alpha\icon.png"
        );
        assert_eq!(
            rebase("c:/users/mia/appdata/roaming/savetheplan/vault/attachments/x.bin"),
            r"D:\Portable\Vault\attachments\x.bin"
        );
        let from_forward_slash_root = rebase_vault_path_string(
            Path::new("C:/Users/Mia/AppData/Roaming/SaveThePlan/Vault/"),
            Path::new(NEW_ROOT),
            r"C:\Users\Mia\AppData\Roaming\SaveThePlan\Vault\projects\beta\b.md",
        );
        assert_eq!(
            from_forward_slash_root,
            r"D:\Portable\Vault\projects\beta\b.md"
        );
    }

    #[test]
    fn verbatim_prefix_on_either_side_is_rebased() {
        assert_eq!(
            rebase(r"\\?\C:\Users\Mia\AppData\Roaming\SaveThePlan\Vault\projects\alpha\e2.md"),
            r"D:\Portable\Vault\projects\alpha\e2.md"
        );
        let from_verbatim_root = rebase_vault_path_string(
            Path::new(r"\\?\c:\users\mia\appdata\roaming\savetheplan\vault"),
            Path::new(NEW_ROOT),
            r"C:\Users\Mia\AppData\Roaming\SaveThePlan\Vault\projects\alpha\e3.md",
        );
        assert_eq!(
            from_verbatim_root,
            r"D:\Portable\Vault\projects\alpha\e3.md"
        );
        let from_unc_root = rebase_vault_path_string(
            Path::new(r"\\NAS\Share\Vault"),
            Path::new(NEW_ROOT),
            r"\\?\UNC\nas\share\VAULT\projects\alpha\e4.md",
        );
        assert_eq!(from_unc_root, r"D:\Portable\Vault\projects\alpha\e4.md");
    }

    #[test]
    fn non_ascii_names_are_rebased_without_panicking() {
        let old_root = Path::new(r"C:\Users\İstanbul\Ärger\Vault");
        let new_root = Path::new(r"D:\Täglich\Vault");
        /* The previous byte-length slicing panicked here: 'İ' grows from two to three bytes when
         * lowercased, so the cut landed inside 'ö' */
        assert_eq!(
            rebase_vault_path_string(old_root, new_root, r"C:\Users\İstanbul\Ärger\VAULT\ö.md"),
            r"D:\Täglich\Vault\ö.md"
        );
        assert_eq!(
            rebase_vault_path_string(
                old_root,
                new_root,
                r"c:\users\İSTANBUL\ärger\vault\projects\Öl\é.md"
            ),
            r"D:\Täglich\Vault\projects\Öl\é.md"
        );
        assert_eq!(
            rebase_vault_path_string(old_root, new_root, r"C:\Users\İstanbul\Ärger\Vault\ß.md"),
            r"D:\Täglich\Vault\ß.md"
        );
        assert_eq!(
            rebase_vault_path_string(old_root, new_root, r"C:\Users\İstanbul\Ärgernis\Vault\a.md"),
            r"C:\Users\İstanbul\Ärgernis\Vault\a.md"
        );
    }

    #[test]
    fn paths_outside_the_old_root_are_returned_unchanged() {
        for outside in [
            r"C:\Users\Mia\AppData\Roaming\SaveThePlan\VaultArchive\projects\x.md",
            r"C:\Users\Mia\AppData\Roaming\SaveThePlan\other.md",
            r"C:\Users\Mia\AppData\Roaming",
            r"E:\Users\Mia\AppData\Roaming\SaveThePlan\Vault\projects\x.md",
            r"\\NAS\Share\Vault\projects\x.md",
            r"projects\alpha\entry.md",
            "",
        ] {
            assert_eq!(rebase(outside), outside);
        }
    }

    #[test]
    fn the_old_root_itself_is_handled_as_before() {
        /* The exact spelling maps to the new root, as the previous strip_prefix branch did */
        let exact = rebase(OLD_ROOT);
        assert_eq!(Path::new(&exact), Path::new(NEW_ROOT));
        /* Any other spelling of the bare root was never rebased and still is not */
        let other_case = OLD_ROOT.to_lowercase();
        assert_eq!(rebase(&other_case), other_case);
    }

    /* A drive letter with no volume or device behind it on this machine, if there is one; the
    bitmask check keeps the probe away from empty card readers and optical drives */
    pub(super) fn absent_drive_letter() -> Option<char> {
        let assigned = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        ('D'..='Z').rev().find(|&letter| {
            assigned & (1 << (letter as u32 - 'A' as u32)) == 0
                && !Path::new(&format!(r"{letter}:\")).exists()
        })
    }

    fn short_sandbox(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("stp_{tag}_{}", uuid::Uuid::new_v4().simple()))
    }

    #[test]
    fn relocation_destination_refuses_names_that_windows_rewrites() {
        use super::ensure_vault_destination_syntax;

        for refused in [
            r"E:\Data\..\Vault",
            r"E:\Data\.\Vault",
            r"E:\Vault\..",
            r"E:\Vault.",
            r"E:\Vault...",
            r"E:\Vault \Sub",
            "E:/Data/../Vault",
            r"\\?\E:\Data\..\Vault",
            r"\\NAS\Share\Vault.",
            r"E:\Vault:stream",
            "Vault",
            r"\Vault",
            "E:Vault",
        ] {
            assert!(
                ensure_vault_destination_syntax(Path::new(refused)).is_err(),
                "{refused} must be refused"
            );
        }
        for accepted in [
            r"E:\Data\Vault",
            r"E:\Data\Vault\",
            "E:/Data/Vault",
            r"e:\data\.vault",
            r"E:\Data\My.Vault",
            r"E:\Data\Vault 2",
            r"\\?\E:\Data\Vault",
            r"\\NAS\Share\Vault",
            r"\\?\UNC\NAS\Share\Vault",
        ] {
            ensure_vault_destination_syntax(Path::new(accepted)).unwrap();
        }
    }

    #[test]
    fn relocation_destination_keeps_the_chosen_drive_and_folder_names() {
        use super::lexical_vault_destination;

        for (typed, stored) in [
            (r"E:\Data\Vault", r"E:\Data\Vault"),
            (r"e:\data\Vault\", r"E:\data\Vault"),
            ("E:/Data//Vault/", r"E:\Data\Vault"),
            (r"\\?\E:\Data\Vault", r"E:\Data\Vault"),
            (r"Z:\PROGRA~1\Vault", r"Z:\PROGRA~1\Vault"),
            (r"\\NAS\Share\Vault\", r"\\NAS\Share\Vault"),
            ("//NAS/Share/Vault", r"\\NAS\Share\Vault"),
            (r"\\?\UNC\NAS\Share\Vault", r"\\NAS\Share\Vault"),
        ] {
            /* Compared as text: Path equality would ignore the drive letter case and a trailing
            separator */
            assert_eq!(
                lexical_vault_destination(Path::new(typed))
                    .unwrap()
                    .to_string_lossy(),
                stored,
                "{typed}"
            );
        }
        for refused in [
            r"E:\",
            r"\\NAS\Share",
            r"\\NAS\Share\",
            r"\\?\Volume{12345678-1234-1234-1234-123456789abc}\Vault",
            r"\\?\E:\Data/Vault",
            r"\\.\E:\Vault",
        ] {
            assert!(
                lexical_vault_destination(Path::new(refused)).is_err(),
                "{refused} must be refused"
            );
        }
    }

    #[test]
    fn relocation_stores_the_destination_as_chosen_and_deletes_keep_working() {
        use crate::db::projects_repo::{create_project, delete_project, get_project_by_id};
        use crate::domain::models::NewProjectInput;
        use crate::error::AppError;
        use crate::state::AppState;
        use crate::storage::bootstrap_config::BootstrapConfig;
        use std::fs;
        use std::path::PathBuf;

        let sandbox = short_sandbox("rc");
        let config = sandbox.join("cfg");
        let state = AppState::initialize_with_config_dir(config.clone(), false).unwrap();
        let project_id = {
            let mut session = state.lock_session();
            let vault = session.bootstrap.active_vault_dir.clone();
            let input = NewProjectInput {
                name: "Canon".to_string(),
                ..Default::default()
            };
            create_project(&mut session.db, &vault, &input).unwrap().id
        };

        /* Spellings that Windows rewrites are refused before anything is created */
        for typed in [sandbox.join("x").join("..").join("v1"), sandbox.join("v2.")] {
            match state.relocate_vault_root(&typed) {
                Err(AppError::Validation(msg)) => assert!(msg.contains("must not"), "{msg}"),
                other => panic!("expected a refusal for {}, got {other:?}", typed.display()),
            }
        }
        for never_created in ["x", "v1", "v2"] {
            assert!(!sandbox.join(never_created).exists());
        }

        /* An unplugged destination drive gets a neutral error */
        if let Some(letter) = absent_drive_letter() {
            match state.relocate_vault_root(Path::new(&format!(r"{letter}:\Vault"))) {
                Err(AppError::Validation(msg)) => {
                    assert!(
                        msg.contains("Cannot resolve the new Local Vault folder"),
                        "{msg}"
                    );
                }
                other => panic!("expected a refusal, got {other:?}"),
            }
        }

        /* Forward slashes become backslashes, but the folder keeps the spelling the user chose
        (another letter case than on disk here) instead of being rewritten to its target */
        fs::create_dir_all(sandbox.join("Dest")).unwrap();
        let typed = sandbox
            .join("DEST")
            .join("Vault")
            .to_string_lossy()
            .replace('\\', "/");
        let status = state.relocate_vault_root(Path::new(&typed)).unwrap();
        assert!(
            !status.active_vault_dir.contains('/'),
            "{}",
            status.active_vault_dir
        );
        assert!(
            status.active_vault_dir.ends_with(r"\DEST\Vault"),
            "{}",
            status.active_vault_dir
        );
        assert!(status
            .active_vault_dir
            .eq_ignore_ascii_case(&sandbox.join("DEST").join("Vault").to_string_lossy()));
        let expected = PathBuf::from(&status.active_vault_dir);
        let raw = fs::read_to_string(BootstrapConfig::bootstrap_file_path(&config)).unwrap();
        let stored: BootstrapConfig = serde_json::from_str(&raw).unwrap();
        assert_eq!(stored.active_vault_dir, expected);

        {
            let mut session = state.lock_session();
            let vault = session.bootstrap.active_vault_dir.clone();
            assert_eq!(vault, expected);
            let project = get_project_by_id(&session.db, &project_id).unwrap();
            assert!(Path::new(&project.vault_folder_path).starts_with(&expected));
            delete_project(&mut session.db, &vault, &project_id).unwrap();
            assert!(!Path::new(&project.vault_folder_path).exists());
        }

        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn guard_leaves_out_only_other_folders_on_an_absent_drive() {
        use super::guard_for_protected_folders;
        use crate::error::AppError;
        use std::fs;
        use std::path::PathBuf;

        let Some(letter) = absent_drive_letter() else {
            eprintln!("Skipping the absent drive checks because every drive letter is in use");
            return;
        };
        let sandbox = short_sandbox("ag");
        let config = sandbox.join("cfg");
        let backup = sandbox.join("bkp");
        fs::create_dir_all(&config).unwrap();
        let unplugged = PathBuf::from(format!(r"{letter}:\STP"));

        /* An unplugged backup drive no longer breaks the checks for every other folder */
        let guard = guard_for_protected_folders(
            vec![config.clone()],
            vec![unplugged.clone(), backup.clone()],
        )
        .unwrap();
        assert_eq!(guard.protected_keys().len(), 2);
        guard.validate_candidate(&sandbox.join("other")).unwrap();
        assert!(guard.validate_candidate(&backup.join("sub")).is_err());
        assert!(guard.validate_candidate(&sandbox).is_err());
        assert!(guard.validate_candidate(&config.join("sub")).is_err());
        assert!(guard.validate_candidate(&unplugged.join("sub")).is_err());

        /* The app's own folders are never left out, and the error names the folder */
        match guard_for_protected_folders(vec![config, unplugged.clone()], Vec::new()) {
            Err(AppError::Validation(msg)) => {
                assert!(msg.contains("Cannot resolve protected folder"), "{msg}");
                assert!(msg.contains(&unplugged.display().to_string()), "{msg}");
            }
            other => panic!("expected a refusal, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn guard_still_refuses_other_folders_that_cannot_be_resolved() {
        use super::guard_for_protected_folders;
        use crate::error::AppError;
        use std::fs;

        let sandbox = short_sandbox("ug");
        let config = sandbox.join("cfg");
        fs::create_dir_all(&config).unwrap();
        /* The drive is present, so this is no unplugged drive and must not be left out */
        let broken = sandbox.join("bad\0name");

        match guard_for_protected_folders(vec![config], vec![broken]) {
            Err(AppError::Validation(msg)) => {
                assert!(msg.contains("Cannot resolve protected folder"), "{msg}");
            }
            other => panic!("expected a refusal, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn guard_names_a_stored_folder_whose_spelling_is_refused() {
        use super::guard_for_protected_folders;
        use crate::error::AppError;
        use std::fs;
        use std::path::PathBuf;

        let sandbox = short_sandbox("sg");
        let config = sandbox.join("cfg");
        let backups = sandbox.join("Backups");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&backups).unwrap();
        /* An earlier version stored such a backup target or decoy path as typed, also a \\?\
        path with a '..' name that no file system opens, and a hand edited entry can carry blanks
        around a folder that exists without them */
        for stuck in [
            PathBuf::from(r"\\?\Volume{12345678-1234-1234-1234-123456789abc}\Backups"),
            PathBuf::from(format!(r"\\?\{}\x\..\Backups", sandbox.display())),
            PathBuf::from(format!("{} ", backups.display())),
            PathBuf::from(format!("\u{a0}{}", backups.display())),
        ] {
            match guard_for_protected_folders(vec![config.clone()], vec![stuck.clone()]) {
                Err(AppError::Validation(msg)) => {
                    assert!(msg.contains(&stuck.display().to_string()), "{msg}");
                    assert!(msg.contains("no longer accepts"), "{msg}");
                    assert!(msg.contains("only its list entry is removed"), "{msg}");
                    assert!(!msg.contains("drive or share available"), "{msg}");
                }
                other => panic!("expected a refusal naming {stuck:?}, got {other:?}"),
            }
            /* The app's own folders keep the neutral text */
            match guard_for_protected_folders(vec![config.clone(), stuck.clone()], Vec::new()) {
                Err(AppError::Validation(msg)) => {
                    assert!(msg.contains("Cannot resolve protected folder"), "{msg}");
                }
                other => panic!("expected a refusal of {stuck:?}, got {other:?}"),
            }
        }

        let _ = fs::remove_dir_all(&sandbox);
    }
}

#[cfg(test)]
mod sentinel_removal_tests {
    use super::AppState;
    use crate::error::AppError;
    use rusqlite::params;
    use savetheplan_sentinel::{
        deploy_sentinel_endpoint, load_sentinel_endpoints, save_sentinel_endpoints, SentinelRemoval,
    };
    use std::fs;
    use uuid::Uuid;

    /* A stored backup target that the folder guard refuses makes every guard over the protected
    folders fail. A decoy record that only loses its list entry needs no such guard, so that
    target cannot keep it in the list, while a removal that deletes files still needs the guard */
    #[test]
    fn a_refused_backup_target_keeps_no_unresolved_decoy_record_listed() {
        let sandbox = std::env::temp_dir().join(format!("stp_sr_{}", Uuid::new_v4().simple()));
        let state = AppState::initialize_with_config_dir(sandbox.join("AppConfig"), false).unwrap();
        let index_path = state.sentinel_endpoints_path();
        let decoy_dir = sandbox.join("Decoy");
        let guard = {
            let session = state.lock_session();
            state.build_guard_for_sentinel_target(&session).unwrap()
        };
        let deployed =
            deploy_sentinel_endpoint(&index_path, &guard, "Omicron", &decoy_dir).unwrap();

        /* Hand edited entries: a copy of the decoy record and a backup target, both with a
        trailing blank in their folder path */
        let padded_decoy = format!("{}\u{a0}", decoy_dir.display());
        let mut records = load_sentinel_endpoints(&index_path).unwrap();
        let mut twin = records[0].clone();
        twin.node_id = Uuid::new_v4().to_string();
        twin.target_path = padded_decoy.clone();
        records.push(twin);
        save_sentinel_endpoints(&index_path, &records).unwrap();
        let padded_backups = format!("{} ", sandbox.join("Backups").display());
        state
            .lock_session()
            .db
            .execute(
                "INSERT INTO backup_targets (id, label, target_path, is_enabled, interval_minutes,
                     max_snapshots, last_status, last_error, created_at, updated_at)
                 VALUES ('bkp_pad', 'Padded', ?1, 1, 30, 20, 'idle', '', 1, 1)",
                params![padded_backups],
            )
            .unwrap();

        assert_eq!(
            state.remove_sentinel_target(padded_decoy.as_ref()).unwrap(),
            SentinelRemoval::IndexRecordOnly
        );
        let remaining = load_sentinel_endpoints(&index_path).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].node_id, deployed.node_id);

        match state.remove_sentinel_target(&decoy_dir) {
            Err(AppError::Validation(msg)) => assert!(msg.contains(&padded_backups), "{msg}"),
            other => panic!("expected a refusal naming the backup target, got {other:?}"),
        }
        assert!(decoy_dir.join(".supervisor_claim.lock").is_file());
        assert_eq!(load_sentinel_endpoints(&index_path).unwrap().len(), 1);

        state
            .lock_session()
            .db
            .execute("DELETE FROM backup_targets WHERE id = 'bkp_pad'", [])
            .unwrap();
        assert_eq!(
            state.remove_sentinel_target(&decoy_dir).unwrap(),
            SentinelRemoval::Removed
        );
        assert!(!decoy_dir.exists());
        assert!(load_sentinel_endpoints(&index_path).unwrap().is_empty());

        drop(state);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

#[cfg(test)]
mod content_access_tests {
    use super::*;
    use crate::db::content_locks_repo::ContentScope;

    fn scope(project_id: &str, category_id: Option<&str>) -> ContentScope {
        ContentScope {
            project_id: project_id.to_string(),
            category_id: category_id.map(str::to_string),
        }
    }

    #[test]
    fn closed_projects_close_their_channels_and_closed_channels_stay_local() {
        let access = ContentAccess {
            closed_projects: HashSet::from(["p_closed".to_string()]),
            closed_categories: HashSet::from(["c_closed".to_string()]),
        };

        assert!(access.ensure_scope(&scope("p_open", None)).is_ok());
        assert!(access.ensure_scope(&scope("p_open", Some("c_open"))).is_ok());
        assert!(access.ensure_scope(&scope("p_closed", None)).is_err());
        assert!(access.ensure_scope(&scope("p_closed", Some("c_open"))).is_err());
        assert!(access.ensure_scope(&scope("p_open", Some("c_closed"))).is_err());

        assert!(access.is_category_closed("p_closed", "c_open"));
        assert!(access.is_category_closed("p_open", "c_closed"));
        assert!(!access.is_category_closed("p_open", "c_open"));
    }
}

// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Event driven zero polling Condvar backup scheduler that parks at 0.0 percent idle CPU.

use crate::backup::snapshot_engine::{remove_stale_sqlite_staging_dirs, run_snapshot_for_target};
use crate::db::backups_repo::list_enabled_backup_targets;
use crate::state::AppState;
use chrono::Utc;
use parking_lot::{Condvar, Mutex};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SCHEDULER_SHUTDOWN_JOIN_TIMEOUT: Duration = Duration::from_millis(400);
/* How far a stored last run may lie ahead of the clock before it counts as a clock set back */
const CLOCK_SKEW_TOLERANCE_MS: i64 = 5 * 60_000;

struct SchedulerSignalState {
    stopping: bool,
    worker_exited: bool,
    generation: u64,
}

struct SchedulerWorkerExitGuard {
    shared: Arc<(Mutex<SchedulerSignalState>, Condvar)>,
}

impl Drop for SchedulerWorkerExitGuard {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock.lock();
        guard.worker_exited = true;
        cvar.notify_all();
    }
}

pub struct BackupSchedulerHandle {
    shared: Arc<(Mutex<SchedulerSignalState>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl BackupSchedulerHandle {
    pub fn spawn(state: AppState) -> Self {
        let shared = Arc::new((
            Mutex::new(SchedulerSignalState {
                stopping: false,
                worker_exited: false,
                generation: 0,
            }),
            Condvar::new(),
        ));

        let worker_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("savetheplan_backup_scheduler".to_string())
            .spawn(move || scheduler_loop(state, worker_shared))
            .expect("Failed to spawn local backup scheduler thread");

        Self {
            shared,
            worker: Some(worker),
        }
    }

    pub fn notify_schedule_changed(&self) {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock.lock();
        guard.generation = guard.generation.wrapping_add(1);
        cvar.notify_all();
    }

    pub fn shutdown(&mut self) {
        let exited_in_time = {
            let (lock, cvar) = &*self.shared;
            let mut guard = lock.lock();
            guard.stopping = true;
            cvar.notify_all();
            if !guard.worker_exited {
                let _ = cvar.wait_for(&mut guard, SCHEDULER_SHUTDOWN_JOIN_TIMEOUT);
            }
            guard.worker_exited
        };

        if let Some(handle) = self.worker.take() {
            if exited_in_time {
                let _ = handle.join();
            }
            /* If a removable or network backup drive is stalled inside kernel I/O past 400ms,
            dropping the JoinHandle detaches the worker so closing the app never hangs */
        }
    }
}

impl Drop for BackupSchedulerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn scheduler_loop(state: AppState, shared: Arc<(Mutex<SchedulerSignalState>, Condvar)>) {
    let _exit_guard = SchedulerWorkerExitGuard {
        shared: Arc::clone(&shared),
    };
    let (lock, cvar) = &*shared;

    /* Once per process start: drop staged index copies that a crash left behind. A short lived
    helper thread does it so a large %TEMP% folder never delays the first schedule check. Only
    folders older than an hour are removed, and every run of this process (scheduled, or a manual
    one already under way) is seconds old at this point, so no live staging folder is touched. */
    let cleanup_config_dir = state.app_config_dir().to_path_buf();
    let _ = thread::Builder::new()
        .name("savetheplan_staging_cleanup".to_string())
        .spawn(move || remove_stale_sqlite_staging_dirs(&cleanup_config_dir));

    loop {
        if state.is_shutting_down() {
            return;
        }

        let observed_gen = {
            let guard = lock.lock();
            if guard.stopping {
                return;
            }
            guard.generation
        };

        let (due_ids, next_wait_ms) = inspect_due_targets_and_next_wait(&state);

        for target_id in due_ids {
            if state.is_shutting_down() || lock.lock().stopping {
                return;
            }
            let _ = run_snapshot_for_target(&state, &target_id, false);
        }

        let mut guard = lock.lock();
        if guard.stopping || state.is_shutting_down() {
            return;
        }
        if guard.generation != observed_gen {
            continue;
        }

        match next_wait_ms {
            None => {
                cvar.wait(&mut guard);
            }
            Some(0) => {
                continue;
            }
            Some(wait_ms) => {
                let clamped_ms = wait_ms.clamp(250, 3_600_000) as u64;
                let _ = cvar.wait_for(&mut guard, Duration::from_millis(clamped_ms));
            }
        }
    }
}

fn inspect_due_targets_and_next_wait(state: &AppState) -> (Vec<String>, Option<i64>) {
    if state.is_shutting_down() {
        return (Vec::new(), None);
    }

    let targets = {
        let Some(session) = state.0.session.try_lock_for(Duration::from_millis(200)) else {
            return (Vec::new(), Some(2_000));
        };
        match list_enabled_backup_targets(&session.db) {
            Ok(list) => list,
            Err(_) => return (Vec::new(), Some(60_000)),
        }
    };

    if targets.is_empty() {
        return (Vec::new(), None);
    }

    let now_ms = Utc::now().timestamp_millis();
    let mut due_ids = Vec::new();
    let mut earliest_wait_ms: Option<i64> = None;

    for target in targets {
        let interval_ms = target.interval_minutes.saturating_mul(60_000);
        match target.last_backup_at {
            None => {
                due_ids.push(target.id);
                earliest_wait_ms = Some(interval_ms);
            }
            Some(last_ms) => {
                let due_at = last_ms.saturating_add(interval_ms);
                /* A last run stamped in the future (the clock was set back since) would hold
                the target until that date: such a target is due now, and its next run stores
                a current timestamp */
                let clock_went_back = last_ms > now_ms.saturating_add(CLOCK_SKEW_TOLERANCE_MS);
                if clock_went_back || now_ms >= due_at {
                    due_ids.push(target.id);
                    earliest_wait_ms = match earliest_wait_ms {
                        Some(cur) => Some(cur.min(interval_ms)),
                        None => Some(interval_ms),
                    };
                } else {
                    let remaining = due_at - now_ms;
                    earliest_wait_ms = match earliest_wait_ms {
                        Some(cur) => Some(cur.min(remaining)),
                        None => Some(remaining),
                    };
                }
            }
        }
    }

    (due_ids, earliest_wait_ms)
}

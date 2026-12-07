// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Offline Win32 single instance coordinator, desktop session detector, WebView2 profile resolver,
//! and native startup error reporter for SaveThePlan.

use crate::error::AppError;
use crate::storage::atomic_io::write_string_atomically;
use chrono::Utc;
use parking_lot::{Condvar, Mutex};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use uuid::Uuid;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::StationsAndDesktops::{
    GetThreadDesktop, GetUserObjectInformationW, UOI_NAME,
};
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
    WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, MessageBoxW, MB_ICONERROR, MB_OK,
};

const INSTANCE_LOCK_FILE_NAME: &str = "instance_lock.json";
const STARTUP_ERROR_LOG_FILE_NAME: &str = "startup_error.log";
const WEBVIEW_HOST_FOLDER_NAME: &str = "com.savetheplan.local";
const DEFAULT_EXECUTABLE_FILE_NAME: &str = "savetheplan.exe";
const MAX_LOCK_FILE_BYTES: u64 = 16 * 1024;
/* "SHUTDOWN " plus a 32 digit token and the newline fit easily */
const MAX_COMMAND_LINE_BYTES: u64 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceCommand {
    Activate,
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceLockRecord {
    pub pid: u32,
    pub port: u16,
    pub auth_token: String,
    pub desktop_name: String,
    pub executable_name: String,
    pub started_at_ms: i64,
}

type CommandHandlerBox = Box<dyn Fn(InstanceCommand) + Send + Sync + 'static>;

struct ListenerSharedState {
    stopping: bool,
    listener_exited: bool,
    handler: Option<CommandHandlerBox>,
}

struct ListenerExitGuard {
    shared: Arc<(Mutex<ListenerSharedState>, Condvar)>,
}

impl Drop for ListenerExitGuard {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock.lock();
        guard.listener_exited = true;
        cvar.notify_all();
    }
}

pub struct PrimaryInstanceGuard {
    lock_file_path: PathBuf,
    desktop_name: String,
    port: u16,
    shared: Arc<(Mutex<ListenerSharedState>, Condvar)>,
    released: AtomicBool,
    listener_thread: Option<JoinHandle<()>>,
}

pub enum InstanceOutcome {
    Primary(PrimaryInstanceGuard),
    ActivatedExisting,
    YieldToInteractive,
}

impl PrimaryInstanceGuard {
    pub fn desktop_name(&self) -> &str {
        &self.desktop_name
    }

    pub fn attach_command_handler<F>(&self, handler: F)
    where
        F: Fn(InstanceCommand) + Send + Sync + 'static,
    {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock.lock();
        guard.handler = Some(Box::new(handler));
        cvar.notify_all();
    }

    pub fn release_lock_file(&self) {
        if self.released.swap(true, Ordering::SeqCst) {
            return;
        }

        {
            let (lock, cvar) = &*self.shared;
            let mut guard = lock.lock();
            guard.stopping = true;
            cvar.notify_all();
        }

        let _ = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], self.port)),
            Duration::from_millis(80),
        );

        remove_lock_if_owned_by(&self.lock_file_path, std::process::id());
    }
}

pub fn remove_instance_lock_for_current_process(app_config_dir: &Path) {
    let lock_file_path = app_config_dir.join(INSTANCE_LOCK_FILE_NAME);
    remove_lock_if_owned_by(&lock_file_path, std::process::id());
}

impl Drop for PrimaryInstanceGuard {
    fn drop(&mut self) {
        self.release_lock_file();
        let exited_in_time = {
            let (lock, cvar) = &*self.shared;
            let mut guard = lock.lock();
            if !guard.listener_exited {
                let _ = cvar.wait_for(&mut guard, Duration::from_millis(150));
            }
            guard.listener_exited
        };
        if let Some(handle) = self.listener_thread.take() {
            if exited_in_time {
                let _ = handle.join();
            }
        }
    }
}

pub fn detect_current_desktop_name() -> String {
    unsafe {
        let Ok(hdesk) = GetThreadDesktop(GetCurrentThreadId()) else {
            return "Default".to_string();
        };
        let mut wide_buf = [0u16; 256];
        let mut bytes_needed = 0u32;
        let query_res = GetUserObjectInformationW(
            HANDLE(hdesk.0),
            UOI_NAME,
            Some(wide_buf.as_mut_ptr() as *mut core::ffi::c_void),
            (wide_buf.len() * core::mem::size_of::<u16>()) as u32,
            Some(&mut bytes_needed),
        );
        if query_res.is_err() {
            return "Default".to_string();
        }

        let end = wide_buf
            .iter()
            .position(|&ch| ch == 0)
            .unwrap_or(wide_buf.len());
        let name = String::from_utf16_lossy(&wide_buf[..end]).trim().to_string();
        if name.is_empty() {
            "Default".to_string()
        } else {
            name
        }
    }
}

pub fn is_interactive_default_desktop(desktop_name: &str) -> bool {
    desktop_name.trim().eq_ignore_ascii_case("Default")
}

pub fn sanitize_desktop_token(desktop_name: &str) -> String {
    let mut out = String::new();
    for ch in desktop_name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
        if out.len() >= 32 {
            break;
        }
    }
    let cleaned = out.trim_matches('_').to_string();
    if cleaned.is_empty() {
        "background".to_string()
    } else {
        cleaned
    }
}

pub fn webview_base_host_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(env::temp_dir)
        .join(WEBVIEW_HOST_FOLDER_NAME)
}

pub fn resolve_preferred_webview_data_dir_in(host_dir: &Path, desktop_name: &str) -> PathBuf {
    if is_interactive_default_desktop(desktop_name) {
        host_dir.join("EBWebView")
    } else {
        let slug = sanitize_desktop_token(desktop_name);
        host_dir.join(format!("EBWebView_bg_{slug}"))
    }
}

pub fn resolve_preferred_webview_data_dir(desktop_name: &str) -> PathBuf {
    resolve_preferred_webview_data_dir_in(&webview_base_host_dir(), desktop_name)
}

pub fn resolve_fallback_webview_data_dir_for_pid(host_dir: &Path, pid: u32) -> PathBuf {
    host_dir.join(format!("EBWebView_session_{pid}"))
}

pub fn resolve_fallback_webview_data_dir() -> PathBuf {
    resolve_fallback_webview_data_dir_for_pid(&webview_base_host_dir(), std::process::id())
}

pub fn cleanup_stale_session_webview_dirs() {
    let host_dir = webview_base_host_dir();
    let Ok(entries) = fs::read_dir(&host_dir) else {
        return;
    };
    let current_pid = std::process::id();

    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        let Some(pid_tail) = name.strip_prefix("EBWebView_session_") else {
            continue;
        };
        let Ok(parsed_pid) = pid_tail.parse::<u32>() else {
            continue;
        };
        if parsed_pid != current_pid && !is_process_alive(parsed_pid) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub fn acquire_instance_or_handoff(app_config_dir: &Path) -> Result<InstanceOutcome, AppError> {
    let current_desktop = detect_current_desktop_name();
    acquire_instance_with_desktop(app_config_dir, &current_desktop)
}

pub fn acquire_instance_with_desktop(
    app_config_dir: &Path,
    current_desktop: &str,
) -> Result<InstanceOutcome, AppError> {
    acquire_instance_for_caller(app_config_dir, current_desktop, std::process::id())
}

pub fn acquire_instance_for_caller(
    app_config_dir: &Path,
    current_desktop: &str,
    caller_pid: u32,
) -> Result<InstanceOutcome, AppError> {
    fs::create_dir_all(app_config_dir)?;
    let lock_file_path = app_config_dir.join(INSTANCE_LOCK_FILE_NAME);
    let current_exe_name = current_executable_filename();

    if let Some(existing) = read_lock_record(&lock_file_path) {
        /* The lock file is plain user writable JSON, so nothing in it is trusted on its own: the
        recorded PID must be a live process whose image is our own executable, and the handle
        opened for that check is kept for signalling and eviction so a recycled PID can never
        redirect TerminateProcess to a foreign program. The recorded executable_name is ignored. */
        let verified_existing = if existing.pid != caller_pid {
            open_live_matching_instance(existing.pid)
        } else {
            None
        };

        if let Some(existing_process) = verified_existing {
            let current_is_interactive = is_interactive_default_desktop(current_desktop);
            let existing_is_interactive = is_interactive_default_desktop(&existing.desktop_name);

            if current_is_interactive && existing_is_interactive {
                let _ = unsafe { AllowSetForegroundWindow(existing.pid) };
                if send_instance_command(existing.port, &existing.auth_token, "ACTIVATE") {
                    return Ok(InstanceOutcome::ActivatedExisting);
                }
                evict_existing_instance(&existing_process, existing.port, &existing.auth_token);
            } else if current_is_interactive && !existing_is_interactive {
                /* Reclaim locks held by an invisible background or sandboxed desktop instance */
                evict_existing_instance(&existing_process, existing.port, &existing.auth_token);
            } else if !current_is_interactive && existing_is_interactive {
                /* Never disrupt an active interactive desktop session from a background runner */
                return Ok(InstanceOutcome::YieldToInteractive);
            } else {
                if send_instance_command(existing.port, &existing.auth_token, "ACTIVATE") {
                    return Ok(InstanceOutcome::ActivatedExisting);
                }
                evict_existing_instance(&existing_process, existing.port, &existing.auth_token);
            }
        }
    }

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|err| {
        AppError::Storage(format!(
            "Failed to bind local single instance coordination socket: {err}"
        ))
    })?;
    let port = listener
        .local_addr()
        .map_err(|err| AppError::Storage(format!("Failed to read local socket port: {err}")))?
        .port();

    let auth_token = Uuid::new_v4().simple().to_string();
    let record = InstanceLockRecord {
        pid: caller_pid,
        port,
        auth_token: auth_token.clone(),
        desktop_name: current_desktop.to_string(),
        executable_name: current_exe_name,
        started_at_ms: Utc::now().timestamp_millis(),
    };

    let serialized = serde_json::to_string_pretty(&record)?;
    write_string_atomically(&lock_file_path, &serialized)?;

    let shared = Arc::new((
        Mutex::new(ListenerSharedState {
            stopping: false,
            listener_exited: false,
            handler: None,
        }),
        Condvar::new(),
    ));
    let thread_shared = Arc::clone(&shared);

    let listener_thread = thread::Builder::new()
        .name("savetheplan_instance_ipc".to_string())
        .spawn(move || run_instance_listener(listener, auth_token, thread_shared))
        .map_err(|err| {
            AppError::Storage(format!("Failed to spawn single instance IPC thread: {err}"))
        })?;

    Ok(InstanceOutcome::Primary(PrimaryInstanceGuard {
        lock_file_path,
        desktop_name: current_desktop.to_string(),
        port,
        shared,
        released: AtomicBool::new(false),
        listener_thread: Some(listener_thread),
    }))
}

fn run_instance_listener(
    listener: TcpListener,
    expected_token: String,
    shared: Arc<(Mutex<ListenerSharedState>, Condvar)>,
) {
    let _exit_guard = ListenerExitGuard {
        shared: Arc::clone(&shared),
    };
    for incoming in listener.incoming() {
        let is_stopping = shared.0.lock().stopping;
        if is_stopping {
            break;
        }

        let Ok(mut stream) = incoming else {
            continue;
        };

        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

        /* Any local program, also one of another signed in Windows account, can connect to this
        loopback port: read at most one short line, so a sender that never ends its line cannot
        make this buffer grow without bound */
        let mut line = String::new();
        {
            let mut reader = BufReader::new((&stream).take(MAX_COMMAND_LINE_BYTES));
            if reader.read_line(&mut line).is_err() || !line.ends_with('\n') {
                continue;
            }
        }

        let mut parts = line.split_whitespace();
        let Some(verb) = parts.next() else {
            continue;
        };
        let Some(provided_token) = parts.next() else {
            continue;
        };
        if provided_token != expected_token {
            let _ = stream.write_all(b"ERR\n");
            continue;
        }

        let cmd = match verb {
            "ACTIVATE" => InstanceCommand::Activate,
            "SHUTDOWN" => InstanceCommand::Shutdown,
            _ => {
                let _ = stream.write_all(b"ERR\n");
                continue;
            }
        };

        dispatch_command_when_ready(&shared, cmd);
        let _ = stream.write_all(b"OK\n");
        let _ = stream.flush();
        let _ = stream.shutdown(Shutdown::Both);

        if cmd == InstanceCommand::Shutdown {
            break;
        }
    }
}

fn dispatch_command_when_ready(
    shared: &Arc<(Mutex<ListenerSharedState>, Condvar)>,
    cmd: InstanceCommand,
) {
    let (lock, cvar) = &**shared;
    let mut guard = lock.lock();
    if !guard.stopping && guard.handler.is_none() {
        let _ = cvar.wait_for(&mut guard, Duration::from_millis(2_500));
    }
    if guard.stopping {
        return;
    }
    if let Some(ref callback) = guard.handler {
        callback(cmd);
    }
}

fn send_instance_command(port: u16, token: &str, verb: &str) -> bool {
    /* Port and token come from the lock file: only ever send our fixed one line protocol with a
    token of the exact shape we generate, so a tampered record cannot smuggle arbitrary bytes
    to whatever other local service listens on the recorded port. */
    if port == 0 || !is_well_formed_auth_token(token) {
        return false;
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1_200)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));

    let payload = format!("{verb} {token}\n");
    if stream.write_all(payload.as_bytes()).is_err() || stream.flush().is_err() {
        return false;
    }

    let mut reply = String::new();
    let mut reader = BufReader::new(&stream);
    if reader.read_line(&mut reply).is_err() {
        return false;
    }
    reply.trim() == "OK"
}

fn evict_existing_instance(process: &VerifiedInstanceProcess, port: u16, token: &str) {
    let _ = send_instance_command(port, token, "SHUTDOWN");

    unsafe {
        /* Wait and terminate through the handle that passed the image check: while it is open the
        process object (and with it the PID) cannot be recycled for another program. */
        if WaitForSingleObject(process.handle, 1_200) != WAIT_OBJECT_0
            && process.can_terminate
            && process.pid != std::process::id()
        {
            let _ = TerminateProcess(process.handle, 0);
            let _ = WaitForSingleObject(process.handle, 1_000);
        }
    }

    /* Brief settle window so child WebView2 handles release lockfiles cleanly */
    thread::sleep(Duration::from_millis(150));
}

pub fn is_process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    unsafe {
        let Ok(hproc) = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            pid,
        ) else {
            return false;
        };
        let alive = WaitForSingleObject(hproc, 0) == WAIT_TIMEOUT;
        let _ = CloseHandle(hproc);
        alive
    }
}

/// Open handle to a live process whose image was verified to be SaveThePlan. The handle is closed
/// on drop; while it is open the process object stays alive, so its PID cannot be handed out again.
struct VerifiedInstanceProcess {
    pid: u32,
    handle: HANDLE,
    can_terminate: bool,
}

impl Drop for VerifiedInstanceProcess {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

fn open_live_matching_instance(pid: u32) -> Option<VerifiedInstanceProcess> {
    if pid == 0 {
        return None;
    }
    let query_access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    let process = unsafe {
        match OpenProcess(query_access | PROCESS_TERMINATE, false, pid) {
            Ok(handle) => VerifiedInstanceProcess {
                pid,
                handle,
                can_terminate: true,
            },
            /* An instance running with another token may refuse PROCESS_TERMINATE: it can still
            be identified and asked to shut down, it just cannot be force terminated */
            Err(_) => VerifiedInstanceProcess {
                pid,
                handle: OpenProcess(query_access, false, pid).ok()?,
                can_terminate: false,
            },
        }
    };

    let still_running = unsafe { WaitForSingleObject(process.handle, 0) } == WAIT_TIMEOUT;
    if !still_running {
        return None;
    }

    let image_leaf = query_process_image_leaf_name(process.handle)?;
    if is_trusted_instance_image_name(&image_leaf, &current_executable_filename()) {
        Some(process)
    } else {
        None
    }
}

fn query_process_image_leaf_name(hproc: HANDLE) -> Option<String> {
    let mut wide_path = vec![0u16; 32_768];
    let mut char_len = wide_path.len() as u32;
    let img_ok = unsafe {
        QueryFullProcessImageNameW(
            hproc,
            PROCESS_NAME_WIN32,
            PWSTR(wide_path.as_mut_ptr()),
            &mut char_len,
        )
    }
    .is_ok();
    if !img_ok || char_len == 0 || char_len as usize > wide_path.len() {
        return None;
    }

    let full_path = String::from_utf16_lossy(&wide_path[..char_len as usize]);
    Path::new(&full_path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
}

/// Only our own image counts as a SaveThePlan instance: the canonical `savetheplan.exe` or the file
/// name of the executable running right now (renamed builds, the test harness). Never a name read
/// from the lock file. Compared case-insensitively like NTFS file names.
fn is_trusted_instance_image_name(image_leaf: &str, current_exe_leaf: &str) -> bool {
    let image_lower = image_leaf.to_lowercase();
    if image_lower.is_empty() {
        return false;
    }
    let current_lower = current_exe_leaf.to_lowercase();
    image_lower == DEFAULT_EXECUTABLE_FILE_NAME
        || (!current_lower.is_empty() && image_lower == current_lower)
}

/// Lock file tokens are always `Uuid::simple()` strings: exactly 32 ASCII hex digits.
fn is_well_formed_auth_token(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

fn current_executable_filename() -> String {
    env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_else(|| DEFAULT_EXECUTABLE_FILE_NAME.to_string())
}

fn read_lock_record(lock_file_path: &Path) -> Option<InstanceLockRecord> {
    if !lock_file_path.exists() {
        return None;
    }
    /* Our record is a few hundred bytes; never slurp an arbitrarily large planted file */
    let mut raw = String::new();
    fs::File::open(lock_file_path)
        .ok()?
        .take(MAX_LOCK_FILE_BYTES)
        .read_to_string(&mut raw)
        .ok()?;
    serde_json::from_str::<InstanceLockRecord>(&raw).ok()
}

fn remove_lock_if_owned_by(lock_file_path: &Path, owner_pid: u32) {
    if let Some(existing) = read_lock_record(lock_file_path) {
        if existing.pid == owner_pid {
            let _ = fs::remove_file(lock_file_path);
        }
    }
}

pub fn append_startup_diagnostic_log(app_config_dir: Option<&Path>, details: &str) {
    let fallback_dir;
    let target_dir = match app_config_dir {
        Some(dir) => dir,
        None => {
            fallback_dir = dirs::data_local_dir()
                .unwrap_or_else(env::temp_dir)
                .join("SaveThePlan");
            &fallback_dir
        }
    };

    let _ = fs::create_dir_all(target_dir);
    let log_path = target_dir.join(STARTUP_ERROR_LOG_FILE_NAME);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let ts = Utc::now().to_rfc3339();
        let _ = writeln!(file, "[{ts}] PID={} {details}", std::process::id());
    }
}

pub fn report_fatal_startup_error(
    title: &str,
    details: &str,
    app_config_dir: Option<&Path>,
    desktop_name: &str,
) {
    append_startup_diagnostic_log(app_config_dir, &format!("{title}: {details}"));

    /* The suppression switch is a test/automation aid that only debug builds honour */
    if !is_interactive_default_desktop(desktop_name)
        || (cfg!(debug_assertions) && env::var("SAVETHEPLAN_SUPPRESS_ERROR_DIALOG").is_ok())
    {
        return;
    }

    let wide_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_body: Vec<u16> = details.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(wide_body.as_ptr()),
            PCWSTR(wide_title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn isolates_background_desktop_webview_profile_from_default_desktop() {
        let host = Path::new(r"C:\Users\Test\AppData\Local\com.savetheplan.local");
        assert_eq!(
            resolve_preferred_webview_data_dir_in(host, "Default"),
            host.join("EBWebView")
        );
        assert_eq!(
            resolve_preferred_webview_data_dir_in(host, "default"),
            host.join("EBWebView")
        );
        assert_eq!(
            resolve_preferred_webview_data_dir_in(host, "SandboxDesktop-01"),
            host.join("EBWebView_bg_sandboxdesktop_01")
        );
        assert_eq!(
            resolve_fallback_webview_data_dir_for_pid(host, 4242),
            host.join("EBWebView_session_4242")
        );
    }

    #[test]
    fn recovers_stale_dead_pid_lock_and_activates_live_same_desktop_instance() {
        let sandbox = env::temp_dir().join(format!("stp_inst_guard_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&sandbox).unwrap();

        /* 1. Seed a stale lockfile with an unused/dead PID */
        let stale_record = InstanceLockRecord {
            pid: u32::MAX - 17,
            port: 9,
            auth_token: "stale_token".to_string(),
            desktop_name: "Default".to_string(),
            executable_name: "savetheplan.exe".to_string(),
            started_at_ms: 100,
        };
        write_string_atomically(
            &sandbox.join(INSTANCE_LOCK_FILE_NAME),
            &serde_json::to_string_pretty(&stale_record).unwrap(),
        )
        .unwrap();

        let primary_outcome = acquire_instance_with_desktop(&sandbox, "Default").unwrap();
        let InstanceOutcome::Primary(primary_guard) = primary_outcome else {
            panic!("Expected Primary outcome when recovering stale dead PID lock");
        };

        let activations = Arc::new(AtomicUsize::new(0));
        let act_clone = Arc::clone(&activations);
        primary_guard.attach_command_handler(move |cmd| {
            if cmd == InstanceCommand::Activate {
                act_clone.fetch_add(1, Ordering::SeqCst);
            }
        });

        /* 2. Verify live second launch on Default desktop activates existing window */
        let simulated_second_pid = std::process::id().wrapping_add(1);
        let second_default =
            acquire_instance_for_caller(&sandbox, "Default", simulated_second_pid).unwrap();
        assert!(matches!(second_default, InstanceOutcome::ActivatedExisting));
        assert_eq!(activations.load(Ordering::SeqCst), 1);

        /* 3. Verify background desktop yields cleanly when Default desktop is active */
        let bg_outcome = acquire_instance_for_caller(
            &sandbox,
            "HiddenAgentDesktop",
            simulated_second_pid,
        )
        .unwrap();
        assert!(matches!(bg_outcome, InstanceOutcome::YieldToInteractive));

        /* 4. Releasing primary guard cleans up lockfile */
        primary_guard.release_lock_file();
        assert!(!sandbox.join(INSTANCE_LOCK_FILE_NAME).exists());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn interactive_desktop_evicts_graceful_background_desktop_listener() {
        let sandbox =
            env::temp_dir().join(format!("stp_inst_evict_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&sandbox).unwrap();

        let bg_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let bg_port = bg_listener.local_addr().unwrap().port();
        let bg_token = "0123456789abcdef0123456789abcdef".to_string();
        let expected_line = format!("SHUTDOWN {bg_token}");
        let shutdown_received = Arc::new(AtomicBool::new(false));
        let shutdown_clone = Arc::clone(&shutdown_received);

        /* The probe server answers exactly one connection, so a refused send that still
        connected would make the final well formed SHUTDOWN fail */
        let server_thread = thread::spawn(move || {
            if let Ok((mut stream, _)) = bg_listener.accept() {
                let mut line = String::new();
                let mut reader = BufReader::new(&stream);
                let _ = reader.read_line(&mut line);
                if line.trim() == expected_line {
                    shutdown_clone.store(true, Ordering::SeqCst);
                    let _ = stream.write_all(b"OK\n");
                }
            }
        });

        assert!(!send_instance_command(
            bg_port,
            "bg_secret_token\r\nQUIT",
            "SHUTDOWN"
        ));
        assert!(!send_instance_command(0, &bg_token, "SHUTDOWN"));
        assert!(send_instance_command(bg_port, &bg_token, "SHUTDOWN"));
        server_thread.join().unwrap();
        assert!(shutdown_received.load(Ordering::SeqCst));

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn trusts_only_own_executable_image_names_and_well_formed_tokens() {
        assert!(is_trusted_instance_image_name(
            "savetheplan.exe",
            "other.exe"
        ));
        assert!(is_trusted_instance_image_name("SaveThePlan.EXE", ""));
        assert!(is_trusted_instance_image_name(
            "SaveThePlan_Lib-0123.exe",
            "savetheplan_lib-0123.exe"
        ));
        assert!(!is_trusted_instance_image_name(
            "explorer.exe",
            "savetheplan.exe"
        ));
        assert!(!is_trusted_instance_image_name("explorer.exe", ""));
        assert!(!is_trusted_instance_image_name("", ""));
        assert!(!is_trusted_instance_image_name(
            "savetheplan.exe.bak",
            "savetheplan.exe"
        ));

        assert!(is_well_formed_auth_token(
            &Uuid::new_v4().simple().to_string()
        ));
        assert!(!is_well_formed_auth_token(""));
        assert!(!is_well_formed_auth_token("bg_secret_token"));
        assert!(!is_well_formed_auth_token(
            "0123456789abcdef0123456789abcde\n"
        ));
        assert!(!is_well_formed_auth_token(
            "0123456789abcdef0123456789abcdef0"
        ));
    }

    #[test]
    fn tampered_lock_file_never_signals_or_terminates_foreign_process() {
        struct KillOnDrop(std::process::Child);
        impl Drop for KillOnDrop {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        let sandbox = env::temp_dir().join(format!("stp_inst_foreign_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&sandbox).unwrap();

        /* 1. A live program that is not SaveThePlan, recorded in the lock file under its own name */
        let mut foreign = KillOnDrop(
            std::process::Command::new("ping.exe")
                .args(["-n", "60", "127.0.0.1"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("ping.exe ships with every Windows installation"),
        );
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        probe.set_nonblocking(true).unwrap();
        let tampered_record = InstanceLockRecord {
            pid: foreign.0.id(),
            port: probe.local_addr().unwrap().port(),
            auth_token: Uuid::new_v4().simple().to_string(),
            desktop_name: "Default".to_string(),
            executable_name: "PING.EXE".to_string(),
            started_at_ms: 100,
        };
        write_string_atomically(
            &sandbox.join(INSTANCE_LOCK_FILE_NAME),
            &serde_json::to_string_pretty(&tampered_record).unwrap(),
        )
        .unwrap();

        /* 2. The record is treated as stale: no handshake, no eviction, lock taken over */
        assert!(open_live_matching_instance(foreign.0.id()).is_none());
        let outcome = acquire_instance_with_desktop(&sandbox, "Default").unwrap();
        let InstanceOutcome::Primary(primary_guard) = outcome else {
            panic!("A lock naming a foreign program must never hand off or yield");
        };
        assert!(matches!(foreign.0.try_wait(), Ok(None)));
        assert!(matches!(
            probe.accept(),
            Err(ref err) if err.kind() == std::io::ErrorKind::WouldBlock
        ));

        primary_guard.release_lock_file();
        drop(primary_guard);
        drop(foreign);
        let _ = fs::remove_dir_all(&sandbox);
    }
}

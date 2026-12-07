// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Direct Win32 SetWindowDisplayAffinity and GetWindowDisplayAffinity bindings.

use core::ffi::c_void;
use thiserror::Error;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowDisplayAffinity, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_MONITOR,
    WDA_NONE, WINDOW_DISPLAY_AFFINITY,
};

#[derive(Debug, Error)]
pub enum ScreenSecurityError {
    #[error("Window handle cannot be zero or null")]
    InvalidWindowHandle,
    #[error("Win32 display affinity call failed: {0}")]
    Win32CallFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureProtectionStatus {
    pub is_protected: bool,
    pub raw_affinity: u32,
}

pub fn set_window_capture_protection(
    raw_hwnd: isize,
    enable_protection: bool,
) -> Result<CaptureProtectionStatus, ScreenSecurityError> {
    if raw_hwnd == 0 {
        return Err(ScreenSecurityError::InvalidWindowHandle);
    }

    let hwnd = HWND(raw_hwnd as *mut c_void);
    let target_affinity: WINDOW_DISPLAY_AFFINITY = if enable_protection {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };

    unsafe {
        SetWindowDisplayAffinity(hwnd, target_affinity)
            .map_err(|err| ScreenSecurityError::Win32CallFailed(err.to_string()))?;
    }

    get_window_capture_protection(raw_hwnd)
}

pub fn get_window_capture_protection(
    raw_hwnd: isize,
) -> Result<CaptureProtectionStatus, ScreenSecurityError> {
    if raw_hwnd == 0 {
        return Err(ScreenSecurityError::InvalidWindowHandle);
    }

    let hwnd = HWND(raw_hwnd as *mut c_void);
    let mut current_affinity: u32 = 0;

    unsafe {
        GetWindowDisplayAffinity(hwnd, &mut current_affinity)
            .map_err(|err| ScreenSecurityError::Win32CallFailed(err.to_string()))?;
    }

    let is_protected = current_affinity == WDA_EXCLUDEFROMCAPTURE.0
        || current_affinity == WDA_MONITOR.0;

    Ok(CaptureProtectionStatus {
        is_protected,
        raw_affinity: current_affinity,
    })
}

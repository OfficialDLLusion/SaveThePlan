// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Detects a locked Windows session (Win+L, lock screen after standby, secure desktop) without a
//! window message hook: while the session is locked, the input desktop is the Winlogon desktop,
//! which a normal user process cannot open.

use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_SWITCHDESKTOP,
};

/// True while this process can open the current input desktop, i.e. the user's own desktop is
/// shown. False while the session is locked or another secure desktop (lock screen, Ctrl+Alt+Del,
/// UAC prompt) is active. Needs no administrator rights.
pub fn is_input_desktop_accessible() -> bool {
    // SAFETY: OpenInputDesktop takes plain flag values and returns an owned desktop handle or an
    // error; no pointer is passed in. The handle is closed right below and never used otherwise.
    let opened =
        unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP) };
    match opened {
        Ok(handle) => {
            // SAFETY: `handle` was just returned by OpenInputDesktop and is closed exactly once.
            let _ = unsafe { CloseDesktop(handle) };
            true
        }
        Err(_) => false,
    }
}

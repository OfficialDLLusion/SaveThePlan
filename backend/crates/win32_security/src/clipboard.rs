// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Clears the Windows clipboard after a delay, but only if nothing new was copied in between.
//! The clipboard sequence number changes with every clipboard write by any application.

use crate::affinity::ScreenSecurityError;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard,
};

/// The current clipboard sequence number (0 when the window station has no access to it).
pub fn clipboard_sequence_number() -> u32 {
    // SAFETY: GetClipboardSequenceNumber takes no arguments and only reads a counter.
    unsafe { GetClipboardSequenceNumber() }
}

/// Empties the clipboard if its sequence number still equals `expected_sequence`. Returns
/// whether it was emptied. Content another application copied later is never touched.
pub fn clear_clipboard_if_unchanged(expected_sequence: u32) -> Result<bool, ScreenSecurityError> {
    if expected_sequence == 0 || clipboard_sequence_number() != expected_sequence {
        return Ok(false);
    }
    // SAFETY: OpenClipboard with no owner window is allowed for EmptyClipboard; the clipboard is
    // closed again on every path below before this function returns.
    unsafe { OpenClipboard(None) }
        .map_err(|err| ScreenSecurityError::Win32CallFailed(format!("OpenClipboard: {err}")))?;
    /* Checked again while the clipboard is open, so no other write can slip in between */
    let result = if clipboard_sequence_number() == expected_sequence {
        // SAFETY: the clipboard is open for this thread (OpenClipboard succeeded above).
        unsafe { EmptyClipboard() }
            .map(|()| true)
            .map_err(|err| ScreenSecurityError::Win32CallFailed(format!("EmptyClipboard: {err}")))
    } else {
        Ok(false)
    };
    // SAFETY: closes the clipboard this thread opened above.
    let _ = unsafe { CloseClipboard() };
    result
}

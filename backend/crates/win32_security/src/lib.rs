// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Isolated Windows screen capture protection, clipboard clearing and session lock detection crate.
//! This crate has zero filesystem or database dependencies and never accesses user vaults.

pub mod affinity;
pub mod clipboard;
pub mod session;

pub use affinity::{
    get_window_capture_protection, set_window_capture_protection, CaptureProtectionStatus,
    ScreenSecurityError,
};
pub use clipboard::{clear_clipboard_if_unchanged, clipboard_sequence_number};
pub use session::is_input_desktop_accessible;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_window_handle() {
        let set_err = set_window_capture_protection(0, true);
        assert!(matches!(
            set_err,
            Err(ScreenSecurityError::InvalidWindowHandle)
        ));

        let get_err = get_window_capture_protection(0);
        assert!(matches!(
            get_err,
            Err(ScreenSecurityError::InvalidWindowHandle)
        ));
    }
}

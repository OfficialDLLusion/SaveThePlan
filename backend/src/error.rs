// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Unified serializable error type for the SaveThePlan backend.

use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Local storage error: {0}")]
    Storage(String),
    #[error("Database error: {0}")]
    Database(String),
    #[error("Window security error: {0}")]
    Security(String),
    #[error("Decoy workspace error: {0}")]
    Sentinel(String),
    #[error("Validation error: {0}")]
    Validation(String),
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        Self::Storage(err.to_string())
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Database(err.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        Self::Storage(err.to_string())
    }
}

impl From<savetheplan_security::ScreenSecurityError> for AppError {
    fn from(err: savetheplan_security::ScreenSecurityError) -> Self {
        Self::Security(err.to_string())
    }
}

/* The path guard also checks the Local Vault, backup targets and the app data folder, so its
errors are neutral folder check failures, not decoy workspace errors */
impl From<savetheplan_sentinel::PathGuardError> for AppError {
    fn from(err: savetheplan_sentinel::PathGuardError) -> Self {
        Self::Validation(format!("Folder check failed: {err}"))
    }
}

/// Error for a folder that `ForbiddenRootGuard::validate_candidate` refused. Only a real overlap
/// with a protected folder is reported as an overlap: a folder that cannot be resolved (for
/// example on an unplugged drive or an offline share) or cannot be used at all (a drive or share
/// root, a relative path, a `\\?\` form without a drive or share or with a '.' or '..' name, a
/// stored path with leading or trailing blanks, or a folder name that Windows rewrites) gets its
/// own text, so the card of an unplugged backup target does not claim an overlap.
pub fn folder_guard_refusal(
    folder_label: &str,
    folder: &std::path::Path,
    err: &savetheplan_sentinel::PathGuardError,
) -> AppError {
    use savetheplan_sentinel::PathGuardError as Refusal;
    AppError::Validation(match err {
        Refusal::ExactProtectedMatch
        | Refusal::InsideProtectedDirectory
        | Refusal::ContainsProtectedDirectory => format!(
            "{folder_label} overlaps with a protected Local Vault, app data, Backup, or decoy AI agent workspace folder: {err}"
        ),
        Refusal::IoResolutionFailed(_) => format!(
            "{folder_label} {} cannot be resolved. Is the drive or share available? ({err})",
            folder.display()
        ),
        Refusal::EmptyOrInvalidPath
        | Refusal::UnsupportedPathPrefix
        | Refusal::RelativePathForbidden
        | Refusal::PaddedPath
        | Refusal::RewrittenFolderName
        | Refusal::VerbatimDotName
        | Refusal::ParentTraversalForbidden
        | Refusal::ShallowRootForbidden => {
            format!("{folder_label} {} cannot be used: {err}", folder.display())
        }
    })
}

impl From<savetheplan_sentinel::SentinelError> for AppError {
    fn from(err: savetheplan_sentinel::SentinelError) -> Self {
        Self::Sentinel(err.to_string())
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{folder_guard_refusal, AppError};
    use savetheplan_sentinel::PathGuardError;
    use std::path::Path;

    fn message(err: PathGuardError) -> String {
        match folder_guard_refusal("Backup target", Path::new(r"E:\STP"), &err) {
            AppError::Validation(msg) => msg,
            other => panic!("expected a validation error, got {other:?}"),
        }
    }

    #[test]
    fn only_real_overlaps_are_called_overlaps() {
        for overlap in [
            PathGuardError::ExactProtectedMatch,
            PathGuardError::InsideProtectedDirectory,
            PathGuardError::ContainsProtectedDirectory,
        ] {
            assert!(message(overlap).starts_with("Backup target overlaps with"));
        }

        let unplugged = message(PathGuardError::IoResolutionFailed(
            "Path has no valid root".to_string(),
        ));
        assert!(!unplugged.contains("overlaps"), "{unplugged}");
        assert!(
            unplugged.starts_with(r"Backup target E:\STP cannot be resolved"),
            "{unplugged}"
        );

        let root = message(PathGuardError::ShallowRootForbidden);
        assert!(!root.contains("overlaps"), "{root}");
        assert!(
            root.starts_with(r"Backup target E:\STP cannot be used"),
            "{root}"
        );

        for spelling in [
            PathGuardError::UnsupportedPathPrefix,
            PathGuardError::RelativePathForbidden,
        ] {
            let refused = message(spelling);
            assert!(!refused.contains("overlaps"), "{refused}");
            assert!(
                refused.starts_with(r"Backup target E:\STP cannot be used"),
                "{refused}"
            );
            assert!(refused.contains("Use a full path"), "{refused}");
        }

        let padded = message(PathGuardError::PaddedPath);
        assert!(!padded.contains("overlaps"), "{padded}");
        assert!(
            padded.starts_with(r"Backup target E:\STP cannot be used"),
            "{padded}"
        );
        assert!(padded.contains("leading or trailing blanks"), "{padded}");

        let rewritten = message(PathGuardError::RewrittenFolderName);
        assert!(!rewritten.contains("overlaps"), "{rewritten}");
        assert!(
            rewritten.starts_with(r"Backup target E:\STP cannot be used"),
            "{rewritten}"
        );
        assert!(
            rewritten.contains("ends with a dot or a space"),
            "{rewritten}"
        );

        let dotted = message(PathGuardError::VerbatimDotName);
        assert!(!dotted.contains("overlaps"), "{dotted}");
        assert!(
            dotted.starts_with(r"Backup target E:\STP cannot be used"),
            "{dotted}"
        );
        assert!(dotted.contains("which Windows cannot open"), "{dotted}");
    }
}

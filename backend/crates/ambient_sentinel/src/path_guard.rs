// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Windows path normalization and the containment guard that keeps the Local Vault, the app
//! data folder, backup targets and decoy workspaces from overlapping each other.

use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PathGuardError {
    #[error("Path cannot be empty or contain null characters")]
    EmptyOrInvalidPath,
    #[error(
        r"Path uses a \\?\, \??\ or \\.\ form without a drive letter or network share, such as \\?\Volume{{...}}. Use a full path on a drive such as D:\Folder or on a network share such as \\server\share\Folder"
    )]
    UnsupportedPathPrefix,
    #[error(
        r"Path is not a full path. Use a full path on a drive such as D:\Folder or on a network share such as \\server\share\Folder"
    )]
    RelativePathForbidden,
    #[error(
        "Path starts or ends with a space or another blank character. Use the folder path without leading or trailing blanks"
    )]
    PaddedPath,
    #[error(
        "Path contains a folder name that is '.' or '..' or ends with a dot or a space, which Windows opens as another folder. Use the folder names without them"
    )]
    RewrittenFolderName,
    #[error(
        r"Path uses a \\?\ or \??\ form with a '.', '..' or empty folder name, which Windows cannot open. Use the full path without the \\?\ prefix, such as D:\Folder"
    )]
    VerbatimDotName,
    #[error("Path resolution failed: {0}")]
    IoResolutionFailed(String),
    #[error("Path cannot contain parent directory traversal segments in uncreated tail")]
    ParentTraversalForbidden,
    #[error("Folder is too shallow: a drive or share root cannot be used")]
    ShallowRootForbidden,
    #[error("Folder is a protected Local Vault, app data, backup or decoy workspace folder")]
    ExactProtectedMatch,
    #[error(
        "Folder is inside a protected Local Vault, app data, backup or decoy workspace folder"
    )]
    InsideProtectedDirectory,
    #[error("Folder contains a protected Local Vault, app data, backup or decoy workspace folder")]
    ContainsProtectedDirectory,
}

impl PathGuardError {
    /// True when the spelling itself is refused, not the folder it names: a relative path, a
    /// `\\?\`, `\??\` or `\\.\` form without a drive or share, a `\\?\` or `\??\` form with a name
    /// Windows cannot open, or leading or trailing blanks. A stored entry spelled so can only be
    /// changed, deleted or dropped from its list.
    pub fn is_refused_spelling(&self) -> bool {
        matches!(
            self,
            Self::UnsupportedPathPrefix
                | Self::RelativePathForbidden
                | Self::PaddedPath
                | Self::VerbatimDotName
        )
    }
}

#[derive(Debug, Clone)]
pub struct ForbiddenRootGuard {
    protected_keys: Vec<String>,
}

impl ForbiddenRootGuard {
    pub fn new(protected_paths: &[PathBuf]) -> Result<Self, PathGuardError> {
        let mut protected_keys = Vec::with_capacity(protected_paths.len());
        for path in protected_paths {
            ensure_unpadded_path(path)?;
            let key = normalize_windows_path(path)?;
            if !protected_keys.contains(&key) {
                protected_keys.push(key);
            }
        }
        Ok(Self { protected_keys })
    }

    pub fn protected_keys(&self) -> &[String] {
        &self.protected_keys
    }

    pub fn validate_candidate(&self, candidate_dir: &Path) -> Result<String, PathGuardError> {
        ensure_unpadded_path(candidate_dir)?;
        /* A relative path names another folder whenever the app starts in another working
         * directory, so it is refused before the file system is touched */
        if !Path::new(&spelled_path(candidate_dir)?).is_absolute() {
            return Err(PathGuardError::RelativePathForbidden);
        }
        let candidate_key = normalize_windows_path(candidate_dir)?;

        if is_shallow_drive_or_share_root(&candidate_key) {
            return Err(PathGuardError::ShallowRootForbidden);
        }

        for protected in &self.protected_keys {
            if &candidate_key == protected {
                return Err(PathGuardError::ExactProtectedMatch);
            }
            if is_strict_child_key(&candidate_key, protected) {
                return Err(PathGuardError::InsideProtectedDirectory);
            }
            if is_strict_child_key(protected, &candidate_key) {
                return Err(PathGuardError::ContainsProtectedDirectory);
            }
        }

        Ok(candidate_key)
    }

    /// `validate_candidate` for a folder that is chosen now (a new decoy workspace or backup
    /// folder), whose folder names must also be plain (`ensure_plain_folder_names`).
    pub fn validate_new_folder(&self, candidate_dir: &Path) -> Result<String, PathGuardError> {
        let candidate_key = self.validate_candidate(candidate_dir)?;
        ensure_plain_folder_names(candidate_dir)?;
        Ok(candidate_key)
    }
}

/// Key of `raw_path` for overlap checks: the folder the file APIs open for this spelling, its
/// deepest existing ancestor resolved by the file system, the missing tail appended, ASCII upper
/// case. Every spelling other than `\\?\` or `\??\` first goes through GetFullPathNameW, as every
/// open of it does (`opened_by_windows`): a relative path is resolved against the working
/// directory, '.' and '..' are collapsed, a name that ends in a single dot loses it when another
/// name follows, and the last name loses all of its trailing dots and spaces. That result, like a
/// `\\?\` or `\??\` spelling, which Windows opens as spelled, is only accepted on a drive
/// (`\\?\C:\...`) or a share (`\\?\UNC\server\share\...`) and is resolved with its literal names,
/// so no name is rewritten a second time while the missing tail is walked up. The key has the form
/// of a plain path and is the same for every spelling that opens the same folder.
pub fn normalize_windows_path(raw_path: &Path) -> Result<String, PathGuardError> {
    let spelled = spelled_path(raw_path)?;
    let opened = if is_verbatim_spelling(raw_path) {
        verbatim_form(&spelled)
    } else {
        opened_by_windows(raw_path)?
    };

    let resolved_buf = resolve_deepest_existing_ancestor(&opened)?;
    canonical_key_from_resolved_path(&resolved_buf)
}

/* The \\?\ form of the folder that an open of the non-verbatim `raw_path` reaches: GetFullPathNameW
 * of the spelling as stored, read literally. A //?/ or \\.\ spelling is a device path there, whose
 * root is its four character prefix, so a '..' in it can remove the drive or share name, and a
 * \\.\ result names the same object as its \\?\ form (std's long path handling turns one into the
 * other). A result without a drive or share, such as \\?\Volume{...}\x reached through
 * //?/C:/../Volume{...}/x, is refused like such a \\?\ spelling */
/* std::path::absolute is stable since Rust 1.79; tauri 2.12 already requires Rust 1.90 */
#[allow(clippy::incompatible_msrv)]
fn opened_by_windows(raw_path: &Path) -> Result<PathBuf, PathGuardError> {
    let stored = raw_path
        .to_str()
        .ok_or(PathGuardError::EmptyOrInvalidPath)?
        .trim();
    let absolute = std::path::absolute(stored)
        .map_err(|err| PathGuardError::IoResolutionFailed(err.to_string()))?;
    let text = absolute
        .to_str()
        .ok_or(PathGuardError::EmptyOrInvalidPath)?;
    let literal = match text.strip_prefix(r"\\.\") {
        Some(device) => strip_extended_win32_prefix(&format!(r"\\?\{device}"))?,
        None => strip_extended_win32_prefix(text)?,
    };
    if is_drive_path(&literal) || is_share_path(&literal) {
        Ok(verbatim_form(&literal))
    } else {
        /* A server without a share is resolved as Windows returned it, and refused there */
        Ok(absolute)
    }
}

/* The \\?\ form of a drive path (X:\...) or a share (\\server\share...), which the file APIs open
 * as spelled */
fn verbatim_form(spelled: &str) -> PathBuf {
    PathBuf::from(match spelled.strip_prefix(r"\\") {
        Some(share) => format!(r"\\?\UNC\{share}"),
        None => format!(r"\\?\{spelled}"),
    })
}

/// Refuses a path that starts or ends with a character `str::trim` removes (a space, a no-break
/// space, an ideographic space, ...). Keys are built from the trimmed spelling, while the file
/// APIs use the path as stored and Windows keeps most of these characters in folder names, so the
/// guard would judge another folder than the one that is written. Every input field trims what
/// the user types, so only a hand edited stored path can carry them.
pub fn ensure_unpadded_path(path: &Path) -> Result<(), PathGuardError> {
    match path.to_str() {
        Some(raw) if raw != raw.trim() => Err(PathGuardError::PaddedPath),
        _ => Ok(()),
    }
}

/// Refuses a path in which a folder name after the drive or share is `.` or `..` or ends with a
/// dot or a space. Windows collapses `.` and `..`, drops all trailing dots and spaces of the last
/// name of a path, but of a name that another name follows only a single trailing dot (a name
/// ending in two or more dots keeps them, and so do its trailing spaces), so the folder that such a
/// name creates and the folder that the files below it are written to can differ. Checked wherever
/// a new folder is chosen; stored entries are not, so they stay usable and removable.
pub fn ensure_plain_folder_names(path: &Path) -> Result<(), PathGuardError> {
    let spelled = spelled_path(path)?;
    /* Skips the drive, or the empty names before a share and the server and share names */
    let root_names = if spelled.starts_with(r"\\") {
        4
    } else {
        usize::from(is_drive_path(&spelled))
    };
    let rewritten = spelled
        .split('\\')
        .skip(root_names)
        .any(|name| name.ends_with('.') || name.ends_with(' '));
    if rewritten {
        return Err(PathGuardError::RewrittenFolderName);
    }
    Ok(())
}

/// True for a `\\?\` or `\??\` spelling, which the file APIs pass on unchanged. Windows normalizes
/// a `//?/` spelling first, as a device path whose root is its four character prefix.
pub fn is_verbatim_spelling(path: &Path) -> bool {
    path.to_str().map(str::trim).is_some_and(is_verbatim_text)
}

fn is_verbatim_text(raw: &str) -> bool {
    raw.starts_with(r"\\?\") || raw.starts_with(r"\??\")
}

/* The trimmed path with '\' separators and without a \\?\ or \??\ prefix */
fn spelled_path(raw_path: &Path) -> Result<String, PathGuardError> {
    let raw_str = raw_path
        .to_str()
        .ok_or(PathGuardError::EmptyOrInvalidPath)?
        .trim();

    if raw_str.is_empty() || raw_str.contains('\0') {
        return Err(PathGuardError::EmptyOrInvalidPath);
    }

    strip_extended_win32_prefix(raw_str)
}

/* Forms such as \\?\Volume{...}\ or \\?\GLOBALROOT\Device\HarddiskVolume1\ reach a real folder
 * through the file APIs, but without their prefix they would read as a relative path and be
 * judged against the working directory, so the prefix is only accepted in front of a drive path
 * (\\?\X:\...) or a share (\\?\UNC\server\share...) */
fn strip_extended_win32_prefix(input: &str) -> Result<String, PathGuardError> {
    let unified = input.replace('/', r"\");
    let upper = unified.to_ascii_uppercase();

    let stripped = if upper.starts_with(r"\\?\UNC\") || upper.starts_with(r"\??\UNC\") {
        Some(format!(r"\\{}", &unified[8..])).filter(|share| is_share_path(share))
    } else if upper.starts_with(r"\\?\") || upper.starts_with(r"\??\") {
        Some(unified[4..].to_string()).filter(|drive| is_drive_path(drive))
    } else {
        return Ok(unified);
    };
    let stripped = stripped.ok_or(PathGuardError::UnsupportedPathPrefix)?;
    /* Windows passes a \\?\ or \??\ path on as spelled, and no file system opens a '.', '..' or
     * empty name in it; a //?/ path is normalized first (normalize_windows_path judges the result) */
    if is_verbatim_text(input) && has_unopenable_name(&stripped) {
        return Err(PathGuardError::VerbatimDotName);
    }
    Ok(stripped)
}

/* A '.', '..' or empty name after the drive of a spelled path, or in the server, share and
 * folder names of a share; the empty name that a trailing separator leaves is no name */
fn has_unopenable_name(spelled: &str) -> bool {
    let root_names = if spelled.starts_with(r"\\") { 2 } else { 1 };
    let names: Vec<&str> = spelled.split('\\').skip(root_names).collect();
    names.iter().enumerate().any(|(index, name)| {
        matches!(*name, "." | "..") || (name.is_empty() && index + 1 != names.len())
    })
}

/* X:\ and anything after it */
fn is_drive_path(spelled: &str) -> bool {
    matches!(spelled.as_bytes(), [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic())
}

/* \\server\share and anything after it; a server named ? or . would make it another \\?\ or
 * \\.\ path */
fn is_share_path(spelled: &str) -> bool {
    let Some(rest) = spelled.strip_prefix(r"\\") else {
        return false;
    };
    let mut names = rest.split('\\');
    let server = names.next().unwrap_or_default();
    let share = names.next().unwrap_or_default();
    !server.is_empty() && !share.is_empty() && server != "?" && server != "."
}

fn resolve_deepest_existing_ancestor(path: &Path) -> Result<PathBuf, PathGuardError> {
    let mut current = path.to_path_buf();
    let mut missing_segments: Vec<String> = Vec::new();

    loop {
        if current.exists() {
            let canonical_existing = fs::canonicalize(&current)
                .map_err(|err| PathGuardError::IoResolutionFailed(err.to_string()))?;

            let mut final_buf = canonical_existing;
            while let Some(segment) = missing_segments.pop() {
                if segment == "." {
                    continue;
                }
                if segment == ".." {
                    return Err(PathGuardError::ParentTraversalForbidden);
                }
                final_buf.push(segment);
            }
            return Ok(final_buf);
        }

        let file_name = match current.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => {
                return Err(PathGuardError::IoResolutionFailed(
                    "Path has no valid root".to_string(),
                ));
            }
        };

        missing_segments.push(file_name);
        match current.parent() {
            Some(parent) => current = parent.to_path_buf(),
            None => {
                return Err(PathGuardError::IoResolutionFailed(
                    "Unable to resolve path root".to_string(),
                ));
            }
        }
    }
}

fn canonical_key_from_resolved_path(resolved_path: &Path) -> Result<String, PathGuardError> {
    let raw_str = resolved_path.to_string_lossy();
    let stripped = strip_extended_win32_prefix(&raw_str)?;
    let path = Path::new(&stripped);

    let mut prefix_part: Option<String> = None;
    let mut normal_components: Vec<String> = Vec::new();

    for comp in path.components() {
        match comp {
            Component::Prefix(prefix_comp) => {
                match prefix_comp.kind() {
                    Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                        let upper = (letter as char).to_ascii_uppercase();
                        prefix_part = Some(format!("{upper}:"));
                    }
                    Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
                        let s = server.to_string_lossy().to_ascii_uppercase();
                        let sh = share.to_string_lossy().to_ascii_uppercase();
                        prefix_part = Some(format!(r"\\{s}\{sh}"));
                    }
                    Prefix::DeviceNS(_) => {
                        return Err(PathGuardError::EmptyOrInvalidPath);
                    }
                    Prefix::Verbatim(_) => {
                        return Err(PathGuardError::UnsupportedPathPrefix);
                    }
                }
            }
            Component::RootDir => {}
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(PathGuardError::ParentTraversalForbidden);
            }
            Component::Normal(os_str) => {
                let name = os_str.to_string_lossy().to_ascii_uppercase();
                normal_components.push(name);
            }
        }
    }

    let root_str = match prefix_part {
        Some(p) => p,
        None => {
            return Err(PathGuardError::EmptyOrInvalidPath);
        }
    };

    if normal_components.is_empty() {
        if root_str.starts_with(r"\\") {
            Ok(root_str)
        } else {
            Ok(format!(r"{root_str}\"))
        }
    } else {
        let joined = normal_components.join(r"\");
        if root_str.ends_with(r"\") {
            Ok(format!("{root_str}{joined}"))
        } else {
            Ok(format!(r"{root_str}\{joined}"))
        }
    }
}

fn is_shallow_drive_or_share_root(canonical_key: &str) -> bool {
    let trimmed = canonical_key.trim_end_matches('\\');

    if trimmed.len() == 2 && trimmed.ends_with(':') {
        return true;
    }

    if trimmed.starts_with(r"\\") {
        let parts: Vec<&str> = trimmed
            .split('\\')
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() <= 2 {
            return true;
        }
    }

    false
}

fn is_strict_child_key(candidate: &str, parent: &str) -> bool {
    let cand_norm = candidate.trim_end_matches('\\');
    let parent_norm = parent.trim_end_matches('\\');

    if cand_norm == parent_norm {
        return false;
    }

    if cand_norm.starts_with(parent_norm) {
        let remainder = &cand_norm[parent_norm.len()..];
        return remainder.starts_with('\\');
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    /* Removes a test folder also when an assertion fails. A folder whose name Windows rewrites is
     * only reachable through a \\?\ spelling, so pass that one */
    #[cfg(windows)]
    struct RemoveOnDrop(PathBuf);

    #[cfg(windows)]
    impl Drop for RemoveOnDrop {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn normalizes_case_and_slashes() {
        let p1 = Path::new("C:/Users/Public/NodeA");
        let p2 = Path::new(r"c:\users\public\nodea\");
        let k1 = normalize_windows_path(p1).expect("Normalize failed");
        let k2 = normalize_windows_path(p2).expect("Normalize failed");
        assert_eq!(k1, k2);
        assert_eq!(k1, r"C:\USERS\PUBLIC\NODEA");
    }

    #[test]
    fn rejects_shallow_drive_root() {
        let guard = ForbiddenRootGuard::new(&[]).expect("Guard creation failed");
        let root = Path::new("C:/");
        let err = guard.validate_candidate(root).unwrap_err();
        assert_eq!(err, PathGuardError::ShallowRootForbidden);
    }

    #[test]
    fn rejects_protected_match_and_children() {
        let vault_root = PathBuf::from("C:/Users/Public/MyVault");
        let guard = ForbiddenRootGuard::new(&[vault_root]).expect("Guard creation failed");

        let candidate_exact = Path::new("c:/users/public/myvault");
        assert_eq!(
            guard.validate_candidate(candidate_exact).unwrap_err(),
            PathGuardError::ExactProtectedMatch
        );

        let candidate_child = Path::new("c:/users/public/myvault/subdir");
        assert_eq!(
            guard.validate_candidate(candidate_child).unwrap_err(),
            PathGuardError::InsideProtectedDirectory
        );

        let candidate_parent = Path::new("c:/users/public");
        assert_eq!(
            guard.validate_candidate(candidate_parent).unwrap_err(),
            PathGuardError::ContainsProtectedDirectory
        );
    }

    /* A guard that protects nothing and one that protects the working directory itself: the
     * refusals below must not depend on where the tests run */
    fn guards_with_and_without_the_working_directory() -> [ForbiddenRootGuard; 2] {
        let cwd = env::current_dir().expect("No working directory");
        [
            ForbiddenRootGuard::new(&[]).expect("Guard creation failed"),
            ForbiddenRootGuard::new(&[cwd]).expect("Guard creation failed"),
        ]
    }

    #[test]
    fn refuses_verbatim_paths_without_a_drive_or_share() {
        for spelling in [
            r"\\?\Volume{12345678-1234-1234-1234-123456789abc}\Vault\x",
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\Vault\x",
            r"\??\Volume{12345678-1234-1234-1234-123456789abc}\Vault\x",
            "//?/GLOBALROOT/Device/HarddiskVolume1/Vault/x",
            r"\\?\GLOBALROOT\??\C:\Vault\x",
            r"\\?\UNC\?\C:\Vault\x",
            r"\\?\UNC\server",
            r"\\?\C:",
            r"\\?\",
        ] {
            let path = Path::new(spelling);
            assert_eq!(
                normalize_windows_path(path),
                Err(PathGuardError::UnsupportedPathPrefix),
                "{spelling}"
            );
            for guard in guards_with_and_without_the_working_directory() {
                assert_eq!(
                    guard.validate_candidate(path),
                    Err(PathGuardError::UnsupportedPathPrefix),
                    "{spelling}"
                );
            }
        }
    }

    #[test]
    fn refuses_relative_candidates() {
        for spelling in [
            "Vault",
            r"Vault\x",
            r".\Vault",
            r"..\Vault",
            r"\Vault\x",
            "C:Vault",
            "C:",
        ] {
            for guard in guards_with_and_without_the_working_directory() {
                assert_eq!(
                    guard.validate_candidate(Path::new(spelling)),
                    Err(PathGuardError::RelativePathForbidden),
                    "{spelling}"
                );
            }
        }
    }

    #[test]
    fn refuses_paths_with_leading_or_trailing_blanks() {
        for spelling in [
            r" D:\Data\x",
            r"D:\Data\x ",
            "D:\\Data\\x\u{a0}",
            "\u{3000}D:\\Data\\x",
            "\tD:\\Data\\x",
            r"\\?\D:\Data\x ",
        ] {
            let path = Path::new(spelling);
            assert_eq!(
                ensure_unpadded_path(path),
                Err(PathGuardError::PaddedPath),
                "{spelling:?}"
            );
            assert_eq!(
                ForbiddenRootGuard::new(&[path.to_path_buf()]).map(|_| ()),
                Err(PathGuardError::PaddedPath),
                "{spelling:?}"
            );
            for guard in guards_with_and_without_the_working_directory() {
                assert_eq!(
                    guard.validate_candidate(path),
                    Err(PathGuardError::PaddedPath),
                    "{spelling:?}"
                );
            }
        }
        /* Blanks inside a name are no padding */
        assert_eq!(ensure_unpadded_path(Path::new(r"D:\My Data\x")), Ok(()));
    }

    #[test]
    fn verbatim_drive_and_share_paths_keep_the_keys_of_their_plain_forms() {
        /* The key of a share is resolved from the same spelling as its plain form, so equal
         * spellings prove equal keys without any network access */
        let plain_share = spelled_path(Path::new(r"\\Server\Share\Backups"));
        assert_eq!(plain_share.as_deref(), Ok(r"\\Server\Share\Backups"));
        for verbatim in [
            r"\\?\UNC\Server\Share\Backups",
            r"\??\unc\Server\Share\Backups",
            "//?/UNC/Server/Share/Backups",
        ] {
            assert_eq!(spelled_path(Path::new(verbatim)), plain_share, "{verbatim}");
        }

        let plain = env::temp_dir().join("stp_guard_v").join("Backups");
        let text = plain
            .to_str()
            .expect("Temp folder is not Unicode")
            .to_string();
        if !is_drive_path(&text) {
            eprintln!(
                "Skipping the verbatim drive checks because the temp folder is not on a drive"
            );
            return;
        }
        let guard = ForbiddenRootGuard::new(&[]).expect("Guard creation failed");
        let expected = guard
            .validate_candidate(&plain)
            .expect("Plain spelling refused");
        for verbatim in [
            format!(r"\\?\{text}"),
            format!(r"\??\{text}"),
            format!("//?/{}", text.replace('\\', "/")),
        ] {
            let path = Path::new(&verbatim);
            assert_eq!(
                normalize_windows_path(path).as_ref(),
                Ok(&expected),
                "{verbatim}"
            );
            assert_eq!(
                guard.validate_candidate(path).as_ref(),
                Ok(&expected),
                "{verbatim}"
            );
        }

        let protected = ForbiddenRootGuard::new(&[plain]).expect("Guard creation failed");
        assert_eq!(
            protected.validate_candidate(Path::new(&format!(r"\\?\{text}\Sub"))),
            Err(PathGuardError::InsideProtectedDirectory)
        );
    }

    #[test]
    fn new_folders_need_plain_folder_names() {
        for spelling in [
            r"D:\Lab.",
            r"D:\Lab..",
            r"D:\Lab.\x",
            r"D:\Lab \x",
            r"D:\Lab .\x",
            r"D:\.\x",
            r"D:\..\x",
            r"D:\Lab\.",
            "D:/Lab./x",
            r"\\Server\Share\Lab.",
            r"\\?\D:\Lab.",
            r"\\?\UNC\Server\Share\x.\y",
        ] {
            assert_eq!(
                ensure_plain_folder_names(Path::new(spelling)),
                Err(PathGuardError::RewrittenFolderName),
                "{spelling}"
            );
        }
        for spelling in [
            r"D:\Lab",
            r"D:\Lab\",
            r"D:\Lab.v2\x",
            r"D:\My Lab\x",
            r"D:\.config\x",
            r"\\Server\Share\x",
            r"\\?\D:\Lab",
        ] {
            assert_eq!(
                ensure_plain_folder_names(Path::new(spelling)),
                Ok(()),
                "{spelling}"
            );
        }

        let base = env::temp_dir().join("stp_guard_plain");
        if !is_drive_path(base.to_str().expect("Temp folder is not Unicode")) {
            eprintln!("Skipping the guard checks because the temp folder is not on a drive");
            return;
        }
        let guard = ForbiddenRootGuard::new(&[]).expect("Guard creation failed");
        let plain = guard
            .validate_candidate(&base.join("Lab"))
            .expect("Plain name refused");
        assert_eq!(guard.validate_new_folder(&base.join("Lab")), Ok(plain));
        for name in ["Lab.", "Lab..", r"Lab .\x", r"Lab \x"] {
            assert_eq!(
                guard.validate_new_folder(&base.join(name)),
                Err(PathGuardError::RewrittenFolderName),
                "{name}"
            );
            /* A stored folder is only checked by validate_candidate, so it stays usable */
            assert!(guard.validate_candidate(&base.join(name)).is_ok(), "{name}");
        }
        /* An overlap is still reported as one */
        let protected =
            ForbiddenRootGuard::new(std::slice::from_ref(&base)).expect("Guard creation failed");
        assert_eq!(
            protected.validate_new_folder(&base.join("Lab.")),
            Err(PathGuardError::InsideProtectedDirectory)
        );
    }

    /* Windows opens a \\?\ path as spelled, so a folder made through one can carry a name that
     * the plain spelling of the same path never reaches */
    #[cfg(windows)]
    #[test]
    fn verbatim_paths_are_judged_by_their_literal_names() {
        let base = env::temp_dir().join("stp_guard_literal");
        let text = base
            .to_str()
            .expect("Temp folder is not Unicode")
            .to_string();
        if !is_drive_path(&text) {
            eprintln!("Skipping the literal name checks because the temp folder is not on a drive");
            return;
        }
        let verbatim_base = PathBuf::from(format!(r"\\?\{text}"));
        let _ = fs::remove_dir_all(&verbatim_base);
        let _cleanup = RemoveOnDrop(verbatim_base.clone());
        let dotted_vault = verbatim_base.join("Vault.");
        fs::create_dir_all(dotted_vault.join("projects")).expect("Dotted folder failed");
        fs::create_dir_all(base.join("Vault")).expect("Plain folder failed");

        let dotted_key = normalize_windows_path(&dotted_vault).expect("Dotted key failed");
        assert!(
            dotted_key.ends_with(r"\STP_GUARD_LITERAL\VAULT."),
            "{dotted_key}"
        );
        let plain_key = normalize_windows_path(&base.join("Vault")).expect("Plain key failed");
        assert!(
            plain_key.ends_with(r"\STP_GUARD_LITERAL\VAULT"),
            "{plain_key}"
        );

        let guard = ForbiddenRootGuard::new(std::slice::from_ref(&dotted_vault))
            .expect("Guard creation failed");
        assert_eq!(guard.protected_keys(), [dotted_key.clone()].as_slice());
        for inside in [dotted_vault.join("projects"), dotted_vault.join("New")] {
            assert_eq!(
                guard.validate_candidate(&inside),
                Err(PathGuardError::InsideProtectedDirectory),
                "{}",
                inside.display()
            );
        }
        /* No plain spelling reaches the literal Vault.: Windows opens Vault.\projects as
         * Vault\projects */
        let plain_projects = guard
            .validate_candidate(&base.join("Vault.").join("projects"))
            .expect("Plain spelling refused");
        assert!(
            plain_projects.ends_with(r"\STP_GUARD_LITERAL\VAULT\PROJECTS"),
            "{plain_projects}"
        );
        assert_eq!(
            guard.validate_candidate(&base.join("Vault")),
            Ok(plain_key.clone())
        );

        let plain_guard =
            ForbiddenRootGuard::new(&[base.join("Vault")]).expect("Guard creation failed");
        assert_eq!(
            plain_guard.validate_candidate(&dotted_vault),
            Ok(dotted_key)
        );
        assert_eq!(
            plain_guard.validate_candidate(&base.join("Vault").join("New")),
            Err(PathGuardError::InsideProtectedDirectory)
        );
    }

    #[test]
    fn verbatim_paths_with_names_windows_cannot_open_are_refused() {
        for spelling in [
            r"\\?\D:\Decoys\..\Lab",
            r"\??\D:\Decoys\.\Lab",
            r"\\?\D:\Decoys\\Lab",
            r"\\?\D:\Lab\..",
            r"\\?\UNC\Server\Share\..\Lab",
            r"\\?\UNC\Server\..\Lab",
            r"\??\UNC\..\Share\Lab",
        ] {
            let path = Path::new(spelling);
            assert_eq!(
                spelled_path(path),
                Err(PathGuardError::VerbatimDotName),
                "{spelling}"
            );
            assert_eq!(
                normalize_windows_path(path),
                Err(PathGuardError::VerbatimDotName),
                "{spelling}"
            );
            assert_eq!(
                ForbiddenRootGuard::new(&[path.to_path_buf()]).map(|_| ()),
                Err(PathGuardError::VerbatimDotName),
                "{spelling}"
            );
            for guard in guards_with_and_without_the_working_directory() {
                assert_eq!(
                    guard.validate_candidate(path),
                    Err(PathGuardError::VerbatimDotName),
                    "{spelling}"
                );
            }
        }
        assert!(PathGuardError::VerbatimDotName.is_refused_spelling());

        /* Windows normalizes a plain or //?/ spelling, and a trailing separator leaves no name */
        for spelling in [
            r"D:\Decoys\..\Lab",
            "//?/D:/Decoys/../Lab",
            r"\\?\D:\Lab\",
            r"\\?\D:\",
            r"\\?\UNC\Server\Share\",
        ] {
            assert!(spelled_path(Path::new(spelling)).is_ok(), "{spelling}");
        }
    }

    /* The key is the folder that Windows opens for a spelling, also where nothing exists yet */
    #[cfg(windows)]
    #[test]
    fn plain_paths_are_judged_as_windows_opens_them() {
        let base = env::temp_dir().join("stp_guard_opened");
        let text = base
            .to_str()
            .expect("Temp folder is not Unicode")
            .to_string();
        if !is_drive_path(&text) {
            eprintln!(
                "Skipping the opened folder checks because the temp folder is not on a drive"
            );
            return;
        }
        let _ = fs::remove_dir_all(&base);
        let _cleanup = RemoveOnDrop(PathBuf::from(format!(r"\\?\{text}")));
        fs::create_dir_all(base.join("D")).expect("Folder failed");
        let key = |path: PathBuf| normalize_windows_path(&path).expect("Key failed");

        /* The last name loses its trailing dots, a name that another name follows a single
         * trailing dot, and '..' is collapsed */
        assert_eq!(key(base.join("Stick.")), key(base.join("Stick")));
        assert_eq!(key(base.join("Stick..")), key(base.join("Stick")));
        assert_eq!(
            key(base.join("Lab.").join("x")),
            key(base.join("Lab").join("x"))
        );
        assert_eq!(
            key(base.join("Sub").join("..").join("x")),
            key(base.join("x"))
        );
        /* A name ending in two dots is kept when another name follows, also beside an existing
         * folder of the bare name, which the walk up to an existing folder must not reach */
        let kept = key(base.join("D..").join("x"));
        assert!(kept.ends_with(r"\STP_GUARD_OPENED\D..\X"), "{kept}");

        /* A //?/ or \\.\ spelling is read the same way, and its result as spelled */
        let slashed = text.replace('\\', "/");
        for device in [format!("//?/{slashed}/D../x"), format!(r"\\.\{text}\D..\x")] {
            assert_eq!(key(PathBuf::from(&device)), kept, "{device}");
        }
        assert_eq!(
            key(PathBuf::from(format!(r"\\.\{text}\Sub\..\x"))),
            key(base.join("x"))
        );

        /* So a stored Stick. that does not exist yet overlaps a protected Stick */
        let guard = ForbiddenRootGuard::new(&[base.join("Stick")]).expect("Guard creation failed");
        assert_eq!(
            guard.validate_candidate(&base.join("Stick.")),
            Err(PathGuardError::ExactProtectedMatch)
        );
        assert_eq!(
            guard.validate_candidate(&base.join("Stick.").join("x")),
            Err(PathGuardError::InsideProtectedDirectory)
        );
    }

    /* Windows reads a //?/ or \\.\ spelling as a device path whose root is its four character
     * prefix, so a '..' in it can remove the drive letter; what remains names no drive or share */
    #[cfg(windows)]
    #[test]
    fn device_spellings_are_judged_by_the_folder_windows_opens() {
        for spelling in [
            "//?/C:/../Volume{00000000-0000-0000-0000-000000000000}/Vault",
            r"\\?/C:\..\Volume{00000000-0000-0000-0000-000000000000}\Vault",
            r"\\.\C:\..\Volume{00000000-0000-0000-0000-000000000000}\Vault",
            r"\\.\Volume{00000000-0000-0000-0000-000000000000}\Vault",
            r"\\.\CON",
        ] {
            let path = Path::new(spelling);
            assert_eq!(
                normalize_windows_path(path),
                Err(PathGuardError::UnsupportedPathPrefix),
                "{spelling}"
            );
            assert_eq!(
                ForbiddenRootGuard::new(&[path.to_path_buf()]).map(|_| ()),
                Err(PathGuardError::UnsupportedPathPrefix),
                "{spelling}"
            );
            for guard in guards_with_and_without_the_working_directory() {
                assert_eq!(
                    guard.validate_candidate(path),
                    Err(PathGuardError::UnsupportedPathPrefix),
                    "{spelling}"
                );
            }
        }

        /* A device spelling of a drive path names that drive path */
        let plain = env::temp_dir().join("stp_guard_device").join("Backups");
        let text = plain
            .to_str()
            .expect("Temp folder is not Unicode")
            .to_string();
        if !is_drive_path(&text) {
            eprintln!("Skipping the device path checks because the temp folder is not on a drive");
            return;
        }
        let expected = normalize_windows_path(&plain).expect("Plain spelling refused");
        for device in [
            format!(r"\\.\{text}"),
            format!(r"\\.\{text}\Sub\.."),
            format!("//?/{}/Sub/..", text.replace('\\', "/")),
        ] {
            assert_eq!(
                normalize_windows_path(Path::new(&device)).as_ref(),
                Ok(&expected),
                "{device}"
            );
        }
    }
}

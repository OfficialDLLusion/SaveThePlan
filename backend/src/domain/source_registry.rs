// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Registry of local source files the user explicitly chose in this session: files returned by
//! the native file or image picker and files dropped onto a SaveThePlan window from Windows
//! Explorer. Attachment imports, project image imports, and runtime asset scope grants only
//! accept these files. Paths are compared by their normalized Windows key, so case, separator,
//! surrounding whitespace, and 8.3 short name variants of the same file still match. Only where
//! Windows cannot resolve a path at all (drives whose driver cannot report a final path, such as
//! ImDisk RAM disks or some VirtualBox shared folders) a lexical key from a separate namespace
//! is used instead, for approval and lookup alike.
//! The mutex helpers finish all file system work (file type checks, path canonicalization) before
//! they lock the registry and never take another lock while holding it, so the registry mutex
//! stays a short leaf lock, even on the Windows event loop thread that approves dropped files.

use crate::error::AppError;
use parking_lot::Mutex;
use savetheplan_sentinel::{normalize_windows_path, PathGuardError};
use std::collections::HashSet;
use std::path::{Component, Path, Prefix};

/// Upper bound of remembered source files; the registry starts over when a new batch does not fit.
pub const MAX_APPROVED_SOURCE_FILES: usize = 4096;

pub const UNAPPROVED_ATTACHMENT_MESSAGE: &str =
    "Attachments must be chosen with the file picker or dragged in from Windows Explorer";
pub const UNAPPROVED_PROJECT_IMAGE_MESSAGE: &str =
    "Project images must be chosen with the image picker";
pub const FOLDER_SOURCE_MESSAGE: &str =
    "Folders cannot be attached or used as images. Choose individual files instead";
/// Start of the refusal for a file that gets no registry key at all, followed by its path.
pub const UNRESOLVABLE_SOURCE_MESSAGE: &str = "The location of this file cannot be resolved";

/* Lower case on purpose: normalized keys are ASCII upper case, so the namespaces never meet */
const LEXICAL_KEY_PREFIX: &str = "lexical:";

/// Normalized registry key of a local path, or None when the path cannot be resolved.
/// Verbatim and device paths (`\\?\`, `\??\`, `\\.\`) never get a key: pickers and Explorer drops
/// never produce them, and they can name files (trailing dots, reserved names) that the
/// normalized key cannot tell apart from an approved file.
/// When the file system cannot resolve an absolute path (`fs::canonicalize` fails on some
/// drives), the key is lexical instead: the absolute spelling with `/`, `.` and `..` normalized
/// the way Windows opens it, ASCII upper cased, behind a `lexical:` prefix. A path that resolves
/// normally is only ever compared by its normalized key, so a lexical approval never covers it.
pub fn source_file_key(path: &Path) -> Option<String> {
    let unified = path.to_str()?.trim().replace('/', r"\");
    if has_verbatim_or_device_prefix(&unified) {
        return None;
    }
    key_from_resolution(&unified, normalize_windows_path(path))
}

fn has_verbatim_or_device_prefix(unified: &str) -> bool {
    unified.starts_with(r"\\?\") || unified.starts_with(r"\??\") || unified.starts_with(r"\\.\")
}

/* Normalized key when the path resolves; a lexical key only when resolving it failed */
fn key_from_resolution(
    unified: &str,
    resolution: Result<String, PathGuardError>,
) -> Option<String> {
    match resolution {
        Ok(key) => Some(key),
        Err(PathGuardError::IoResolutionFailed(_)) => lexical_source_key(unified),
        Err(_) => None,
    }
}

/* std::path::absolute is stable since Rust 1.79; tauri 2.12 already requires Rust 1.90 */
#[allow(clippy::incompatible_msrv)]
fn lexical_source_key(unified: &str) -> Option<String> {
    let path = Path::new(unified);
    if unified.contains('\0') || !path.is_absolute() {
        return None;
    }
    /* GetFullPathNameW: separators unified, `.` and `..` resolved without touching the drive */
    let absolute = std::path::absolute(path).ok()?;
    let spelled = absolute.to_str()?.replace('/', r"\");
    let is_drive_or_share = matches!(
        absolute.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::UNC(..))
    );
    if !is_drive_or_share || has_verbatim_or_device_prefix(&spelled) {
        return None;
    }
    Some(format!(
        "{LEXICAL_KEY_PREFIX}{}",
        spelled.to_ascii_uppercase()
    ))
}

#[derive(Debug)]
pub struct SourceFileRegistry {
    approved_keys: HashSet<String>,
    max_entries: usize,
}

impl Default for SourceFileRegistry {
    fn default() -> Self {
        Self::with_max_entries(MAX_APPROVED_SOURCE_FILES)
    }
}

impl SourceFileRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_max_entries(max_entries: usize) -> Self {
        Self {
            approved_keys: HashSet::new(),
            max_entries: max_entries.max(1),
        }
    }

    pub fn len(&self) -> usize {
        self.approved_keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.approved_keys.is_empty()
    }

    /// Approves one batch of normalized keys and returns how many of them are approved afterwards.
    /// When the new keys do not fit next to the remembered ones, the registry is cleared first so
    /// a fresh pick or drop is never cut in half; a single batch above the cap keeps its first
    /// `max_entries` distinct keys.
    pub fn approve_keys<I>(&mut self, keys: I) -> usize
    where
        I: IntoIterator<Item = String>,
    {
        let mut seen = HashSet::new();
        let batch: Vec<String> = keys
            .into_iter()
            .filter(|key| seen.insert(key.clone()))
            .collect();

        let fresh_count = batch
            .iter()
            .filter(|key| !self.approved_keys.contains(key.as_str()))
            .count();
        if self.approved_keys.len() + fresh_count > self.max_entries {
            self.approved_keys.clear();
        }

        let mut approved_count = 0;
        for key in batch {
            if self.approved_keys.len() >= self.max_entries && !self.approved_keys.contains(&key) {
                break;
            }
            self.approved_keys.insert(key);
            approved_count += 1;
        }
        approved_count
    }

    pub fn is_key_approved(&self, key: &str) -> bool {
        self.approved_keys.contains(key)
    }
}

/// Approves the regular files among `paths` and returns how many were approved; directories,
/// missing paths, and paths that cannot be resolved are skipped.
pub fn approve_regular_files<P: AsRef<Path>>(
    registry: &Mutex<SourceFileRegistry>,
    paths: &[P],
) -> usize {
    let keys: Vec<String> = paths
        .iter()
        .map(|path| path.as_ref())
        .filter(|path| path.is_file())
        .filter_map(source_file_key)
        .collect();
    if keys.is_empty() {
        return 0;
    }
    registry.lock().approve_keys(keys)
}

pub fn is_approved_source_file(registry: &Mutex<SourceFileRegistry>, path: &Path) -> bool {
    match source_file_key(path) {
        Some(key) => registry.lock().is_key_approved(&key),
        None => false,
    }
}

/// Checks every non-empty raw path, trimmed the same way the import code trims it, and returns a
/// validation error with `refusal` for the first one that was never approved. A file that cannot
/// get a registry key at all could never have been approved, so it is named with
/// [`UNRESOLVABLE_SOURCE_MESSAGE`] instead of being sent back to the picker.
pub fn ensure_approved_source_files<'a, I>(
    registry: &Mutex<SourceFileRegistry>,
    raw_paths: I,
    refusal: &str,
) -> Result<(), AppError>
where
    I: IntoIterator<Item = &'a str>,
{
    for raw in raw_paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = Path::new(trimmed);
        let key = source_file_key(path);
        if let Some(approved_key) = &key {
            if registry.lock().is_key_approved(approved_key) {
                continue;
            }
        }
        if path.is_dir() {
            return Err(AppError::Validation(FOLDER_SOURCE_MESSAGE.to_string()));
        }
        if key.is_none() && !has_verbatim_or_device_prefix(&trimmed.replace('/', r"\")) {
            return Err(AppError::Validation(format!(
                "{UNRESOLVABLE_SOURCE_MESSAGE}: {trimmed}. Copy it to a folder on a local drive \
                 and choose it again"
            )));
        }
        return Err(AppError::Validation(refusal.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use uuid::Uuid;

    fn sandbox_with_file(file_name: &str) -> (PathBuf, PathBuf) {
        let dir = env::temp_dir().join(format!("stp_source_registry_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(file_name);
        fs::write(&file, b"user chosen payload").unwrap();
        (dir, file)
    }

    fn validation_text(result: Result<(), AppError>) -> String {
        match result {
            Err(AppError::Validation(text)) => text,
            other => panic!("expected a validation error, got {other:?}"),
        }
    }

    #[test]
    fn matches_case_separator_and_whitespace_variants() {
        let (dir, file) = sandbox_with_file("Quarterly Report.PDF");
        let registry = Mutex::new(SourceFileRegistry::new());
        assert_eq!(approve_regular_files(&registry, &[&file]), 1);

        let raw = file.to_string_lossy().to_string();
        assert!(is_approved_source_file(&registry, &file));
        for variant in [
            raw.to_ascii_lowercase(),
            raw.to_ascii_uppercase(),
            raw.replace('\\', "/"),
            format!("  {raw}  "),
        ] {
            assert!(
                is_approved_source_file(&registry, Path::new(&variant)),
                "variant {variant} should match"
            );
        }
        assert_eq!(
            source_file_key(Path::new(&raw.to_ascii_lowercase())),
            source_file_key(&file)
        );

        /* Approving a case variant again does not add a second entry */
        let lower_forward = raw.to_ascii_lowercase().replace('\\', "/");
        assert_eq!(approve_regular_files(&registry, &[lower_forward]), 1);
        assert_eq!(registry.lock().len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn never_keys_or_approves_verbatim_and_device_paths() {
        let (dir, file) = sandbox_with_file("handout.txt");
        let raw = file.to_string_lossy().to_string();
        let verbatim_variants = [
            format!(r"\\?\{raw}"),
            format!(r"\??\{raw}"),
            format!(r"\\.\{raw}"),
            format!("//?/{}", raw.replace('\\', "/")),
            format!(r"  \\?\{raw}."),
        ];

        let registry = Mutex::new(SourceFileRegistry::new());
        assert_eq!(approve_regular_files(&registry, &verbatim_variants), 0);
        assert!(registry.lock().is_empty());

        approve_regular_files(&registry, &[&file]);
        assert!(is_approved_source_file(&registry, &file));
        for variant in &verbatim_variants {
            assert_eq!(source_file_key(Path::new(variant)), None);
            assert!(
                !is_approved_source_file(&registry, Path::new(variant)),
                "variant {variant} must not match"
            );
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_paths_that_were_never_approved() {
        let (dir, file) = sandbox_with_file("approved.txt");
        let sibling = dir.join("sibling.txt");
        fs::write(&sibling, b"other payload").unwrap();

        let empty_registry = Mutex::new(SourceFileRegistry::new());
        assert!(!is_approved_source_file(&empty_registry, &file));

        let registry = Mutex::new(SourceFileRegistry::new());
        approve_regular_files(&registry, &[&file]);

        assert!(!is_approved_source_file(&registry, &sibling));
        assert!(!is_approved_source_file(&registry, &dir));
        assert!(!is_approved_source_file(
            &registry,
            &dir.join("approved.txt.bak")
        ));
        assert!(!is_approved_source_file(
            &registry,
            &file.join("nested.txt")
        ));
        assert!(!is_approved_source_file(
            &registry,
            Path::new("approved.txt")
        ));
        assert!(!is_approved_source_file(&registry, Path::new("")));
        assert!(!is_approved_source_file(&registry, Path::new("   ")));

        /* Unresolvable input neither gets approved nor flushes earlier approvals */
        assert_eq!(approve_regular_files(&registry, &["", "  "]), 0);
        assert!(is_approved_source_file(&registry, &file));
        assert_eq!(registry.lock().len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn approves_only_regular_files_never_folders_or_missing_paths() {
        let (dir, file) = sandbox_with_file("dropped photo.png");
        let nested_dir = dir.join("Dropped Folder");
        fs::create_dir_all(&nested_dir).unwrap();
        let missing = dir.join("vanished.txt");

        let registry = Mutex::new(SourceFileRegistry::new());
        assert_eq!(
            approve_regular_files(&registry, &[&dir, &nested_dir, &missing, &file]),
            1
        );
        assert!(is_approved_source_file(&registry, &file));
        assert!(!is_approved_source_file(&registry, &dir));
        assert!(!is_approved_source_file(&registry, &nested_dir));
        assert!(!is_approved_source_file(&registry, &missing));
        assert_eq!(registry.lock().len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_accepts_approved_or_blank_paths_and_names_the_refusal() {
        let (dir, file) = sandbox_with_file("spec.txt");
        let folder = dir.join("Specs");
        fs::create_dir_all(&folder).unwrap();
        let unapproved = dir.join("secret.txt");
        fs::write(&unapproved, b"never picked").unwrap();

        let registry = Mutex::new(SourceFileRegistry::new());
        approve_regular_files(&registry, &[&file]);

        let raw = file.to_string_lossy().to_string();
        let padded = format!("  {raw}\t");
        ensure_approved_source_files(
            &registry,
            ["", "   ", raw.as_str(), padded.as_str()],
            UNAPPROVED_ATTACHMENT_MESSAGE,
        )
        .unwrap();
        ensure_approved_source_files(&registry, None::<&str>, UNAPPROVED_PROJECT_IMAGE_MESSAGE)
            .unwrap();

        let unapproved_raw = unapproved.to_string_lossy().to_string();
        assert_eq!(
            validation_text(ensure_approved_source_files(
                &registry,
                [raw.as_str(), unapproved_raw.as_str()],
                UNAPPROVED_ATTACHMENT_MESSAGE,
            )),
            UNAPPROVED_ATTACHMENT_MESSAGE
        );
        assert_eq!(
            validation_text(ensure_approved_source_files(
                &registry,
                Some(unapproved_raw.as_str()),
                UNAPPROVED_PROJECT_IMAGE_MESSAGE,
            )),
            UNAPPROVED_PROJECT_IMAGE_MESSAGE
        );
        let elsewhere = env::temp_dir()
            .join(format!("stp_never_picked_{}", Uuid::new_v4().simple()))
            .join("notes.txt");
        let elsewhere_raw = elsewhere.to_string_lossy().to_string();
        assert_eq!(
            validation_text(ensure_approved_source_files(
                &registry,
                [elsewhere_raw.as_str()],
                UNAPPROVED_ATTACHMENT_MESSAGE,
            )),
            UNAPPROVED_ATTACHMENT_MESSAGE
        );

        let folder_raw = folder.to_string_lossy().to_string();
        assert_eq!(
            validation_text(ensure_approved_source_files(
                &registry,
                [folder_raw.as_str()],
                UNAPPROVED_ATTACHMENT_MESSAGE,
            )),
            FOLDER_SOURCE_MESSAGE
        );

        let _ = fs::remove_dir_all(&dir);
    }

    fn io_failure() -> Result<String, PathGuardError> {
        Err(PathGuardError::IoResolutionFailed(
            "Incorrect function. (os error 1)".to_string(),
        ))
    }

    #[test]
    fn falls_back_to_lexical_keys_only_when_resolution_fails() {
        assert_eq!(
            key_from_resolution(
                r"R:\Downloads\Report.pdf",
                Ok(r"R:\DOWNLOADS\REPORT.PDF".to_string())
            ),
            Some(r"R:\DOWNLOADS\REPORT.PDF".to_string())
        );

        for spelling in [
            r"R:\Downloads\Report.pdf",
            r"r:\downloads\REPORT.PDF",
            "R:/Downloads/Report.pdf",
            r"R:\Downloads\.\Scans\..\Report.pdf",
        ] {
            assert_eq!(
                key_from_resolution(spelling, io_failure()),
                Some(r"lexical:R:\DOWNLOADS\REPORT.PDF".to_string()),
                "spelling {spelling}"
            );
        }
        assert_eq!(
            key_from_resolution(r"\\VBoxSvr\Shared\Report.pdf", io_failure()),
            Some(r"lexical:\\VBOXSVR\SHARED\REPORT.PDF".to_string())
        );

        /* Relative, drive relative, rooted, verbatim and device spellings never get one */
        for spelling in [
            r"Downloads\Report.pdf",
            r"R:Report.pdf",
            r"\Downloads\Report.pdf",
            r"\\?\R:\Downloads\Report.pdf",
            r"\\.\R:\Downloads\Report.pdf",
            "",
        ] {
            assert_eq!(
                key_from_resolution(spelling, io_failure()),
                None,
                "spelling {spelling}"
            );
        }
        /* Neither do paths that were refused for another reason than resolving them */
        for refusal in [
            PathGuardError::ParentTraversalForbidden,
            PathGuardError::EmptyOrInvalidPath,
        ] {
            assert_eq!(
                key_from_resolution(r"R:\Downloads\Report.pdf", Err(refusal)),
                None
            );
        }
    }

    #[test]
    fn lexical_approvals_never_cover_paths_that_resolve() {
        let (dir, file) = sandbox_with_file("ramdisk report.pdf");
        let raw = file.to_string_lossy().to_string();
        let normalized = source_file_key(&file).unwrap();
        let lexical = key_from_resolution(&raw, io_failure()).unwrap();
        assert!(lexical.starts_with(LEXICAL_KEY_PREFIX));
        assert!(!normalized.starts_with(LEXICAL_KEY_PREFIX));
        assert_ne!(lexical, normalized);

        /* The lexical key of the same spelling matches, in any ASCII case */
        let registry = Mutex::new(SourceFileRegistry::new());
        assert_eq!(registry.lock().approve_keys([lexical]), 1);
        let lower_lexical = key_from_resolution(&raw.to_ascii_lowercase(), io_failure()).unwrap();
        assert!(registry.lock().is_key_approved(&lower_lexical));

        /* The file resolves here, so only its normalized key counts and it stays unapproved */
        assert!(!is_approved_source_file(&registry, &file));
        assert_eq!(
            validation_text(ensure_approved_source_files(
                &registry,
                [raw.as_str()],
                UNAPPROVED_ATTACHMENT_MESSAGE,
            )),
            UNAPPROVED_ATTACHMENT_MESSAGE
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_files_whose_location_cannot_be_resolved() {
        let (dir, _file) = sandbox_with_file("placeholder.txt");
        let registry = Mutex::new(SourceFileRegistry::new());

        /* No key can be built for this spelling, so the picker message would be misleading */
        let unresolvable = dir.join("re\0port.pdf").to_string_lossy().to_string();
        let text = validation_text(ensure_approved_source_files(
            &registry,
            [unresolvable.as_str()],
            UNAPPROVED_ATTACHMENT_MESSAGE,
        ));
        assert!(text.starts_with(UNRESOLVABLE_SOURCE_MESSAGE), "{text}");

        /* Verbatim spellings keep the picker refusal: pickers and drops never produce them */
        let verbatim = format!(r"\\?\{}", dir.join("report.pdf").display());
        assert_eq!(
            validation_text(ensure_approved_source_files(
                &registry,
                [verbatim.as_str()],
                UNAPPROVED_PROJECT_IMAGE_MESSAGE,
            )),
            UNAPPROVED_PROJECT_IMAGE_MESSAGE
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn starts_over_when_new_keys_exceed_the_cap() {
        let mut registry = SourceFileRegistry::with_max_entries(3);
        assert!(registry.is_empty());
        assert_eq!(registry.approve_keys(["A".to_string(), "B".to_string()]), 2);
        assert_eq!(registry.approve_keys(["C".to_string(), "C".to_string()]), 1);
        assert_eq!(registry.len(), 3);

        /* Re-approving remembered keys never clears the registry */
        assert_eq!(registry.approve_keys(["A".to_string()]), 1);
        assert_eq!(registry.len(), 3);
        assert!(registry.is_key_approved("B"));

        /* A key that does not fit clears old approvals but keeps the whole new batch */
        assert_eq!(registry.approve_keys(["D".to_string(), "A".to_string()]), 2);
        assert_eq!(registry.len(), 2);
        assert!(registry.is_key_approved("A"));
        assert!(registry.is_key_approved("D"));
        assert!(!registry.is_key_approved("B"));
        assert!(!registry.is_key_approved("C"));
    }

    #[test]
    fn never_grows_beyond_the_cap() {
        let mut registry = SourceFileRegistry::with_max_entries(4);
        let oversized: Vec<String> = (0..10).rev().map(|i| format!("KEY{i:02}")).collect();
        assert_eq!(registry.approve_keys(oversized), 4);
        assert_eq!(registry.len(), 4);
        /* The first keys of the batch win, in the order they were dropped or picked */
        assert!(registry.is_key_approved("KEY09"));
        assert!(registry.is_key_approved("KEY06"));
        assert!(!registry.is_key_approved("KEY05"));
        assert!(!registry.is_key_approved("KEY00"));

        let mut default_registry = SourceFileRegistry::new();
        let full_batch: Vec<String> = (0..MAX_APPROVED_SOURCE_FILES)
            .map(|i| format!(r"C:\STP\FILE{i}.TXT"))
            .collect();
        assert_eq!(
            default_registry.approve_keys(full_batch),
            MAX_APPROVED_SOURCE_FILES
        );
        assert_eq!(default_registry.len(), 4096);
        assert_eq!(
            default_registry.approve_keys([r"C:\STP\NEXT.TXT".to_string()]),
            1
        );
        assert_eq!(default_registry.len(), 1);
        assert!(!default_registry.is_key_approved(r"C:\STP\FILE0.TXT"));
        assert!(default_registry.is_key_approved(r"C:\STP\NEXT.TXT"));
    }

    #[test]
    fn app_state_accepts_only_picked_or_dropped_source_files() {
        let (dir, file) = sandbox_with_file("dropped spec.txt");
        let other = dir.join("other.txt");
        fs::write(&other, b"never picked").unwrap();
        let state =
            crate::state::AppState::initialize_with_config_dir(dir.join("AppConfig"), false)
                .unwrap();

        let raw = file.to_string_lossy().to_string();
        let other_raw = other.to_string_lossy().to_string();
        assert_eq!(
            validation_text(
                state.ensure_source_files_approved([raw.as_str()], UNAPPROVED_ATTACHMENT_MESSAGE)
            ),
            UNAPPROVED_ATTACHMENT_MESSAGE
        );

        assert_eq!(state.approve_source_files(&[&file, &dir]), 1);
        assert!(state.is_source_file_approved(&file));
        assert!(!state.is_source_file_approved(&dir));
        state
            .ensure_source_files_approved([raw.as_str(), "  "], UNAPPROVED_ATTACHMENT_MESSAGE)
            .unwrap();
        assert_eq!(
            validation_text(state.ensure_source_files_approved(
                Some(other_raw.as_str()),
                UNAPPROVED_PROJECT_IMAGE_MESSAGE
            )),
            UNAPPROVED_PROJECT_IMAGE_MESSAGE
        );

        drop(state);
        let _ = fs::remove_dir_all(&dir);
    }
}

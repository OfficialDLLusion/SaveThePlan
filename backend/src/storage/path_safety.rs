// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Containment guard for writing, destructive or revealing file operations on Local Vault paths.
//! Paths read from SQLite or sent by the frontend are never trusted on their own: before the
//! backend writes, moves, deletes, or reveals a vault item it proves that the item lies strictly
//! inside the active Local Vault after Windows path normalization (junctions and symlinks
//! resolved, ASCII case folded, extended length prefixes stripped).

use crate::error::AppError;
use savetheplan_sentinel::normalize_windows_path;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

const VAULT_PROJECTS_DIR_NAME: &str = "projects";
const INDEX_DIR_NAME: &str = "index";
const INDEX_FILE_NAME: &str = "savetheplan.db";

/* Uses the labels of the vault relocation controls in frontend BackupManagerModal.tsx */
const RELOCATION_HINT: &str = ", in the part that names the Local Vault folder. Relocating the Local Vault to an empty folder repairs this, provided active_vault_dir in bootstrap.json spells that folder the way this path does (if it does not, close SaveThePlan, change it to that spelling and start SaveThePlan again): open Multi Path Backups, choose an empty folder under Active Local Vault Location and click Relocate Local Vault";

/// Fails unless `candidate` lies strictly inside `<vault_root>\projects`, where every project
/// folder, entry, Kanban task, attachment blob, and icon lives. Writes and deletions of paths
/// stored in SQLite use this stricter check so a tampered path can never name a file outside the
/// vault or the vault's own top level folders. A leaf that does not exist yet is judged by its
/// deepest existing ancestor. `<vault_root>\projects` itself, which the app creates, must be a
/// plain folder: a junction or symbolic link there would move the containment root to its
/// target, so it is refused. A projects folder that does not exist yet is judged as before. The
/// vault root itself may be a junction, a symbolic link or a mapped or subst drive.
pub fn ensure_inside_vault_projects(vault_root: &Path, candidate: &Path) -> Result<(), AppError> {
    let projects_root = vault_root.join(VAULT_PROJECTS_DIR_NAME);
    ensure_plain_projects_folder(&projects_root, candidate)?;
    ensure_strictly_inside_of_vault(&projects_root, vault_root, candidate)
}

/* symlink_metadata never follows the folder itself. std reports name surrogate reparse points
(junctions, mount points, symbolic links) as links and never as folders, while other reparse
points that do not redirect, such as cloud file placeholders, stay folders */
fn ensure_plain_projects_folder(projects_root: &Path, candidate: &Path) -> Result<(), AppError> {
    let kind = match fs::symlink_metadata(projects_root) {
        Ok(meta) if meta.is_dir() => return Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(AppError::Validation(format!(
                "Local Vault folder {} cannot be resolved: {err}",
                projects_root.display()
            )))
        }
        Ok(meta) if meta.file_type().is_symlink() => "a junction or symbolic link",
        Ok(_) => "a file",
    };
    Err(refused(
        candidate,
        &format!(
            "the Local Vault folder {} is {kind}, not a plain folder. SaveThePlan writes vault items only below a plain projects folder: close SaveThePlan, put a plain folder that holds the project folders in its place and start SaveThePlan again, which also lets it show the project icons and attachments stored there",
            projects_root.display()
        ),
    ))
}

/// Returns the root of the Local Vault that the open SQLite index belongs to.
///
/// Invariant: the index always lives at `<vault>\index\savetheplan.db`. Startup opens
/// [`BootstrapConfig::sqlite_index_path`](crate::storage::bootstrap_config::BootstrapConfig::sqlite_index_path)
/// of the active vault, and relocation opens the copied index at the same place below the new
/// root. The vault root is therefore the grandparent of the database file, which lets repository
/// functions check their write targets against the vault of their own connection without a
/// separate root parameter. In memory or temporary databases (empty path) and database files in
/// any other layout (file name and parent folder compared ASCII case insensitively) are refused
/// with [`AppError::Validation`], so no write runs against a root that is not proven.
pub fn vault_root_of_index(conn: &rusqlite::Connection) -> Result<PathBuf, AppError> {
    let db_path = match conn.path() {
        Some(raw) if !raw.is_empty() => Path::new(raw),
        _ => {
            return Err(AppError::Validation(
                "The SQLite index is not stored in a Local Vault folder".to_string(),
            ))
        }
    };
    db_path
        .parent()
        .filter(|index_dir| {
            leaf_name_is(db_path, INDEX_FILE_NAME) && leaf_name_is(index_dir, INDEX_DIR_NAME)
        })
        .and_then(Path::parent)
        .filter(|vault_root| !vault_root.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            AppError::Validation(format!(
                "The SQLite index {} is not stored as {INDEX_DIR_NAME}\\{INDEX_FILE_NAME} inside a Local Vault folder",
                db_path.display()
            ))
        })
}

fn leaf_name_is(path: &Path, expected: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case(expected))
}

/// Fails with [`AppError::Validation`] unless `candidate` names an item strictly below `root`.
///
/// Both the directory entry itself (parent folder resolved, leaf name kept) and whatever the
/// entry resolves to (a junction or symlink leaf is followed) must lie strictly inside `root`;
/// the root itself is not inside. Candidates must be absolute and must not contain `.` or `..`
/// segments, a `:` after the drive prefix (alternate data streams), or segments ending in a dot
/// or a space, which Windows silently strips. A candidate whose drive letter or UNC share, as
/// spelled, differs from the root's is refused before it is probed.
pub fn ensure_strictly_inside(root: &Path, candidate: &Path) -> Result<(), AppError> {
    ensure_strictly_inside_of_vault(root, root, candidate)
}

/* `vault_root` is the Local Vault folder that holds `root`; only the hint for a refused spelling
of the vault folder depends on it */
fn ensure_strictly_inside_of_vault(
    root: &Path,
    vault_root: &Path,
    candidate: &Path,
) -> Result<(), AppError> {
    let root_key = resolve_root_key(root)?;
    check_candidate_syntax(root, vault_root, candidate)?;
    if path_prefix_key(root) != path_prefix_key(candidate) {
        return Err(other_drive_or_share(root, candidate));
    }

    let keys = resolve_candidate_keys(candidate)?;
    if keys
        .iter()
        .all(|key| is_strict_descendant_key(key, &root_key))
    {
        Ok(())
    } else {
        Err(outside_root(root, candidate))
    }
}

/// Returns true when `candidate` is `root` itself or lies anywhere below it, using the same
/// normalization and syntax rules as [`ensure_strictly_inside`].
pub fn is_same_or_inside(root: &Path, candidate: &Path) -> Result<bool, AppError> {
    let root_key = resolve_root_key(root)?;
    check_candidate_syntax(root, root, candidate)?;
    if path_prefix_key(root) != path_prefix_key(candidate) {
        return Ok(false);
    }

    let keys = resolve_candidate_keys(candidate)?;
    Ok(keys.iter().any(|key| {
        key.trim_end_matches('\\') == root_key.trim_end_matches('\\')
            || is_strict_descendant_key(key, &root_key)
    }))
}

/// Canonical on disk spelling of an existing path without the `\\?\` prefix, suitable for
/// handing to Windows Explorer.
pub fn canonical_shell_path(path: &Path) -> Result<PathBuf, AppError> {
    let canonical = fs::canonicalize(path)
        .map_err(|err| AppError::Storage(format!("Unable to resolve {}: {err}", path.display())))?;
    Ok(PathBuf::from(strip_verbatim_prefix(
        &canonical.to_string_lossy(),
    )))
}

fn resolve_root_key(root: &Path) -> Result<String, AppError> {
    normalize_windows_path(root).map_err(|err| {
        AppError::Validation(format!(
            "Local Vault folder {} cannot be resolved: {err}",
            root.display()
        ))
    })
}

/* Keys for the directory entry itself and for the target it resolves to */
fn resolve_candidate_keys(candidate: &Path) -> Result<[String; 2], AppError> {
    let leaf = candidate
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| refused(candidate, "the path does not name a file or folder"))?;
    let parent = candidate
        .parent()
        .ok_or_else(|| refused(candidate, "the path does not name a file or folder"))?;

    let parent_key =
        normalize_windows_path(parent).map_err(|err| refused(candidate, &err.to_string()))?;
    let entry_key = format!(
        r"{}\{}",
        parent_key.trim_end_matches('\\'),
        leaf.to_ascii_uppercase()
    );
    let resolved_key =
        normalize_windows_path(candidate).map_err(|err| refused(candidate, &err.to_string()))?;
    Ok([entry_key, resolved_key])
}

/* Purely syntactic checks that run before the file system is touched. `vault_root` is the Local
Vault folder that holds `root`; only the hint of a refusal depends on the two */
fn check_candidate_syntax(
    root: &Path,
    vault_root: &Path,
    candidate: &Path,
) -> Result<(), AppError> {
    let raw = candidate
        .to_str()
        .ok_or_else(|| refused(candidate, "the path is not valid Unicode"))?;
    if !candidate.is_absolute() {
        return Err(refused(candidate, "the path is not absolute"));
    }

    let segments = spelled_segments(raw);
    for segment in &segments {
        if segment.contains(':') {
            return Err(refused(
                candidate,
                "the path contains ':' after the drive prefix (alternate data stream syntax)",
            ));
        }
        if let Some(reason) = name_refusal(segment) {
            let hint = relocation_hint(root, vault_root, candidate, &segments).unwrap_or_default();
            return Err(refused(candidate, &format!("{reason}{hint}")));
        }
    }
    Ok(())
}

/* A '.' or '..' segment, or a name that Windows opens without its trailing dots and spaces */
fn name_refusal(segment: &str) -> Option<&'static str> {
    if segment == "." || segment == ".." {
        Some("the path contains '.' or '..' segments")
    } else if segment.ends_with('.') || segment.ends_with(' ') {
        Some("a path segment ends with a dot or a space")
    } else {
        None
    }
}

/* Older versions stored a typed vault folder as is, which Windows opens without complaint, so a
stored path can carry such a spelling in the part that names the vault folder. Relocation rebases
a stored path that the configured vault folder (active_vault_dir) leads component by component
and keeps the rest, so it repairs a path only when everything after that part is clean and still
names `root` and an item below it. Which spelling bootstrap.json holds is unknown here (the
repositories judge against the vault folder that SQLite reports, already respelled by Windows),
so the hint names that condition. A \\?\ path is opened as spelled and never gets the hint */
fn relocation_hint(
    root: &Path,
    vault_root: &Path,
    candidate: &Path,
    segments: &[String],
) -> Option<&'static str> {
    let verbatim = matches!(
        candidate.components().next(),
        Some(Component::Prefix(prefix)) if prefix.kind().is_verbatim()
    );
    if verbatim || path_prefix_key(vault_root) != path_prefix_key(candidate) {
        return None;
    }
    let vault_segments = spelled_segments(&vault_root.to_string_lossy());
    let root_segments = spelled_segments(&root.to_string_lossy());
    let below_vault = root_segments.strip_prefix(vault_segments.as_slice())?;
    let rest = &segments[vault_part_len(&vault_segments, segments)?..];
    let repairable = rest.len() > below_vault.len()
        && below_vault
            .iter()
            .zip(rest)
            .all(|(name, segment)| name.eq_ignore_ascii_case(segment))
        && rest
            .iter()
            .all(|segment| !segment.contains(':') && name_refusal(segment).is_none());
    repairable.then_some(RELOCATION_HINT)
}

/* Segments after the drive letter, as spelled; a UNC path keeps its server and share */
fn spelled_segments(raw: &str) -> Vec<String> {
    let unified = raw.replace('/', r"\");
    let body = strip_verbatim_prefix(&unified);
    let mut segments = body.split('\\').filter(|s| !s.is_empty()).peekable();
    if segments
        .peek()
        .is_some_and(|first| is_drive_specifier(first))
    {
        segments.next();
    }
    segments.map(str::to_string).collect()
}

/* Number of leading `segments` that name the vault folder. Both are read the way Windows opens
them ('.' skipped, '..' dropping the folder before it, trailing dots and spaces ignored), so a
vault folder that SQLite or a later relocation spells cleanly still matches the old spelling of a
stored path. The longest such part counts: a rest after a shorter one starts with the '.' or '..'
that leads back to the vault folder */
fn vault_part_len(vault_segments: &[String], segments: &[String]) -> Option<usize> {
    let mut vault_folders = Vec::new();
    for segment in vault_segments {
        push_as_opened(&mut vault_folders, segment);
    }
    if vault_folders.is_empty() {
        return None;
    }
    let mut folders = Vec::new();
    let mut len = None;
    for (index, segment) in segments.iter().enumerate() {
        push_as_opened(&mut folders, segment);
        if folders == vault_folders {
            len = Some(index + 1);
        }
    }
    len
}

fn push_as_opened(folders: &mut Vec<String>, segment: &str) {
    match segment {
        "." => {}
        ".." => {
            folders.pop();
        }
        _ => folders.push(segment.trim_end_matches(['.', ' ']).to_ascii_uppercase()),
    }
}

fn is_drive_specifier(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn strip_verbatim_prefix(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        return rest.to_string();
    }
    raw.to_string()
}

/* Drive letter or UNC share as spelled, so a foreign share is refused before it is ever probed */
fn path_prefix_key(path: &Path) -> Option<String> {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return None;
    };
    Some(match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            format!("{}:", (letter as char).to_ascii_uppercase())
        }
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => format!(
            r"\\{}\{}",
            server.to_string_lossy().to_ascii_uppercase(),
            share.to_string_lossy().to_ascii_uppercase()
        ),
        Prefix::Verbatim(other) => {
            format!(r"\\?\{}", other.to_string_lossy().to_ascii_uppercase())
        }
        Prefix::DeviceNS(device) => {
            format!(r"\\.\{}", device.to_string_lossy().to_ascii_uppercase())
        }
    })
}

fn is_strict_descendant_key(candidate_key: &str, root_key: &str) -> bool {
    let root_trimmed = root_key.trim_end_matches('\\');
    candidate_key
        .trim_end_matches('\\')
        .strip_prefix(root_trimmed)
        .is_some_and(|rest| rest.starts_with('\\'))
}

fn outside_root(root: &Path, candidate: &Path) -> AppError {
    refused(
        candidate,
        &format!(
            "it is not inside the active Local Vault folder {}",
            root.display()
        ),
    )
}

/* The drive or share is compared as spelled before anything is probed, so a mapped or subst
drive and the share or folder behind it differ even though they lead to the same files */
fn other_drive_or_share(root: &Path, candidate: &Path) -> AppError {
    refused(
        candidate,
        &format!(
            "it names the drive or share {} but the active Local Vault folder {} names {}. Vault paths are compared by their drive or share as spelled, even where both lead to the same folder (a mapped or subst drive and the share or folder behind it), so active_vault_dir in bootstrap.json must use the drive or share the vault was created with",
            spelled_prefix(candidate),
            root.display(),
            spelled_prefix(root)
        ),
    )
}

/* The drive letter or UNC share exactly as `path` spells it */
fn spelled_prefix(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => prefix.as_os_str().to_string_lossy().into_owned(),
        _ => "no drive or share".to_string(),
    }
}

fn refused(candidate: &Path, reason: &str) -> AppError {
    AppError::Validation(format!(
        "Refused vault path {}: {reason}",
        candidate.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use uuid::Uuid;

    fn sandbox_with_vault() -> (PathBuf, PathBuf) {
        let sandbox = env::temp_dir().join(format!("stp_path_safety_{}", Uuid::new_v4()));
        let vault = sandbox.join("Vault");
        fs::create_dir_all(vault.join("projects").join("alpha")).unwrap();
        (sandbox, vault)
    }

    fn assert_refused(root: &Path, candidate: &Path) {
        match ensure_strictly_inside(root, candidate) {
            Err(AppError::Validation(msg)) => {
                assert!(msg.contains("Refused vault path"), "{msg}");
            }
            other => panic!(
                "expected a refusal for {}, got {other:?}",
                candidate.display()
            ),
        }
    }

    #[test]
    fn accepts_existing_and_missing_children_of_the_vault() {
        let (sandbox, vault) = sandbox_with_vault();
        let alpha = vault.join("projects").join("alpha");
        fs::write(alpha.join("overview.md"), "# Alpha\n").unwrap();

        ensure_strictly_inside(&vault, &alpha).unwrap();
        ensure_strictly_inside(&vault, &alpha.join("overview.md")).unwrap();
        ensure_strictly_inside(&vault, &alpha.join("kanban").join("task_01.json")).unwrap();
        ensure_strictly_inside(&vault, &vault.join(".trash")).unwrap();
        assert!(is_same_or_inside(&vault, &alpha).unwrap());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn rejects_the_vault_root_itself() {
        let (sandbox, vault) = sandbox_with_vault();

        assert_refused(&vault, &vault);
        assert_refused(&vault, &PathBuf::from(format!(r"{}\", vault.display())));
        assert!(is_same_or_inside(&vault, &vault).unwrap());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn rejects_siblings_sharing_a_name_prefix_and_ancestors() {
        let (sandbox, vault) = sandbox_with_vault();
        let sibling = sandbox.join("Vault2");
        fs::create_dir_all(&sibling).unwrap();
        fs::write(sibling.join("notes.md"), "outside").unwrap();

        assert_refused(&vault, &sibling);
        assert_refused(&vault, &sibling.join("notes.md"));
        assert_refused(&vault, &sandbox);
        assert!(!is_same_or_inside(&vault, &sibling.join("notes.md")).unwrap());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn keeps_deletions_below_the_vault_projects_folder() {
        let (sandbox, vault) = sandbox_with_vault();
        let alpha = vault.join("projects").join("alpha");

        ensure_inside_vault_projects(&vault, &alpha).unwrap();
        ensure_inside_vault_projects(&vault, &alpha.join("attachments").join("a_b.png")).unwrap();
        for top_level in ["projects", "attachments", "index", ".trash"] {
            assert!(ensure_inside_vault_projects(&vault, &vault.join(top_level)).is_err());
        }
        assert!(ensure_inside_vault_projects(&vault, &vault.join("index").join("x.db")).is_err());
        assert!(ensure_inside_vault_projects(&vault, &vault).is_err());

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn derives_the_vault_root_from_the_index_location() {
        let (sandbox, vault) = sandbox_with_vault();
        let index_dir = vault.join("Index");
        fs::create_dir_all(&index_dir).unwrap();
        let conn = rusqlite::Connection::open(index_dir.join("SaveThePlan.DB")).unwrap();

        let derived = vault_root_of_index(&conn).unwrap();
        assert_eq!(
            normalize_windows_path(&derived).unwrap(),
            normalize_windows_path(&vault).unwrap()
        );
        ensure_inside_vault_projects(&derived, &vault.join("projects").join("alpha")).unwrap();

        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn refuses_indexes_outside_the_vault_layout() {
        let (sandbox, vault) = sandbox_with_vault();
        for unnamed in [
            rusqlite::Connection::open_in_memory().unwrap(),
            rusqlite::Connection::open("").unwrap(),
        ] {
            assert!(matches!(
                vault_root_of_index(&unnamed),
                Err(AppError::Validation(_))
            ));
        }

        fs::create_dir_all(vault.join("index")).unwrap();
        fs::create_dir_all(vault.join("data")).unwrap();
        for misplaced in [
            vault.join("index").join("other.db"),
            vault.join("data").join("savetheplan.db"),
            vault.join("savetheplan.db"),
        ] {
            let conn = rusqlite::Connection::open(&misplaced).unwrap();
            match vault_root_of_index(&conn) {
                Err(AppError::Validation(msg)) => assert!(msg.contains("savetheplan.db"), "{msg}"),
                other => panic!(
                    "expected a refusal for {}, got {other:?}",
                    misplaced.display()
                ),
            }
        }

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn rejects_traversal_streams_and_ambiguous_segments() {
        let (sandbox, vault) = sandbox_with_vault();
        let projects = vault.join("projects");
        fs::create_dir_all(sandbox.join("Vault2")).unwrap();

        assert_refused(&vault, &projects.join("..").join("..").join("Vault2"));
        assert_refused(&vault, &projects.join("alpha").join(".."));
        assert_refused(&vault, &projects.join("missing").join("..").join("alpha"));
        assert_refused(&vault, &vault.join(".").join("projects"));
        assert_refused(&vault, &projects.join("alpha:hidden_stream"));
        assert_refused(&vault, &projects.join("..."));
        assert_refused(&vault, &projects.join("alpha."));
        assert_refused(&vault, &projects.join("alpha "));
        assert_refused(&vault, Path::new(r"projects\alpha"));

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn names_both_spellings_when_the_drive_or_share_differs() {
        let (sandbox, vault) = sandbox_with_vault();
        let root = vault.join("projects");
        let other_letter = if spelled_prefix(&root).eq_ignore_ascii_case("Q:") {
            'R'
        } else {
            'Q'
        };
        /* Neither candidate is probed: the spelled drive or share is compared first */
        for candidate in [
            PathBuf::from(format!(r"{other_letter}:\Vault\projects\alpha")),
            PathBuf::from(r"\\nas\share\Vault\projects\alpha"),
        ] {
            match ensure_strictly_inside(&root, &candidate) {
                Err(AppError::Validation(msg)) => {
                    let expected_start = format!("Refused vault path {}:", candidate.display());
                    assert!(msg.starts_with(&expected_start), "{msg}");
                    let candidate_drive = spelled_prefix(&candidate);
                    assert!(
                        msg.contains(&format!("names the drive or share {candidate_drive} ")),
                        "{msg}"
                    );
                    let root_drive = format!("{} names {}.", root.display(), spelled_prefix(&root));
                    assert!(msg.contains(&root_drive), "{msg}");
                    assert!(
                        msg.contains("active_vault_dir in bootstrap.json must use the drive or share the vault was created with"),
                        "{msg}"
                    );
                }
                other => panic!(
                    "expected a refusal for {}, got {other:?}",
                    candidate.display()
                ),
            }
            assert!(!is_same_or_inside(&root, &candidate).unwrap());
        }
        assert_eq!(
            spelled_prefix(Path::new(r"\\nas\share\Vault")),
            r"\\nas\share"
        );

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn points_to_relocation_when_the_vault_folder_spelling_is_refused() {
        let (sandbox, vault) = sandbox_with_vault();
        let vault_text = vault.display().to_string();
        let proviso =
            "provided active_vault_dir in bootstrap.json spells that folder the way this path does";
        /* Windows opens each of these spellings as the vault folder itself */
        for legacy_root in [
            format!("{vault_text}."),
            format!(r"{vault_text}\..\Vault"),
            format!(r"{vault_text}\."),
        ] {
            let candidate = PathBuf::from(format!(r"{legacy_root}\projects\alpha"));
            /* The root as bootstrap.json spells it, and as SQLite reports it. Relocation rebases
            from the bootstrap.json spelling, which neither tells, so the hint names it */
            for root in [PathBuf::from(&legacy_root), vault.clone()] {
                match ensure_inside_vault_projects(&root, &candidate) {
                    Err(AppError::Validation(msg)) => {
                        assert!(msg.starts_with("Refused vault path"), "{msg}");
                        assert!(msg.contains("names the Local Vault folder"), "{msg}");
                        assert!(msg.contains(proviso), "{msg}");
                        assert!(msg.contains("Relocate Local Vault"), "{msg}");
                    }
                    other => panic!(
                        "expected a refusal for {} in {}, got {other:?}",
                        candidate.display(),
                        root.display()
                    ),
                }
            }
        }

        /* A refused segment below the vault folder belongs to the item itself and relocation
        would keep it, as it would keep a projects folder spelled otherwise or a path that leads
        out of the projects folder */
        let projects = vault.join("projects");
        let legacy_projects = PathBuf::from(format!(r"{vault_text}.\projects"));
        for own in [
            projects.join("alpha."),
            projects.join("alpha").join("..").join("beta"),
            PathBuf::from(format!(r"{vault_text}\projects.\alpha")),
            legacy_projects.join("alpha."),
            legacy_projects.join(r"alpha\..\..\index"),
        ] {
            match ensure_inside_vault_projects(&vault, &own) {
                Err(AppError::Validation(msg)) => {
                    assert!(msg.starts_with("Refused vault path"), "{msg}");
                    assert!(!msg.contains("Relocate Local Vault"), "{msg}");
                }
                other => panic!("expected a refusal for {}, got {other:?}", own.display()),
            }
        }

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn hints_at_relocation_only_where_it_repairs_the_path() {
        let plain = spelled_segments(r"D:\Vault");
        let legacy = spelled_segments(r"\\?\D:\Vault.");
        let drive_only = spelled_segments(r"D:\");
        for (vault, candidate, len) in [
            (&plain, r"D:\Vault.\projects\alpha", Some(1)),
            (&plain, r"D:\Vault \projects\alpha", Some(1)),
            (&plain, r"D:\Data\..\Vault\projects\alpha", Some(3)),
            (&plain, r"D:\Vault\..\Vault\projects\alpha", Some(3)),
            (&plain, r"D:\.\Vault\.\projects\alpha", Some(3)),
            (&plain, r"D:\Vault.\projects\..\..\Vault\x", Some(5)),
            (&legacy, r"d:/vault./PROJECTS/alpha", Some(1)),
            (&plain, r"D:\Other.\projects\alpha", None),
            (&drive_only, r"D:\Vault\projects", None),
        ] {
            assert_eq!(
                vault_part_len(vault, &spelled_segments(candidate)),
                len,
                "{candidate}"
            );
        }

        let vault = Path::new(r"D:\Vault");
        let projects = vault.join("projects");
        let hint = |root: &Path, candidate: &str| {
            let segments = spelled_segments(candidate);
            relocation_hint(root, vault, Path::new(candidate), &segments).is_some()
        };
        for candidate in [
            r"D:\Vault.\projects\alpha",
            r"d:/data/../VAULT/Projects/alpha/a.md",
            r"D:\Vault\.\projects\alpha",
        ] {
            assert!(hint(&projects, candidate), "{candidate}");
        }
        for candidate in [
            r"D:\Vault.\projects\alpha.",
            r"D:\Vault.\projects\alpha\..\beta",
            r"D:\Vault.\projects\alpha:stream",
            r"D:\Vault\projects.\alpha",
            r"D:\Vault.\projects",
            r"D:\Vault.\index\savetheplan.db",
            r"E:\Vault.\projects\alpha",
            r"\\?\D:\Vault.\projects\alpha",
        ] {
            assert!(!hint(&projects, candidate), "{candidate}");
        }
        /* Judged below the vault folder itself, as the trash checks do */
        assert!(hint(vault, r"D:\Vault.\.savetheplan-trash\x"));
        assert!(!hint(vault, r"D:\Vault."));
    }

    #[test]
    fn matches_vault_paths_case_insensitively() {
        let (sandbox, vault) = sandbox_with_vault();
        let alpha = vault.join("projects").join("alpha");
        let upper_vault = PathBuf::from(vault.to_string_lossy().to_ascii_uppercase());
        let lower_alpha = PathBuf::from(alpha.to_string_lossy().to_ascii_lowercase());

        ensure_strictly_inside(&upper_vault, &lower_alpha).unwrap();
        ensure_strictly_inside(&vault, &upper_vault.join("PROJECTS").join("ALPHA")).unwrap();
        ensure_strictly_inside(&vault, &lower_alpha.join("missing_entry.md")).unwrap();
        assert_refused(&upper_vault, &vault);

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn judges_junctions_by_entry_location_and_target() {
        use std::process::Command;

        let (sandbox, vault) = sandbox_with_vault();
        let outside = sandbox.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep.md"), "keep").unwrap();

        let inner_link = vault.join("projects").join("linked");
        let outer_link = sandbox.join("outer_link");
        let made_links =
            [(&inner_link, &outside), (&outer_link, &vault)]
                .iter()
                .all(|(link, target)| {
                    Command::new("cmd")
                        .arg("/C")
                        .arg("mklink")
                        .arg("/J")
                        .arg(link.as_os_str())
                        .arg(target.as_os_str())
                        .output()
                        .map(|out| out.status.success())
                        .unwrap_or(false)
                });
        if !made_links {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }

        /* A junction inside the vault that points outside is refused, and so is its content */
        assert_refused(&vault, &inner_link);
        assert_refused(&vault, &inner_link.join("keep.md"));
        /* A junction outside the vault is itself outside, while the folders it reaches are judged
        by their real location */
        assert_refused(&vault, &outer_link);
        ensure_strictly_inside(&vault, &outer_link.join("projects")).unwrap();

        let _ = fs::remove_dir(&inner_link);
        let _ = fs::remove_dir(&outer_link);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[cfg(windows)]
    #[test]
    fn refuses_writes_and_deletes_below_a_linked_projects_folder() {
        use crate::domain::models::Project;
        use crate::storage::vault_sync::{remove_project_from_vault, sync_project_to_vault};
        use crate::storage::vault_trash::stage_removal;
        use std::process::Command;
        use walkdir::WalkDir;

        let (sandbox, vault) = sandbox_with_vault();
        let projects = vault.join("projects");
        let outside = sandbox.join("outside");
        fs::create_dir_all(outside.join("alpha")).unwrap();
        fs::write(outside.join("alpha").join("keep.md"), "keep").unwrap();
        fs::remove_dir_all(&projects).unwrap();
        let made_link = Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(projects.as_os_str())
            .arg(outside.as_os_str())
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        if !made_link {
            eprintln!("Skipping junction checks because mklink /J is unavailable");
            let _ = fs::remove_dir_all(&sandbox);
            return;
        }
        let outside_tree = || -> Vec<PathBuf> {
            WalkDir::new(&outside)
                .sort_by_file_name()
                .into_iter()
                .map(|entry| entry.unwrap().into_path())
                .collect()
        };
        let before = outside_tree();

        /* Every path below the link resolves below its target, which the root moved to as well */
        let alpha = projects.join("alpha");
        for candidate in [
            alpha.clone(),
            alpha.join("keep.md"),
            alpha.join("overview.md"),
            projects.join("beta"),
        ] {
            match ensure_inside_vault_projects(&vault, &candidate) {
                Err(AppError::Validation(msg)) => {
                    assert!(msg.starts_with("Refused vault path"), "{msg}");
                    assert!(msg.contains(&projects.display().to_string()), "{msg}");
                    assert!(msg.contains("is a junction or symbolic link"), "{msg}");
                    /* The asset scope grants a plain projects folder only at startup */
                    assert!(msg.contains("start SaveThePlan again"), "{msg}");
                }
                other => panic!(
                    "expected a refusal for {}, got {other:?}",
                    candidate.display()
                ),
            }
        }

        let project = Project {
            id: "prj_alpha".to_string(),
            name: "Alpha".to_string(),
            slug: "alpha".to_string(),
            initials: "AL".to_string(),
            icon_image_path: None,
            icon_bg_hex: "#336699".to_string(),
            theme_preset_id: None,
            theme_accent_hex: None,
            theme_corner_style: None,
            theme_gradient_mode: None,
            overview_markdown: "# Alpha\n".to_string(),
            vault_folder_path: alpha.to_string_lossy().into_owned(),
            sort_order: 0,
            is_archived: false,
            created_at: 0,
            updated_at: 0,
        };
        assert!(matches!(
            sync_project_to_vault(&vault, &project),
            Err(AppError::Validation(_))
        ));
        assert!(remove_project_from_vault(&vault, &alpha).unwrap().is_none());
        assert!(matches!(
            stage_removal(&vault, &alpha),
            Err(AppError::Validation(_))
        ));
        assert_eq!(outside_tree(), before);
        assert_eq!(
            fs::read_to_string(outside.join("alpha").join("keep.md")).unwrap(),
            "keep"
        );

        /* A plain projects folder in its place is accepted again */
        fs::remove_dir(&projects).unwrap();
        fs::create_dir_all(&alpha).unwrap();
        ensure_inside_vault_projects(&vault, &alpha.join("overview.md")).unwrap();

        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn judges_a_missing_projects_folder_as_before() {
        let (sandbox, vault) = sandbox_with_vault();
        fs::remove_dir_all(vault.join("projects")).unwrap();

        let alpha = vault.join("projects").join("alpha");
        ensure_inside_vault_projects(&vault, &alpha).unwrap();
        ensure_inside_vault_projects(&vault, &alpha.join("overview.md")).unwrap();
        assert!(ensure_inside_vault_projects(&vault, &vault.join("index")).is_err());

        /* A file in place of the folder is refused like a link */
        fs::write(vault.join("projects"), "not a folder").unwrap();
        match ensure_inside_vault_projects(&vault, &alpha) {
            Err(AppError::Validation(msg)) => {
                assert!(msg.contains("is a file"), "{msg}");
                assert!(msg.contains("start SaveThePlan again"), "{msg}");
            }
            other => panic!("expected a refusal, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&sandbox);
    }
}

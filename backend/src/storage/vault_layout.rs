// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Deterministic Windows safe slug and file path builder for the Local Vault directory.
//! Sanitizes illegal Win32 characters and reserved device names such as CON, PRN, AUX, NUL,
//! COM1 through COM9, and LPT1 through LPT9.

use std::path::{Path, PathBuf};

const MAX_SLUG_CHARS: usize = 64;
const MAX_FILENAME_CHARS: usize = 100;

pub fn is_windows_reserved_stem(stem: &str) -> bool {
    let trimmed = stem.trim().trim_end_matches(['.', ' ']);
    let upper = trimmed.to_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "CONIN$"
            | "CONOUT$"
            | "COM0"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "COM\u{00B9}"
            | "COM\u{00B2}"
            | "COM\u{00B3}"
            | "LPT0"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
            | "LPT\u{00B9}"
            | "LPT\u{00B2}"
            | "LPT\u{00B3}"
    )
}

pub fn build_windows_safe_slug(raw_name: &str) -> String {
    let mut slug = String::new();
    let mut prev_was_underscore = false;

    for ch in raw_name.trim().chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                slug.push(lower);
            }
            prev_was_underscore = false;
        } else if !prev_was_underscore && !slug.is_empty() {
            slug.push('_');
            prev_was_underscore = true;
        }

        if slug.chars().count() >= MAX_SLUG_CHARS {
            break;
        }
    }

    let cleaned = slug.trim_matches(['_', '.', ' ']).to_string();
    let base = if cleaned.is_empty() {
        "item".to_string()
    } else {
        cleaned
    };

    if is_windows_reserved_stem(&base) {
        format!("safe_{base}")
    } else {
        base
    }
}

pub fn sanitize_windows_filename(raw_filename: &str) -> (String, String) {
    let leaf = raw_filename
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(raw_filename)
        .trim()
        .trim_end_matches(['.', ' ']);

    let (raw_stem, raw_ext) = match leaf.rfind('.') {
        Some(dot_idx) if dot_idx > 0 => (&leaf[..dot_idx], &leaf[dot_idx + 1..]),
        _ => (leaf, ""),
    };

    let clean_stem = sanitize_component_part(raw_stem, MAX_FILENAME_CHARS, "attachment");
    let safe_stem = if is_windows_reserved_stem(&clean_stem) {
        format!("safe_{clean_stem}")
    } else {
        clean_stem
    };

    let clean_ext: String = raw_ext
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(16)
        .map(|c| c.to_ascii_lowercase())
        .collect();

    if clean_ext.is_empty() {
        (safe_stem, String::new())
    } else {
        (format!("{safe_stem}.{clean_ext}"), clean_ext)
    }
}

fn sanitize_component_part(raw: &str, max_chars: usize, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;

    for ch in raw.chars() {
        let is_forbidden = matches!(
            ch,
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '-' | '\u{2013}' | '\u{2014}'
        ) || (ch as u32) <= 0x1F;

        if is_forbidden || ch.is_whitespace() {
            if !prev_underscore && !out.is_empty() {
                out.push('_');
                prev_underscore = true;
            }
        } else {
            out.push(ch);
            prev_underscore = false;
        }

        if out.chars().count() >= max_chars {
            break;
        }
    }

    let trimmed = out.trim_matches(['_', '.', ' ']).to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

pub fn sanitize_record_id_for_filename(record_id: &str) -> String {
    let sanitized = sanitize_component_part(record_id, 80, "record");
    if is_windows_reserved_stem(&sanitized) {
        format!("safe_{sanitized}")
    } else {
        sanitized
    }
}

pub fn project_vault_dir(vault_root: &Path, project_slug: &str) -> PathBuf {
    vault_root.join("projects").join(project_slug)
}

pub fn project_metadata_path(project_dir: &Path) -> PathBuf {
    project_dir.join("project.json")
}

pub fn project_overview_path(project_dir: &Path) -> PathBuf {
    project_dir.join("overview.md")
}

pub fn project_assets_dir(project_dir: &Path) -> PathBuf {
    project_dir.join("assets")
}

pub fn project_attachments_dir(project_dir: &Path) -> PathBuf {
    project_dir.join("attachments")
}

pub fn project_kanban_dir(project_dir: &Path) -> PathBuf {
    project_dir.join("kanban")
}

pub fn project_category_groups_path(project_dir: &Path) -> PathBuf {
    project_dir.join("category_groups.json")
}

pub fn project_kanban_columns_path(project_dir: &Path) -> PathBuf {
    project_kanban_dir(project_dir).join("columns.json")
}

pub fn kanban_task_file_path(project_dir: &Path, task_id: &str) -> PathBuf {
    let safe_id = sanitize_record_id_for_filename(task_id);
    project_kanban_dir(project_dir).join(format!("{safe_id}.json"))
}

pub fn category_vault_dir(project_dir: &Path, category_slug: &str) -> PathBuf {
    project_dir.join("categories").join(category_slug)
}

pub fn category_metadata_path(category_dir: &Path) -> PathBuf {
    category_dir.join("category.json")
}

pub fn category_entries_dir(category_dir: &Path) -> PathBuf {
    category_dir.join("entries")
}

pub fn entry_markdown_file_path(category_dir: &Path, entry_id: &str) -> PathBuf {
    let safe_id = sanitize_record_id_for_filename(entry_id);
    category_entries_dir(category_dir).join(format!("{safe_id}.md"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_reserved_windows_names_and_illegal_characters() {
        for reserved in ["CON", "prn", "Aux", "NUL", "COM1", "com9", "LPT1", "lpt4"] {
            let slug = build_windows_safe_slug(reserved);
            assert!(slug.starts_with("safe_"));
            assert!(!is_windows_reserved_stem(&slug));
        }

        let (fname_con, ext_con) = sanitize_windows_filename("CON.txt");
        assert_eq!(fname_con, "safe_CON.txt");
        assert_eq!(ext_con, "txt");

        let (fname_lpt, ext_lpt) = sanitize_windows_filename("lpt1.MD");
        assert_eq!(fname_lpt, "safe_lpt1.md");
        assert_eq!(ext_lpt, "md");

        let (fname_illegal, ext_illegal) =
            sanitize_windows_filename(r#"Design<>:"|?*Draft... .PNG  "#);
        assert_eq!(fname_illegal, "Design_Draft.png");
        assert_eq!(ext_illegal, "png");

        assert_eq!(build_windows_safe_slug("Save The Plan!!"), "save_the_plan");
        assert_eq!(build_windows_safe_slug("   ...   "), "item");
    }

    #[test]
    fn builds_deterministic_vault_paths() {
        let root = Path::new(r"C:\VaultRoot");
        let p_dir = project_vault_dir(root, "alpha_core");
        assert_eq!(p_dir, PathBuf::from(r"C:\VaultRoot\projects\alpha_core"));
        assert_eq!(
            project_overview_path(&p_dir),
            PathBuf::from(r"C:\VaultRoot\projects\alpha_core\overview.md")
        );

        let c_dir = category_vault_dir(&p_dir, "general");
        assert_eq!(
            entry_markdown_file_path(&c_dir, "entry_01"),
            PathBuf::from(
                r"C:\VaultRoot\projects\alpha_core\categories\general\entries\entry_01.md"
            )
        );
        assert_eq!(
            kanban_task_file_path(&p_dir, "task_01"),
            PathBuf::from(r"C:\VaultRoot\projects\alpha_core\kanban\task_01.json")
        );
    }
}

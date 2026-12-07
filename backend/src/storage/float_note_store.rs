// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Files of floating notes below `<vault>\notes`: one folder per note with the human readable
//! mirror (`note.md`, `note.json`), the images (`images\<blake3>.<ext>`) and the plugin
//! documents (`plugins\<plugin id>.<view id>.json`). Every path is built from validated ids and
//! hashes and checked to lie strictly inside a plain `<vault>\notes` folder before anything is
//! written. Writes are atomic (flushed temporary file + MoveFileExW); removals go through the
//! vault trash after the database change committed.
//!
//! Layout (additive, nothing outside `<vault>\notes` changes):
//! ```text
//! <vault>\notes\<note id>\note.md                  title, ids, times, text, image links
//! <vault>\notes\<note id>\note.json                metadata, image list, canvas layout
//! <vault>\notes\<note id>\images\<blake3>.<ext>    image bytes (png, jpg, gif, webp, bmp)
//! <vault>\notes\<note id>\plugins\<p>.<v>.json     plugin documents, opaque JSON
//! ```

use crate::db::float_notes_repo::{
    ensure_image_id, ensure_note_id, is_valid_plugin_id, is_valid_plugin_view_id,
    FLOAT_NOTE_IMAGE_NAME_MAX_CHARS,
};
use crate::domain::float_note_models::FloatNote;
use crate::error::AppError;
use crate::storage::atomic_io::{write_bytes_atomically, write_string_atomically};
use crate::storage::path_safety::ensure_strictly_inside;
use crate::storage::vault_trash::{stage_file_removal, stage_removal};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub const VAULT_NOTES_DIR_NAME: &str = "notes";
/// Largest image a floating note accepts (dropped, picked or pasted)
pub const FLOAT_NOTE_IMAGE_MAX_BYTES: u64 = 30 * 1024 * 1024;

pub fn notes_root(vault_root: &Path) -> PathBuf {
    vault_root.join(VAULT_NOTES_DIR_NAME)
}

pub fn note_dir(vault_root: &Path, note_id: &str) -> Result<PathBuf, AppError> {
    ensure_note_id(note_id)?;
    Ok(notes_root(vault_root).join(note_id))
}

fn is_blake3_hex(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn ensure_image_ext(ext: &str) -> Result<(), AppError> {
    if matches!(ext, "png" | "jpg" | "gif" | "webp" | "bmp") {
        Ok(())
    } else {
        Err(AppError::Validation(
            "Unsupported image type for a floating note".to_string(),
        ))
    }
}

pub fn note_image_path(
    vault_root: &Path,
    note_id: &str,
    blake3_hash: &str,
    file_ext: &str,
) -> Result<PathBuf, AppError> {
    if !is_blake3_hex(blake3_hash) {
        return Err(AppError::Validation("Invalid image hash".to_string()));
    }
    ensure_image_ext(file_ext)?;
    Ok(note_dir(vault_root, note_id)?
        .join("images")
        .join(format!("{blake3_hash}.{file_ext}")))
}

pub fn plugin_doc_mirror_path(
    vault_root: &Path,
    note_id: &str,
    plugin_id: &str,
    view_id: &str,
) -> Result<PathBuf, AppError> {
    if !is_valid_plugin_id(plugin_id) || !is_valid_plugin_view_id(view_id) {
        return Err(AppError::Validation(
            "Invalid plugin or plugin view id".to_string(),
        ));
    }
    Ok(note_dir(vault_root, note_id)?
        .join("plugins")
        .join(format!("{plugin_id}.{view_id}.json")))
}

/// Creates `<vault>\notes` when it is missing. The folder must be a plain folder: a junction or
/// symbolic link there would move every note write to its target, so it is refused, like the
/// projects folder.
pub fn ensure_plain_notes_folder(vault_root: &Path) -> Result<PathBuf, AppError> {
    let root = notes_root(vault_root);
    match fs::symlink_metadata(&root) {
        Ok(meta) if meta.is_dir() => Ok(root),
        Ok(_) => Err(AppError::Validation(format!(
            "The Local Vault folder {} is not a plain folder. SaveThePlan writes floating notes only below a plain notes folder: close SaveThePlan, put a plain folder in its place and start SaveThePlan again",
            root.display()
        ))),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(&root)?;
            Ok(root)
        }
        Err(err) => Err(AppError::Storage(format!(
            "The Local Vault folder {} cannot be resolved: {err}",
            root.display()
        ))),
    }
}

/// Fails unless `candidate` lies strictly inside a plain `<vault>\notes` folder.
pub fn ensure_inside_vault_notes(vault_root: &Path, candidate: &Path) -> Result<(), AppError> {
    let root = ensure_plain_notes_folder(vault_root)?;
    ensure_strictly_inside(&root, candidate)
}

/// The files a note writes for its mirror, checked before the database step.
pub fn ensure_note_write_targets(vault_root: &Path, note_id: &str) -> Result<(), AppError> {
    let dir = note_dir(vault_root, note_id)?;
    for target in [
        dir.join("note.md"),
        dir.join("note.json"),
        dir.join("images").join("probe.png"),
        dir.join("plugins").join("probe.json"),
    ] {
        ensure_inside_vault_notes(vault_root, &target)?;
    }
    Ok(())
}

/// Image type and size read from the first bytes; the file extension is never trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SniffedImage {
    pub ext: &'static str,
    pub mime: &'static str,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

fn be_u16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?])))
}

fn le_u16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?])))
}

fn be_u32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
        *b.get(at + 2)?,
        *b.get(at + 3)?,
    ]))
}

fn le_u32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
        *b.get(at + 2)?,
        *b.get(at + 3)?,
    ]))
}

fn le_u24(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes([*b.get(at)?, *b.get(at + 1)?, *b.get(at + 2)?, 0]))
}

fn positive(v: Option<u32>) -> Option<u32> {
    v.filter(|n| *n > 0 && *n <= 1_000_000)
}

fn jpeg_dimensions(b: &[u8]) -> (Option<u32>, Option<u32>) {
    let mut pos = 2;
    while pos + 3 < b.len() {
        if b[pos] != 0xFF {
            return (None, None);
        }
        let marker = b[pos + 1];
        if marker == 0xFF {
            pos += 1;
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            pos += 2;
            continue;
        }
        let Some(len) = be_u16(b, pos + 2) else {
            return (None, None);
        };
        let is_sof = matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF);
        if is_sof {
            return (positive(be_u16(b, pos + 7)), positive(be_u16(b, pos + 5)));
        }
        if len < 2 {
            return (None, None);
        }
        pos += 2 + len as usize;
    }
    (None, None)
}

/// Recognizes PNG, JPEG, GIF, WebP and BMP. Anything else (SVG included, which can carry
/// scripts) is refused by the callers.
pub fn sniff_image(b: &[u8]) -> Option<SniffedImage> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        let has_ihdr = b.get(12..16) == Some(b"IHDR");
        return Some(SniffedImage {
            ext: "png",
            mime: "image/png",
            width: if has_ihdr { positive(be_u32(b, 16)) } else { None },
            height: if has_ihdr { positive(be_u32(b, 20)) } else { None },
        });
    }
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        let (width, height) = jpeg_dimensions(b);
        return Some(SniffedImage {
            ext: "jpg",
            mime: "image/jpeg",
            width,
            height,
        });
    }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        return Some(SniffedImage {
            ext: "gif",
            mime: "image/gif",
            width: positive(le_u16(b, 6)),
            height: positive(le_u16(b, 8)),
        });
    }
    if b.len() >= 16 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        let (width, height) = match &b[12..16] {
            b"VP8 " => (
                positive(le_u16(b, 26).map(|v| v & 0x3FFF)),
                positive(le_u16(b, 28).map(|v| v & 0x3FFF)),
            ),
            b"VP8L" if b.get(20) == Some(&0x2F) => {
                let bits = le_u32(b, 21);
                (
                    positive(bits.map(|v| (v & 0x3FFF) + 1)),
                    positive(bits.map(|v| ((v >> 14) & 0x3FFF) + 1)),
                )
            }
            b"VP8X" => (
                positive(le_u24(b, 24).map(|v| v + 1)),
                positive(le_u24(b, 27).map(|v| v + 1)),
            ),
            _ => (None, None),
        };
        return Some(SniffedImage {
            ext: "webp",
            mime: "image/webp",
            width,
            height,
        });
    }
    if b.starts_with(b"BM") && b.len() >= 26 {
        let header_size = le_u32(b, 14).unwrap_or(0);
        let (width, height) = if header_size == 12 {
            (positive(le_u16(b, 18)), positive(le_u16(b, 20)))
        } else if header_size >= 40 {
            let w = le_u32(b, 18).map(|v| v as i32).map(|v| v.unsigned_abs());
            let h = le_u32(b, 22).map(|v| v as i32).map(|v| v.unsigned_abs());
            (positive(w), positive(h))
        } else {
            (None, None)
        };
        return Some(SniffedImage {
            ext: "bmp",
            mime: "image/bmp",
            width,
            height,
        });
    }
    None
}

/// Reads an image the user dropped or picked: a regular file of at most 30 MiB.
pub fn read_source_image_file(path: &Path) -> Result<Vec<u8>, AppError> {
    let meta = fs::metadata(path).map_err(|err| {
        AppError::Validation(format!(
            "The image file does not exist or cannot be read: {err}"
        ))
    })?;
    if !meta.is_file() {
        return Err(AppError::Validation(
            "Only image files can be added to a floating note".to_string(),
        ));
    }
    if meta.len() > FLOAT_NOTE_IMAGE_MAX_BYTES {
        return Err(AppError::Validation(
            "Images larger than 30 MB cannot be added to a floating note".to_string(),
        ));
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)?
        .take(FLOAT_NOTE_IMAGE_MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > FLOAT_NOTE_IMAGE_MAX_BYTES {
        return Err(AppError::Validation(
            "Images larger than 30 MB cannot be added to a floating note".to_string(),
        ));
    }
    Ok(bytes)
}

/// Original file names are shown only; they never name a file in the vault.
pub fn sanitize_image_display_name(raw: &str, fallback_ext: &str) -> String {
    let leaf = raw.rsplit(['\\', '/']).next().unwrap_or("");
    let cleaned: String = leaf
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(FLOAT_NOTE_IMAGE_NAME_MAX_CHARS)
        .collect();
    if cleaned.is_empty() {
        format!("image.{fallback_ext}")
    } else {
        cleaned
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredNoteImage {
    pub blake3_hash: String,
    pub ext: &'static str,
    pub mime: &'static str,
    pub byte_size: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub path: PathBuf,
}

/// Writes image bytes as `<note>\images\<blake3>.<ext>`, reusing an identical file of the same
/// note. Fails for anything that is not a PNG, JPEG, GIF, WebP or BMP image.
pub fn store_note_image_bytes(
    vault_root: &Path,
    note_id: &str,
    bytes: &[u8],
) -> Result<StoredNoteImage, AppError> {
    if bytes.is_empty() {
        return Err(AppError::Validation("The image is empty".to_string()));
    }
    if bytes.len() as u64 > FLOAT_NOTE_IMAGE_MAX_BYTES {
        return Err(AppError::Validation(
            "Images larger than 30 MB cannot be added to a floating note".to_string(),
        ));
    }
    let sniffed = sniff_image(bytes).ok_or_else(|| {
        AppError::Validation(
            "Only PNG, JPEG, GIF, WebP and BMP images can be added to a floating note".to_string(),
        )
    })?;
    let blake3_hash = blake3::hash(bytes).to_hex().to_string();
    let path = note_image_path(vault_root, note_id, &blake3_hash, sniffed.ext)?;
    ensure_inside_vault_notes(vault_root, &path)?;
    let already_there = fs::symlink_metadata(&path)
        .is_ok_and(|meta| meta.is_file() && meta.len() == bytes.len() as u64);
    if !already_there {
        write_bytes_atomically(&path, bytes)?;
    }
    Ok(StoredNoteImage {
        blake3_hash,
        ext: sniffed.ext,
        mime: sniffed.mime,
        byte_size: bytes.len() as i64,
        width: sniffed.width.map(i64::from),
        height: sniffed.height.map(i64::from),
        path,
    })
}

/// Reads a stored image of a note, for plugin views that get image bytes over postMessage.
pub fn read_note_image_bytes(
    vault_root: &Path,
    note_id: &str,
    image_id: &str,
    blake3_hash: &str,
    file_ext: &str,
) -> Result<Vec<u8>, AppError> {
    ensure_image_id(image_id)?;
    let path = note_image_path(vault_root, note_id, blake3_hash, file_ext)?;
    ensure_inside_vault_notes(vault_root, &path)?;
    let meta = fs::symlink_metadata(&path).map_err(|err| {
        AppError::Storage(format!("The image file of this note is missing: {err}"))
    })?;
    if !meta.is_file() || meta.len() > FLOAT_NOTE_IMAGE_MAX_BYTES {
        return Err(AppError::Storage(
            "The image file of this note cannot be read".to_string(),
        ));
    }
    Ok(fs::read(&path)?)
}

/* Markdown image text: brackets and line breaks would end the link early */
fn markdown_label(raw: &str) -> String {
    raw.chars()
        .map(|c| match c {
            '[' | ']' | '\r' | '\n' => ' ',
            other => other,
        })
        .collect()
}

fn render_note_markdown(note: &FloatNote) -> String {
    let mut doc = String::new();
    let title = if note.title.trim().is_empty() {
        "Floating note"
    } else {
        note.title.as_str()
    };
    doc.push_str(&format!("# {title}\n\n"));
    doc.push_str(&format!("* Floating note ID: `{}`\n", note.id));
    doc.push_str(&format!("* Created At (UTC ms): `{}`\n", note.created_at));
    doc.push_str(&format!("* Updated At (UTC ms): `{}`\n", note.updated_at));
    doc.push_str(&format!("* Revision: `{}`\n\n", note.revision));
    doc.push_str(&note.body);
    if !note.body.ends_with('\n') {
        doc.push('\n');
    }
    if !note.images.is_empty() {
        doc.push_str("\n## Images\n\n");
        for image in &note.images {
            let file = Path::new(&image.file_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            doc.push_str(&format!(
                "![{}](images/{file})\n",
                markdown_label(&image.name)
            ));
        }
    }
    doc
}

fn render_note_json(note: &FloatNote) -> Result<String, AppError> {
    let canvas: serde_json::Value =
        serde_json::from_str(&note.canvas_json).unwrap_or_else(|_| serde_json::json!({}));
    let images: Vec<serde_json::Value> = note
        .images
        .iter()
        .map(|image| {
            let file = Path::new(&image.file_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            serde_json::json!({
                "id": image.id,
                "file": format!("images/{file}"),
                "name": image.name,
                "mime": image.mime,
                "byteSize": image.byte_size,
                "width": image.width,
                "height": image.height,
                "sortOrder": image.sort_order,
                "createdAt": image.created_at,
            })
        })
        .collect();
    let plugin_docs: Vec<serde_json::Value> = note
        .plugin_docs
        .iter()
        .map(|doc| {
            serde_json::json!({
                "pluginId": doc.plugin_id,
                "viewId": doc.view_id,
                "file": format!("plugins/{}.{}.json", doc.plugin_id, doc.view_id),
                "revision": doc.revision,
                "updatedAt": doc.updated_at,
            })
        })
        .collect();
    let value = serde_json::json!({
        "format": "savetheplan-float-note",
        "version": 1,
        "id": note.id,
        "title": note.title,
        "viewMode": note.view_mode,
        "revision": note.revision,
        "isPinned": note.is_pinned,
        "opacityPercent": note.opacity_percent,
        "createdAt": note.created_at,
        "updatedAt": note.updated_at,
        "images": images,
        "canvas": canvas,
        "pluginDocs": plugin_docs,
    });
    Ok(serde_json::to_string_pretty(&value)?)
}

/// Rewrites `note.md` and `note.json` of a note from its stored state.
pub fn write_note_mirror(vault_root: &Path, note: &FloatNote) -> Result<(), AppError> {
    let dir = note_dir(vault_root, &note.id)?;
    let md_path = dir.join("note.md");
    let json_path = dir.join("note.json");
    ensure_inside_vault_notes(vault_root, &md_path)?;
    ensure_inside_vault_notes(vault_root, &json_path)?;
    write_string_atomically(&md_path, &render_note_markdown(note))?;
    write_string_atomically(&json_path, &render_note_json(note)?)
}

/// Mirrors one plugin document as `plugins\<plugin id>.<view id>.json`.
pub fn write_plugin_doc_mirror(
    vault_root: &Path,
    note_id: &str,
    plugin_id: &str,
    view_id: &str,
    doc_json: &str,
) -> Result<(), AppError> {
    let path = plugin_doc_mirror_path(vault_root, note_id, plugin_id, view_id)?;
    ensure_inside_vault_notes(vault_root, &path)?;
    write_string_atomically(&path, doc_json)
}

/// Removes the file of an image whose record is already deleted. Best effort: a file that is
/// in use stays and is reported.
pub fn remove_note_image_file(
    vault_root: &Path,
    note_id: &str,
    blake3_hash: &str,
    file_ext: &str,
) -> Result<(), AppError> {
    let path = note_image_path(vault_root, note_id, blake3_hash, file_ext)?;
    ensure_inside_vault_notes(vault_root, &path)?;
    if let Some(staged) = stage_file_removal(vault_root, &path)? {
        staged.purge();
    }
    Ok(())
}

/// Removes the whole folder of a note whose record is already deleted. Best effort, see
/// [`remove_note_image_file`]; a crash in between leaves the item in the vault trash, which the
/// next start purges because no database row refers to it any more.
pub fn remove_note_folder(vault_root: &Path, note_id: &str) -> Result<(), AppError> {
    let dir = note_dir(vault_root, note_id)?;
    ensure_inside_vault_notes(vault_root, &dir)?;
    if let Some(staged) = stage_removal(vault_root, &dir)? {
        staged.purge();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::float_note_models::{FloatNoteImage, FloatNotePluginDocInfo};
    use std::env;
    use uuid::Uuid;

    fn sandbox() -> PathBuf {
        let dir = env::temp_dir().join(format!(
            "stp_float_{}",
            &Uuid::new_v4().simple().to_string()[..12]
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn tiny_png(width: u32, height: u32) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&width.to_be_bytes());
        b.extend_from_slice(&height.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    #[test]
    fn sniffs_supported_images_and_their_sizes() {
        let png = sniff_image(&tiny_png(640, 480)).unwrap();
        assert_eq!((png.ext, png.width, png.height), ("png", Some(640), Some(480)));

        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&[0x20, 0x03, 0x58, 0x02, 0, 0, 0]);
        let gif = sniff_image(&gif).unwrap();
        assert_eq!((gif.ext, gif.width, gif.height), ("gif", Some(800), Some(600)));

        /* SOI, APP0 (length 16), SOF0 with height 300 and width 400 */
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        jpg.extend_from_slice(&[0; 14]);
        jpg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x2C, 0x01, 0x90, 0x03]);
        let jpg = sniff_image(&jpg).unwrap();
        assert_eq!((jpg.ext, jpg.width, jpg.height), ("jpg", Some(400), Some(300)));

        let mut webp = b"RIFF\0\0\0\0WEBPVP8X".to_vec();
        webp.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 0]);
        webp.extend_from_slice(&[0x1F, 0x00, 0x00, 0x0F, 0x00, 0x00]);
        let webp = sniff_image(&webp).unwrap();
        assert_eq!((webp.ext, webp.width, webp.height), ("webp", Some(32), Some(16)));

        let mut bmp = b"BM".to_vec();
        bmp.extend_from_slice(&[0; 12]);
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&120i32.to_le_bytes());
        bmp.extend_from_slice(&(-90i32).to_le_bytes());
        let bmp = sniff_image(&bmp).unwrap();
        assert_eq!((bmp.ext, bmp.width, bmp.height), ("bmp", Some(120), Some(90)));

        assert!(sniff_image(b"<svg xmlns='http://www.w3.org/2000/svg'><script/></svg>").is_none());
        assert!(sniff_image(b"MZ\x90\x00").is_none());
        assert!(sniff_image(&[]).is_none());
    }

    #[test]
    fn stores_images_once_and_writes_the_mirror_inside_the_notes_folder() {
        let vault = sandbox();
        let note_id = Uuid::new_v4().simple().to_string();
        let png = tiny_png(2, 3);

        let first = store_note_image_bytes(&vault, &note_id, &png).unwrap();
        let second = store_note_image_bytes(&vault, &note_id, &png).unwrap();
        assert_eq!(first, second);
        assert!(first
            .path
            .starts_with(vault.join("notes").join(&note_id).join("images")));
        assert_eq!(fs::read(&first.path).unwrap(), png);
        assert!(store_note_image_bytes(&vault, &note_id, b"plain text").is_err());
        assert!(store_note_image_bytes(&vault, "..", &png).is_err());

        let note = FloatNote {
            id: note_id.clone(),
            title: "Call [notes]".to_string(),
            body: "Budget 42k\n#budget".to_string(),
            view_mode: "workbench".to_string(),
            canvas_json: "{\"cards\":{}}".to_string(),
            revision: 3,
            is_pinned: true,
            opacity_percent: 80,
            created_at: 1,
            updated_at: 2,
            images: vec![FloatNoteImage {
                id: Uuid::new_v4().simple().to_string(),
                name: "shot ]x[.png".to_string(),
                mime: "image/png".to_string(),
                byte_size: png.len() as i64,
                width: Some(2),
                height: Some(3),
                sort_order: 0,
                file_path: first.path.to_string_lossy().to_string(),
                created_at: 1,
            }],
            plugin_docs: vec![FloatNotePluginDocInfo {
                plugin_id: "whiteboard".to_string(),
                view_id: "board".to_string(),
                revision: 1,
                updated_at: 2,
            }],
        };
        write_note_mirror(&vault, &note).unwrap();
        let md = fs::read_to_string(vault.join("notes").join(&note_id).join("note.md")).unwrap();
        assert!(md.starts_with("# Call [notes]\n"));
        assert!(md.contains("Budget 42k\n#budget"));
        assert!(md.contains(&format!("![shot  x .png](images/{}.png)", first.blake3_hash)));
        let json: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(vault.join("notes").join(&note_id).join("note.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(json["format"], "savetheplan-float-note");
        assert_eq!(json["canvas"]["cards"], serde_json::json!({}));
        assert_eq!(json["pluginDocs"][0]["file"], "plugins/whiteboard.board.json");

        write_plugin_doc_mirror(&vault, &note_id, "whiteboard", "board", "{}").unwrap();
        assert!(write_plugin_doc_mirror(&vault, &note_id, "../x", "board", "{}").is_err());

        remove_note_image_file(&vault, &note_id, &first.blake3_hash, "png").unwrap();
        assert!(!first.path.exists());
        remove_note_folder(&vault, &note_id).unwrap();
        assert!(!vault.join("notes").join(&note_id).exists());

        let _ = fs::remove_dir_all(&vault);
    }

    #[test]
    fn refuses_a_notes_folder_that_is_a_file() {
        let vault = sandbox();
        fs::write(vault.join("notes"), b"not a folder").unwrap();
        let note_id = Uuid::new_v4().simple().to_string();
        assert!(store_note_image_bytes(&vault, &note_id, &tiny_png(1, 1)).is_err());
        let _ = fs::remove_dir_all(&vault);
    }

    #[test]
    fn cleans_display_names() {
        assert_eq!(sanitize_image_display_name("C:\\x\\shot.png", "png"), "shot.png");
        assert_eq!(sanitize_image_display_name("a\nb.png", "png"), "a b.png");
        assert_eq!(sanitize_image_display_name("", "gif"), "image.gif");
    }
}

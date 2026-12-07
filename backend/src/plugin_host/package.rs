// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Strict parser of `.stpplugin` packages (plugin API v1): one UTF-8 JSON document with a
//! manifest and up to 32 text files. Anything the contract does not allow is refused: unknown
//! keys, other file types, unsafe paths, oversized content, another API version or a plugin that
//! needs a newer app. The package is data only; nothing in it is executed by the app itself.

use crate::error::AppError;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

pub const PACKAGE_FORMAT: &str = "savetheplan-plugin";
pub const PACKAGE_FORMAT_VERSION: u64 = 1;
pub const PLUGIN_API_VERSION: u64 = 1;
pub const MAX_PACKAGE_BYTES: usize = 12 * 1024 * 1024;
pub const MAX_PACKAGE_FILES: usize = 32;
pub const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TOTAL_FILE_BYTES: usize = 8 * 1024 * 1024;
pub const APP_LOCALES: [&str; 12] = [
    "en", "de", "es", "fr", "it", "pt", "nl", "pl", "tr", "ru", "ja", "zh",
];
const RESERVED_PLUGIN_IDS: [&str; 7] = [
    "stp",
    "savetheplan",
    "core",
    "app",
    "system",
    "workbench",
    "canvas",
];
const VIEW_ICONS: [&str; 6] = ["board", "canvas", "list", "grid", "chart", "pen"];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginViewContribution {
    pub id: String,
    pub icon: String,
    pub title: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u64,
    pub min_app_version: String,
    pub author: String,
    pub license: String,
    pub description: BTreeMap<String, String>,
    pub entry: String,
    pub float_note_views: Vec<PluginViewContribution>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginFile {
    pub path: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginPackage {
    pub manifest: PluginManifest,
    /// Keyed by the lower case path, which is how the protocol handler looks files up
    pub files: BTreeMap<String, PluginFile>,
}

fn invalid(reason: impl Into<String>) -> AppError {
    AppError::Validation(format!("This plugin file is not valid: {}", reason.into()))
}

/// `1.2.3` with one to four digits per part.
pub fn parse_version(raw: &str) -> Option<(u32, u32, u32)> {
    let mut parts = raw.split('.');
    let mut next = || -> Option<u32> {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 4 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let version = (next()?, next()?, next()?);
    if parts.next().is_some() {
        return None;
    }
    Some(version)
}

pub fn is_valid_manifest_plugin_id(id: &str) -> bool {
    crate::db::float_notes_repo::is_valid_plugin_id(id) && !RESERVED_PLUGIN_IDS.contains(&id)
}

fn is_reserved_device_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = upper.as_bytes();
    bytes.len() == 4
        && (upper.starts_with("COM") || upper.starts_with("LPT"))
        && bytes[3].is_ascii_digit()
}

fn is_valid_path_segment(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 || !bytes[0].is_ascii_alphanumeric() {
        return false;
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return false;
    }
    if segment.ends_with('.') {
        return false;
    }
    let stem = segment.split('.').next().unwrap_or(segment);
    !is_reserved_device_name(stem)
}

/// MIME type of an allowed package file, by its lower case extension.
pub fn mime_for_path(path: &str) -> Option<&'static str> {
    let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
    match ext.as_str() {
        "html" => Some("text/html; charset=utf-8"),
        "js" => Some("text/javascript; charset=utf-8"),
        "css" => Some("text/css; charset=utf-8"),
        "json" => Some("application/json; charset=utf-8"),
        "svg" => Some("image/svg+xml"),
        "txt" => Some("text/plain; charset=utf-8"),
        "md" => Some("text/markdown; charset=utf-8"),
        _ => None,
    }
}

/// 1 to 4 segments joined by `/`, each `^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$`, no trailing dot, no
/// reserved Windows device name, and an allowed extension.
pub fn is_valid_package_path(path: &str) -> bool {
    let segments: Vec<&str> = path.split('/').collect();
    (1..=4).contains(&segments.len())
        && segments.iter().all(|s| is_valid_path_segment(s))
        && mime_for_path(path).is_some()
}

fn take_object(value: Value, what: &str) -> Result<Map<String, Value>, AppError> {
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(invalid(format!("{what} must be an object"))),
    }
}

fn ensure_only_keys(map: &Map<String, Value>, allowed: &[&str], what: &str) -> Result<(), AppError> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid(format!("{what} has the unknown key \"{key}\"")));
        }
    }
    Ok(())
}

fn take_string(map: &mut Map<String, Value>, key: &str, what: &str) -> Result<String, AppError> {
    match map.remove(key) {
        Some(Value::String(s)) => Ok(s),
        Some(_) => Err(invalid(format!("{what}.{key} must be a string"))),
        None => Err(invalid(format!("{what}.{key} is missing"))),
    }
}

fn take_optional_string(
    map: &mut Map<String, Value>,
    key: &str,
    what: &str,
) -> Result<String, AppError> {
    match map.remove(key) {
        Some(Value::String(s)) => Ok(s),
        Some(_) => Err(invalid(format!("{what}.{key} must be a string"))),
        None => Ok(String::new()),
    }
}

fn take_u64(map: &mut Map<String, Value>, key: &str, what: &str) -> Result<u64, AppError> {
    map.remove(key)
        .and_then(|v| v.as_u64())
        .ok_or_else(|| invalid(format!("{what}.{key} must be a whole number")))
}

fn take_localized(
    map: &mut Map<String, Value>,
    key: &str,
    what: &str,
    max_chars: usize,
) -> Result<BTreeMap<String, String>, AppError> {
    let raw = map
        .remove(key)
        .ok_or_else(|| invalid(format!("{what}.{key} is missing")))?;
    let object = take_object(raw, &format!("{what}.{key}"))?;
    if object.is_empty() || object.len() > 16 {
        return Err(invalid(format!("{what}.{key} needs 1 to 16 languages")));
    }
    let mut out = BTreeMap::new();
    for (locale, value) in object {
        let is_code = locale.len() == 2 && locale.bytes().all(|b| b.is_ascii_lowercase());
        if !is_code {
            return Err(invalid(format!("{what}.{key} has an invalid language code")));
        }
        let Value::String(text) = value else {
            return Err(invalid(format!("{what}.{key}.{locale} must be a string")));
        };
        let trimmed = text.trim();
        let count = trimmed.chars().count();
        if count == 0 || count > max_chars || trimmed.chars().any(char::is_control) {
            return Err(invalid(format!(
                "{what}.{key}.{locale} must have 1 to {max_chars} characters"
            )));
        }
        out.insert(locale, trimmed.to_string());
    }
    if !out.contains_key("en") {
        return Err(invalid(format!("{what}.{key} must contain English (en)")));
    }
    Ok(out)
}

fn bounded_text(value: String, max_chars: usize, what: &str, required: bool) -> Result<String, AppError> {
    let trimmed = value.trim().to_string();
    let count = trimmed.chars().count();
    if (required && count == 0) || count > max_chars || trimmed.chars().any(char::is_control) {
        let range = if required { "1" } else { "0" };
        return Err(invalid(format!("{what} must have {range} to {max_chars} characters")));
    }
    Ok(trimmed)
}

fn parse_manifest(value: Value, app_version: &str) -> Result<PluginManifest, AppError> {
    let mut map = take_object(value, "manifest")?;
    ensure_only_keys(
        &map,
        &[
            "id",
            "name",
            "version",
            "apiVersion",
            "minAppVersion",
            "author",
            "license",
            "description",
            "entry",
            "contributes",
        ],
        "manifest",
    )?;

    let id = take_string(&mut map, "id", "manifest")?;
    if !is_valid_manifest_plugin_id(&id) {
        return Err(invalid("manifest.id must match ^[a-z][a-z0-9-]{1,39}$ and not be reserved"));
    }
    let name = bounded_text(take_string(&mut map, "name", "manifest")?, 60, "manifest.name", true)?;
    let version = take_string(&mut map, "version", "manifest")?;
    if parse_version(&version).is_none() {
        return Err(invalid("manifest.version must look like 1.0.0"));
    }
    let api_version = take_u64(&mut map, "apiVersion", "manifest")?;
    if api_version != PLUGIN_API_VERSION {
        return Err(invalid(format!(
            "it needs plugin API {api_version}, this SaveThePlan version offers API {PLUGIN_API_VERSION}"
        )));
    }
    let min_app_version = take_string(&mut map, "minAppVersion", "manifest")?;
    let Some(min_app) = parse_version(&min_app_version) else {
        return Err(invalid("manifest.minAppVersion must look like 1.0.0"));
    };
    let current_app = parse_version(app_version).unwrap_or((0, 0, 0));
    if min_app > current_app {
        return Err(AppError::Validation(format!(
            "This plugin needs SaveThePlan {min_app_version} or newer (this is {app_version})"
        )));
    }
    let author = bounded_text(
        take_optional_string(&mut map, "author", "manifest")?,
        120,
        "manifest.author",
        false,
    )?;
    let license = bounded_text(
        take_optional_string(&mut map, "license", "manifest")?,
        80,
        "manifest.license",
        false,
    )?;
    let description = take_localized(&mut map, "description", "manifest", 300)?;
    let entry = take_string(&mut map, "entry", "manifest")?;
    if !is_valid_package_path(&entry) || !entry.to_ascii_lowercase().ends_with(".html") {
        return Err(invalid("manifest.entry must name an .html file of the package"));
    }

    let contributes = take_object(
        map.remove("contributes")
            .ok_or_else(|| invalid("manifest.contributes is missing"))?,
        "manifest.contributes",
    )?;
    ensure_only_keys(&contributes, &["floatNoteViews"], "manifest.contributes")?;
    let Some(Value::Array(raw_views)) = contributes.get("floatNoteViews").cloned() else {
        return Err(invalid("manifest.contributes.floatNoteViews must be a list"));
    };
    if raw_views.is_empty() || raw_views.len() > 4 {
        return Err(invalid("a plugin contributes 1 to 4 floating note views"));
    }
    let mut views = Vec::new();
    let mut seen = HashSet::new();
    for raw in raw_views {
        let mut view = take_object(raw, "view")?;
        ensure_only_keys(&view, &["id", "icon", "title"], "view")?;
        let view_id = take_string(&mut view, "id", "view")?;
        if !crate::db::float_notes_repo::is_valid_plugin_view_id(&view_id) || !seen.insert(view_id.clone()) {
            return Err(invalid("view ids must match ^[a-z][a-z0-9-]{0,31}$ and be unique"));
        }
        let icon = take_string(&mut view, "icon", "view")?;
        if !VIEW_ICONS.contains(&icon.as_str()) {
            return Err(invalid("view icon must be board, canvas, list, grid, chart or pen"));
        }
        let title = take_localized(&mut view, "title", "view", 40)?;
        views.push(PluginViewContribution {
            id: view_id,
            icon,
            title,
        });
    }

    Ok(PluginManifest {
        id,
        name,
        version,
        api_version,
        min_app_version,
        author,
        license,
        description,
        entry,
        float_note_views: views,
    })
}

/// Parses and validates a whole package. `app_version` is the running SaveThePlan version.
pub fn parse_package(raw: &[u8], app_version: &str) -> Result<PluginPackage, AppError> {
    if raw.len() > MAX_PACKAGE_BYTES {
        return Err(invalid("the file is larger than 12 MB"));
    }
    if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Err(invalid("the file starts with a byte order mark"));
    }
    let value: Value = serde_json::from_slice(raw).map_err(|_| invalid("it is not JSON"))?;
    let mut root = take_object(value, "the package")?;
    ensure_only_keys(&root, &["format", "formatVersion", "manifest", "files"], "the package")?;
    if take_string(&mut root, "format", "package")? != PACKAGE_FORMAT {
        return Err(invalid("it is not a SaveThePlan plugin"));
    }
    if take_u64(&mut root, "formatVersion", "package")? != PACKAGE_FORMAT_VERSION {
        return Err(invalid("its package format is not supported"));
    }
    let manifest = parse_manifest(
        root.remove("manifest")
            .ok_or_else(|| invalid("the manifest is missing"))?,
        app_version,
    )?;

    let Some(Value::Array(raw_files)) = root.remove("files") else {
        return Err(invalid("the file list is missing"));
    };
    if raw_files.is_empty() || raw_files.len() > MAX_PACKAGE_FILES {
        return Err(invalid("a plugin has 1 to 32 files"));
    }
    let mut files = BTreeMap::new();
    let mut total = 0usize;
    for raw_file in raw_files {
        let mut file = take_object(raw_file, "file")?;
        ensure_only_keys(&file, &["path", "content"], "file")?;
        let path = take_string(&mut file, "path", "file")?;
        if !is_valid_package_path(&path) {
            return Err(invalid(format!("the file path \"{path}\" is not allowed")));
        }
        let content = take_string(&mut file, "content", "file")?;
        if content.len() > MAX_FILE_BYTES {
            return Err(invalid(format!("{path} is larger than 4 MB")));
        }
        total += content.len();
        if total > MAX_TOTAL_FILE_BYTES {
            return Err(invalid("all files together are larger than 8 MB"));
        }
        let key = path.to_ascii_lowercase();
        let mime = mime_for_path(&path).ok_or_else(|| invalid("unsupported file type"))?;
        if files
            .insert(
                key,
                PluginFile {
                    path: path.clone(),
                    mime,
                    bytes: content.into_bytes(),
                },
            )
            .is_some()
        {
            return Err(invalid(format!("{path} appears twice")));
        }
    }
    if !files.contains_key(&manifest.entry.to_ascii_lowercase()) {
        return Err(invalid("the entry file is not part of the package"));
    }
    Ok(PluginPackage { manifest, files })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "format": "savetheplan-plugin",
            "formatVersion": 1,
            "manifest": {
                "id": "whiteboard",
                "name": "Whiteboard",
                "version": "1.0.0",
                "apiVersion": 1,
                "minAppVersion": "1.3.0",
                "author": "Studio DLLusion",
                "license": "PolyForm-Noncommercial-1.0.0",
                "description": { "en": "Infinite board", "de": "Unendliches Board" },
                "entry": "index.html",
                "contributes": {
                    "floatNoteViews": [
                        { "id": "board", "icon": "board", "title": { "en": "Whiteboard" } }
                    ]
                }
            },
            "files": [
                { "path": "index.html", "content": "<!doctype html>" },
                { "path": "plugin.js", "content": "void 0;" },
                { "path": "styles.css", "content": "body{}" }
            ]
        })
    }

    fn parse(value: &Value) -> Result<PluginPackage, AppError> {
        parse_package(serde_json::to_string(value).unwrap().as_bytes(), "1.3.0")
    }

    #[test]
    fn accepts_a_valid_package() {
        let package = parse(&sample()).unwrap();
        assert_eq!(package.manifest.id, "whiteboard");
        assert_eq!(package.manifest.float_note_views[0].id, "board");
        assert_eq!(package.files.len(), 3);
        assert_eq!(package.files["plugin.js"].mime, "text/javascript; charset=utf-8");
    }

    type Mutation = Box<dyn Fn(&mut Value)>;

    #[test]
    fn refuses_unsafe_or_unknown_content() {
        let cases: Vec<Mutation> = vec![
            Box::new(|v| v["manifest"]["id"] = json!("core")),
            Box::new(|v| v["manifest"]["id"] = json!("White")),
            Box::new(|v| v["manifest"]["apiVersion"] = json!(2)),
            Box::new(|v| v["manifest"]["minAppVersion"] = json!("9.0.0")),
            Box::new(|v| v["manifest"]["extra"] = json!(true)),
            Box::new(|v| v["manifest"]["description"] = json!({ "de": "nur deutsch" })),
            Box::new(|v| v["manifest"]["entry"] = json!("missing.html")),
            Box::new(|v| v["manifest"]["contributes"]["floatNoteViews"][0]["icon"] = json!("rocket")),
            Box::new(|v| v["files"][1]["path"] = json!("../plugin.js")),
            Box::new(|v| v["files"][1]["path"] = json!("con.js")),
            Box::new(|v| v["files"][1]["path"] = json!("tool.exe")),
            Box::new(|v| v["files"][1]["path"] = json!("a\\b.js")),
            Box::new(|v| v["files"][1]["path"] = json!("INDEX.html")),
            Box::new(|v| v["format"] = json!("zip")),
            Box::new(|v| v["files"][0]["mode"] = json!("0755")),
        ];
        for (n, mutate) in cases.iter().enumerate() {
            let mut value = sample();
            mutate(&mut value);
            assert!(parse(&value).is_err(), "case {n} must be refused");
        }
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(serde_json::to_string(&sample()).unwrap().as_bytes());
        assert!(parse_package(&bom, "1.3.0").is_err());
    }

    #[test]
    fn parses_versions_and_paths() {
        assert_eq!(parse_version("1.10.0"), Some((1, 10, 0)));
        assert_eq!(parse_version("1.0"), None);
        assert_eq!(parse_version("1.0.0.0"), None);
        assert_eq!(parse_version("1.a.0"), None);
        assert!(is_valid_package_path("assets/icons/x.svg"));
        assert!(!is_valid_package_path("a/b/c/d/e.js"));
        assert!(!is_valid_package_path(".hidden.js"));
        assert!(!is_valid_package_path("lpt1.txt"));
        assert!(!is_valid_package_path("name..js."));
    }
}

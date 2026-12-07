// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Domain models and validated value helpers for SaveThePlan workspace entities.

use crate::error::AppError;
use serde::{Deserialize, Serialize};

pub fn validate_hex_color(hex: &str) -> Result<String, AppError> {
    let trimmed = hex.trim();
    if trimmed.len() != 7 || !trimmed.starts_with('#') {
        return Err(AppError::Validation(
            "Color value must be a seven character hex code starting with #".to_string(),
        ));
    }
    if !trimmed[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Validation(
            "Color value must contain valid hexadecimal digits".to_string(),
        ));
    }
    Ok(trimmed.to_ascii_uppercase())
}

pub fn validate_non_empty_trimmed(value: &str, label: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!("{label} cannot be empty")));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub initials: String,
    pub icon_image_path: Option<String>,
    pub icon_bg_hex: String,
    pub theme_preset_id: Option<String>,
    pub theme_accent_hex: Option<String>,
    pub theme_corner_style: Option<CornerStyle>,
    pub theme_gradient_mode: Option<GradientMode>,
    pub overview_markdown: String,
    pub vault_folder_path: String,
    pub sort_order: i64,
    pub is_archived: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProjectInput {
    pub name: String,
    #[serde(default)]
    pub initials: Option<String>,
    #[serde(default)]
    pub icon_image_source_path: Option<String>,
    #[serde(default)]
    pub icon_bg_hex: Option<String>,
    #[serde(default)]
    pub theme_preset_id: Option<String>,
    #[serde(default)]
    pub theme_accent_hex: Option<String>,
    #[serde(default)]
    pub theme_corner_style: Option<CornerStyle>,
    #[serde(default)]
    pub theme_gradient_mode: Option<GradientMode>,
    #[serde(default)]
    pub overview_markdown: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProjectInput {
    pub id: String,
    pub name: String,
    pub initials: Option<String>,
    pub icon_image_source_path: Option<String>,
    pub clear_custom_icon: bool,
    pub icon_bg_hex: String,
    #[serde(default)]
    pub theme_preset_id: Option<String>,
    #[serde(default)]
    pub theme_accent_hex: Option<String>,
    #[serde(default)]
    pub theme_corner_style: Option<CornerStyle>,
    #[serde(default)]
    pub theme_gradient_mode: Option<GradientMode>,
    #[serde(default)]
    pub update_theme_fields: bool,
    pub overview_markdown: String,
    pub sort_order: i64,
    pub is_archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProjectThemeInput {
    pub project_id: String,
    #[serde(default)]
    pub theme_preset_id: Option<String>,
    #[serde(default)]
    pub theme_accent_hex: Option<String>,
    #[serde(default)]
    pub theme_corner_style: Option<CornerStyle>,
    #[serde(default)]
    pub theme_gradient_mode: Option<GradientMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryGroup {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub name_normalized: String,
    pub color_hex: Option<String>,
    pub sort_order: i64,
    pub is_collapsed: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCategoryGroupInput {
    pub project_id: String,
    pub name: String,
    #[serde(default)]
    pub color_hex: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCategoryGroupInput {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color_hex: Option<String>,
    #[serde(default)]
    pub clear_color: bool,
    pub is_collapsed: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryPlacementInput {
    pub id: String,
    pub group_id: Option<String>,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub project_id: String,
    pub group_id: Option<String>,
    pub name: String,
    pub name_normalized: String,
    pub slug: String,
    pub channel_symbol: String,
    pub description: String,
    pub color_hex: Option<String>,
    pub is_highlighted: bool,
    pub vault_folder_path: String,
    pub sort_order: i64,
    pub is_archived: bool,
    #[serde(default)]
    pub entry_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCategoryInput {
    pub project_id: String,
    pub name: String,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub channel_symbol: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub color_hex: Option<String>,
    #[serde(default)]
    pub is_highlighted: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCategoryInput {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub channel_symbol: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub color_hex: Option<String>,
    #[serde(default)]
    pub clear_color: bool,
    #[serde(default)]
    pub is_highlighted: Option<bool>,
    pub sort_order: i64,
    pub is_archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EntryContext {
    pub id: String,
    pub project_id: Option<String>,
    pub category_id: Option<String>,
    pub name: String,
    pub symbol: String,
    pub color_preset: String,
    pub color_hex: String,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewContextInput {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    pub name: String,
    pub symbol: String,
    pub color_preset: String,
    pub color_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateContextInput {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub color_preset: String,
    pub color_hex: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EntryType {
    pub id: String,
    pub project_id: Option<String>,
    pub category_id: Option<String>,
    pub name: String,
    pub symbol: String,
    pub color_preset: String,
    pub color_hex: String,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewEntryTypeInput {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    pub name: String,
    pub symbol: String,
    pub color_preset: String,
    pub color_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEntryTypeInput {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub color_preset: String,
    pub color_hex: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub entry_id: String,
    pub project_id: String,
    pub original_file_name: String,
    pub stored_vault_path: String,
    pub extension: String,
    pub byte_size: i64,
    pub blake3_hash: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StagedAttachment {
    pub original_file_name: String,
    pub stored_vault_path: String,
    pub extension: String,
    pub byte_size: i64,
    pub blake3_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Backlink {
    pub id: String,
    pub project_id: String,
    pub source_entry_id: String,
    pub source_category_id: String,
    pub source_category_name: Option<String>,
    pub source_entry_excerpt: Option<String>,
    pub target_category_id: Option<String>,
    pub target_category_name: String,
    pub target_name_normalized: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Topic {
    pub id: String,
    pub project_id: String,
    pub tag_normalized: String,
    pub display_tag: String,
    pub entry_count: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KanbanPriority {
    Low,
    Normal,
    High,
    Urgent,
}

impl KanbanPriority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Normal => "normal",
            Self::High => "high",
            Self::Urgent => "urgent",
        }
    }

    pub fn from_str_checked(value: &str) -> Result<Self, AppError> {
        match value {
            "low" => Ok(Self::Low),
            "normal" => Ok(Self::Normal),
            "high" => Ok(Self::High),
            "urgent" => Ok(Self::Urgent),
            other => Err(AppError::Validation(format!(
                "Invalid Kanban priority value: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EntryLinkedTask {
    pub task_id: String,
    pub title: String,
    pub column_id: String,
    pub column_slug: String,
    pub column_name: String,
    pub column_color_hex: String,
    pub is_done_column: bool,
    pub priority: KanbanPriority,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub project_id: String,
    pub category_id: String,
    pub context_id: Option<String>,
    pub context: Option<EntryContext>,
    pub entry_type_id: Option<String>,
    pub entry_type: Option<EntryType>,
    pub body_markdown: String,
    pub vault_file_path: String,
    pub is_pinned: bool,
    pub pinned_at: Option<i64>,
    pub attachments: Vec<Attachment>,
    pub topics: Vec<String>,
    pub outgoing_links: Vec<String>,
    pub linked_task: Option<EntryLinkedTask>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewEntryInput {
    pub project_id: String,
    pub category_id: String,
    pub context_id: Option<String>,
    pub entry_type_id: Option<String>,
    pub body_markdown: String,
    pub attachment_source_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEntryInput {
    pub id: String,
    pub context_id: Option<String>,
    pub entry_type_id: Option<String>,
    pub body_markdown: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KanbanColumn {
    pub id: String,
    pub project_id: String,
    pub slug: String,
    pub name: String,
    pub color_hex: String,
    pub is_done_column: bool,
    pub position: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewKanbanColumnInput {
    pub project_id: String,
    pub name: String,
    #[serde(default)]
    pub color_hex: Option<String>,
    #[serde(default)]
    pub is_done_column: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateKanbanColumnInput {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color_hex: Option<String>,
    #[serde(default)]
    pub is_done_column: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KanbanTask {
    pub id: String,
    pub project_id: String,
    pub column_id: String,
    pub column_name: String,
    pub column_color_hex: String,
    pub is_done_column: bool,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub source_entry_id: Option<String>,
    pub context_id: Option<String>,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: KanbanPriority,
    pub position: i64,
    pub vault_file_path: String,
    pub completed_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewKanbanTaskInput {
    pub project_id: String,
    #[serde(default)]
    pub column_id: Option<String>,
    pub category_id: Option<String>,
    pub source_entry_id: Option<String>,
    pub context_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    pub priority: Option<KanbanPriority>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateKanbanTaskInput {
    pub id: String,
    #[serde(default)]
    pub column_id: Option<String>,
    pub category_id: Option<String>,
    pub context_id: Option<String>,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub status: Option<String>,
    pub priority: KanbanPriority,
    pub position: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchHitKind {
    Entry,
    KanbanTask,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSearchHit {
    pub kind: SearchHitKind,
    pub item_id: String,
    pub project_id: String,
    pub project_name: String,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub title_or_preview: String,
    pub snippet: String,
    pub rank_score: f64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSearchResults {
    pub query: String,
    pub entry_hits: Vec<GlobalSearchHit>,
    pub kanban_hits: Vec<GlobalSearchHit>,
    pub total_count: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UiDensity {
    Compact,
    Normal,
    Spacious,
}

impl UiDensity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Normal => "normal",
            Self::Spacious => "spacious",
        }
    }

    pub fn from_str_checked(value: &str) -> Result<Self, AppError> {
        match value {
            "compact" => Ok(Self::Compact),
            "normal" => Ok(Self::Normal),
            "spacious" => Ok(Self::Spacious),
            other => Err(AppError::Validation(format!(
                "Invalid UI density mode: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CornerStyle {
    Sharp,
    Soft,
    Round,
}

impl CornerStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sharp => "sharp",
            Self::Soft => "soft",
            Self::Round => "round",
        }
    }

    pub fn from_str_checked(value: &str) -> Result<Self, AppError> {
        match value {
            "sharp" => Ok(Self::Sharp),
            "soft" => Ok(Self::Soft),
            "round" => Ok(Self::Round),
            other => Err(AppError::Validation(format!(
                "Invalid corner style mode: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum GradientMode {
    Flat,
    #[default]
    Subtle,
    Rich,
}

impl GradientMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Subtle => "subtle",
            Self::Rich => "rich",
        }
    }

    pub fn from_str_checked(value: &str) -> Result<Self, AppError> {
        match value {
            "flat" => Ok(Self::Flat),
            "subtle" => Ok(Self::Subtle),
            "rich" => Ok(Self::Rich),
            other => Err(AppError::Validation(format!(
                "Invalid gradient mode: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ThemePreset {
    pub id: String,
    pub name: String,
    pub sort_order: i64,
    pub is_high_contrast: bool,
    pub bg_rail_hex: String,
    pub bg_sidebar_hex: String,
    pub bg_primary_hex: String,
    pub bg_elevated_hex: String,
    pub bg_input_hex: String,
    pub text_primary_hex: String,
    pub text_secondary_hex: String,
    pub text_muted_hex: String,
    pub border_subtle_hex: String,
    pub accent_hex: String,
    pub success_hex: String,
    pub warning_hex: String,
    pub danger_hex: String,
}

fn default_true() -> bool {
    true
}

fn default_sidebar_width_px() -> i64 {
    256
}

fn default_language() -> String {
    "en".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ThemeSettings {
    pub active_preset_id: String,
    pub use_custom_accent: bool,
    pub custom_accent_hex: String,
    pub ui_density: UiDensity,
    pub sidebar_width_px: i64,
    pub corner_style: CornerStyle,
    pub gradient_mode: GradientMode,
    pub font_size_px: i64,
    pub category_color_theme_enabled: bool,
    pub server_themes_enabled: bool,
    pub show_channel_entry_counts: bool,
    pub language: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateThemeSettingsInput {
    pub active_preset_id: String,
    pub use_custom_accent: bool,
    pub custom_accent_hex: String,
    pub ui_density: UiDensity,
    #[serde(default = "default_sidebar_width_px")]
    pub sidebar_width_px: i64,
    pub corner_style: CornerStyle,
    #[serde(default)]
    pub gradient_mode: GradientMode,
    pub font_size_px: i64,
    #[serde(default = "default_true")]
    pub category_color_theme_enabled: bool,
    #[serde(default = "default_true")]
    pub server_themes_enabled: bool,
    #[serde(default = "default_true")]
    pub show_channel_entry_counts: bool,
    #[serde(default = "default_language")]
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ThemeStudioBundle {
    pub presets: Vec<ThemePreset>,
    pub settings: ThemeSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SecuritySettings {
    pub screen_protection_enabled: bool,
    pub is_window_protected_live: bool,
    pub password_lock_enabled: bool,
    pub is_app_locked: bool,
    pub ambient_seed_enabled: bool,
    pub last_ambient_seed_at: Option<i64>,
    pub privacy_veil_enabled: bool,
    pub auto_lock_minutes: i64,
    pub lock_on_minimize: bool,
    pub lock_on_session_lock: bool,
    pub clipboard_clear_seconds: i64,
    pub updated_at: i64,
}

pub const MAX_AUTO_LOCK_MINUTES: i64 = 1440;
pub const MAX_CLIPBOARD_CLEAR_SECONDS: i64 = 3600;

/* Switchable protections from the Settings dialog; all off by default */
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SecurityPreferencesInput {
    pub privacy_veil_enabled: bool,
    pub auto_lock_minutes: i64,
    pub lock_on_minimize: bool,
    pub lock_on_session_lock: bool,
    pub clipboard_clear_seconds: i64,
}

/* Which item an optional project (server) or channel password belongs to */
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ContentLockKind {
    Project,
    Category,
}

/* Ids of projects and channels that have a password, and which of them this session opened */
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContentLockState {
    pub locked_project_ids: Vec<String>,
    pub locked_category_ids: Vec<String>,
    pub unlocked_project_ids: Vec<String>,
    pub unlocked_category_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AmbientSeedSummary {
    pub projects_seeded: usize,
    pub entries_seeded: usize,
    pub tasks_seeded: usize,
    pub footprint_files_written: usize,
    pub completed_at_ms: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceSyncScope {
    Projects,
    Categories,
    Entries,
    Kanban,
    Metadata,
    Theme,
    Security,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSyncEvent {
    pub scope: WorkspaceSyncScope,
    pub project_id: Option<String>,
    pub category_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatusInfo {
    pub app_config_dir: String,
    pub active_vault_dir: String,
    pub sqlite_index_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectOverviewStats {
    pub project_id: String,
    pub categories_count: i64,
    pub total_entries_count: i64,
    pub planned_tasks_count: i64,
    pub in_progress_tasks_count: i64,
    pub done_tasks_count: i64,
    pub pinned_entries_count: i64,
    pub local_attachments_count: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackupTargetStatus {
    Idle,
    Running,
    Verified,
    Failed,
}

impl BackupTargetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Running => "running",
            Self::Verified => "verified",
            Self::Failed => "failed",
        }
    }

    pub fn from_str_checked(value: &str) -> Result<Self, AppError> {
        match value {
            "idle" => Ok(Self::Idle),
            "running" => Ok(Self::Running),
            "verified" => Ok(Self::Verified),
            "failed" => Ok(Self::Failed),
            other => Err(AppError::Validation(format!(
                "Invalid backup status: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupTarget {
    pub id: String,
    pub label: String,
    pub target_path: String,
    pub is_enabled: bool,
    pub interval_minutes: i64,
    pub max_snapshots: i64,
    pub last_backup_at: Option<i64>,
    pub last_verified_at: Option<i64>,
    pub last_status: BackupTargetStatus,
    pub last_error: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewBackupTargetInput {
    pub label: String,
    pub target_path: String,
    pub interval_minutes: Option<i64>,
    pub max_snapshots: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBackupTargetInput {
    pub id: String,
    pub label: String,
    pub target_path: String,
    pub is_enabled: bool,
    pub interval_minutes: i64,
    pub max_snapshots: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupSnapshot {
    pub id: String,
    pub target_id: String,
    pub snapshot_folder_name: String,
    pub manifest_blake3_hash: String,
    pub files_copied_count: i64,
    pub files_reused_count: i64,
    pub total_bytes: i64,
    pub is_hash_verified: bool,
    pub status: String,
    pub error_message: String,
    pub created_at: i64,
    pub verified_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileHashRecord {
    pub target_id: String,
    pub relative_vault_path: String,
    pub blake3_hash: String,
    pub byte_size: i64,
    pub last_snapshot_id: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotManifestFileItem {
    pub relative_vault_path: String,
    pub blake3_hash: String,
    pub byte_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotManifest {
    pub snapshot_id: String,
    pub target_id: String,
    pub snapshot_folder_name: String,
    pub created_at_ms: i64,
    pub verified_at_ms: i64,
    pub files_copied_count: usize,
    pub files_reused_count: usize,
    pub total_bytes: u64,
    pub manifest_blake3_hash: String,
    pub files: Vec<SnapshotManifestFileItem>,
}

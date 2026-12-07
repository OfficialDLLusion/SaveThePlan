// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository for the 34 local Dark and OLED Theme Studio presets, Appearance settings, and Security preferences.

use crate::domain::models::{
    validate_hex_color, CornerStyle, GradientMode, SecurityPreferencesInput, ThemePreset,
    ThemeSettings, ThemeStudioBundle, UiDensity, UpdateThemeSettingsInput, MAX_AUTO_LOCK_MINUTES,
    MAX_CLIPBOARD_CLEAR_SECONDS,
};
use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};

#[derive(Debug, Clone)]
pub struct StoredSecurityRecord {
    pub screen_protection_enabled: bool,
    pub password_lock_enabled: bool,
    pub password_hash: String,
    pub ambient_seed_enabled: bool,
    pub last_ambient_seed_at: Option<i64>,
    pub privacy_veil_enabled: bool,
    pub auto_lock_minutes: i64,
    pub lock_on_minimize: bool,
    pub lock_on_session_lock: bool,
    pub clipboard_clear_seconds: i64,
    pub updated_at: i64,
}

pub fn get_theme_studio_bundle(conn: &Connection) -> Result<ThemeStudioBundle, AppError> {
    let presets = list_theme_presets(conn)?;
    let settings = get_theme_settings(conn)?;
    Ok(ThemeStudioBundle { presets, settings })
}

pub fn list_theme_presets(conn: &Connection) -> Result<Vec<ThemePreset>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, sort_order, is_high_contrast,
                bg_rail_hex, bg_sidebar_hex, bg_primary_hex, bg_elevated_hex, bg_input_hex,
                text_primary_hex, text_secondary_hex, text_muted_hex, border_subtle_hex,
                accent_hex, success_hex, warning_hex, danger_hex
         FROM theme_presets
         ORDER BY sort_order ASC",
    )?;
    let rows = stmt.query_map([], map_preset_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn get_theme_preset_by_id(
    conn: &Connection,
    preset_id: &str,
) -> Result<ThemePreset, AppError> {
    conn.query_row(
        "SELECT id, name, sort_order, is_high_contrast,
                bg_rail_hex, bg_sidebar_hex, bg_primary_hex, bg_elevated_hex, bg_input_hex,
                text_primary_hex, text_secondary_hex, text_muted_hex, border_subtle_hex,
                accent_hex, success_hex, warning_hex, danger_hex
         FROM theme_presets
         WHERE id = ?1",
        params![preset_id],
        map_preset_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation(format!("Theme preset not found: {preset_id}")))
}

pub fn get_theme_settings(conn: &Connection) -> Result<ThemeSettings, AppError> {
    conn.query_row(
        "SELECT active_preset_id, use_custom_accent, custom_accent_hex,
                ui_density, sidebar_width_px, corner_style, gradient_mode, font_size_px,
                category_color_theme_enabled, server_themes_enabled, show_channel_entry_counts,
                language, updated_at
         FROM theme_settings
         WHERE id = 1",
        [],
        |row| {
            let use_custom_int: i64 = row.get(1)?;
            let density_raw: String = row.get(3)?;
            let sidebar_width_px: i64 = row.get(4)?;
            let corner_raw: String = row.get(5)?;
            let grad_raw: String = row.get(6)?;
            let cat_theme_int: i64 = row.get(8)?;
            let server_themes_int: i64 = row.get(9)?;
            let show_counts_int: i64 = row.get(10)?;
            let language_raw: String = row.get(11)?;

            Ok(ThemeSettings {
                active_preset_id: row.get(0)?,
                use_custom_accent: use_custom_int != 0,
                custom_accent_hex: row.get(2)?,
                ui_density: UiDensity::from_str_checked(&density_raw).unwrap_or(UiDensity::Normal),
                sidebar_width_px: sidebar_width_px.clamp(190, 440),
                corner_style: CornerStyle::from_str_checked(&corner_raw)
                    .unwrap_or(CornerStyle::Sharp),
                gradient_mode: GradientMode::from_str_checked(&grad_raw)
                    .unwrap_or(GradientMode::Subtle),
                font_size_px: row.get(7)?,
                category_color_theme_enabled: cat_theme_int != 0,
                server_themes_enabled: server_themes_int != 0,
                show_channel_entry_counts: show_counts_int != 0,
                language: if language_raw.trim().is_empty() {
                    "en".to_string()
                } else {
                    language_raw
                },
                updated_at: row.get(12)?,
            })
        },
    )
    .map_err(AppError::from)
}

pub fn update_theme_settings(
    conn: &Connection,
    input: &UpdateThemeSettingsInput,
) -> Result<ThemeSettings, AppError> {
    let _preset = get_theme_preset_by_id(conn, input.active_preset_id.trim())?;
    let clean_accent = validate_hex_color(&input.custom_accent_hex)?;

    if !(8..=72).contains(&input.font_size_px) {
        return Err(AppError::Validation(
            "Text size must be between 8 px and 72 px".to_string(),
        ));
    }

    if !(190..=440).contains(&input.sidebar_width_px) {
        return Err(AppError::Validation(
            "Sidebar width must be between 190 px and 440 px".to_string(),
        ));
    }

    let clean_lang = input.language.trim().to_ascii_lowercase();
    let final_lang = if clean_lang.is_empty() || clean_lang.len() > 10 {
        "en".to_string()
    } else {
        clean_lang
    };

    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE theme_settings
         SET active_preset_id = ?1,
             use_custom_accent = ?2,
             custom_accent_hex = ?3,
             ui_density = ?4,
             sidebar_width_px = ?5,
             corner_style = ?6,
             gradient_mode = ?7,
             font_size_px = ?8,
             category_color_theme_enabled = ?9,
             server_themes_enabled = ?10,
             show_channel_entry_counts = ?11,
             language = ?12,
             updated_at = ?13
         WHERE id = 1",
        params![
            input.active_preset_id.trim(),
            i64::from(input.use_custom_accent),
            clean_accent,
            input.ui_density.as_str(),
            input.sidebar_width_px,
            input.corner_style.as_str(),
            input.gradient_mode.as_str(),
            input.font_size_px,
            i64::from(input.category_color_theme_enabled),
            i64::from(input.server_themes_enabled),
            i64::from(input.show_channel_entry_counts),
            final_lang,
            now_ms,
        ],
    )?;

    get_theme_settings(conn)
}

pub fn get_stored_security_record(conn: &Connection) -> Result<StoredSecurityRecord, AppError> {
    conn.query_row(
        "SELECT screen_protection_enabled, password_lock_enabled, password_hash,
                ambient_seed_enabled, last_ambient_seed_at, updated_at,
                privacy_veil_enabled, auto_lock_minutes, lock_on_minimize,
                lock_on_session_lock, clipboard_clear_seconds
         FROM security_settings
         WHERE id = 1",
        [],
        |row| {
            let prot_int: i64 = row.get(0)?;
            let pwd_int: i64 = row.get(1)?;
            let pwd_hash: String = row.get(2)?;
            let seed_int: i64 = row.get(3)?;
            let seed_ts: Option<i64> = row.get(4)?;
            let updated: i64 = row.get(5)?;
            let veil_int: i64 = row.get(6)?;
            let auto_lock: i64 = row.get(7)?;
            let minimize_int: i64 = row.get(8)?;
            let session_int: i64 = row.get(9)?;
            let clipboard_secs: i64 = row.get(10)?;
            Ok(StoredSecurityRecord {
                screen_protection_enabled: prot_int != 0,
                password_lock_enabled: pwd_int != 0 && !pwd_hash.trim().is_empty(),
                password_hash: pwd_hash,
                ambient_seed_enabled: seed_int != 0,
                last_ambient_seed_at: seed_ts,
                privacy_veil_enabled: veil_int != 0,
                auto_lock_minutes: auto_lock,
                lock_on_minimize: minimize_int != 0,
                lock_on_session_lock: session_int != 0,
                clipboard_clear_seconds: clipboard_secs,
                updated_at: updated,
            })
        },
    )
    .map_err(AppError::from)
}

pub fn get_screen_protection_preference(conn: &Connection) -> Result<(bool, i64), AppError> {
    let rec = get_stored_security_record(conn)?;
    Ok((rec.screen_protection_enabled, rec.updated_at))
}

pub fn set_screen_protection_preference(
    conn: &Connection,
    enabled: bool,
) -> Result<StoredSecurityRecord, AppError> {
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE security_settings
         SET screen_protection_enabled = ?1, updated_at = ?2
         WHERE id = 1",
        params![i64::from(enabled), now_ms],
    )?;
    get_stored_security_record(conn)
}

pub fn set_password_lock_hash(
    conn: &Connection,
    phc_hash: &str,
) -> Result<StoredSecurityRecord, AppError> {
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE security_settings
         SET password_lock_enabled = 1, password_hash = ?1, updated_at = ?2
         WHERE id = 1",
        params![phc_hash, now_ms],
    )?;
    get_stored_security_record(conn)
}

pub fn clear_password_lock(conn: &Connection) -> Result<StoredSecurityRecord, AppError> {
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE security_settings
         SET password_lock_enabled = 0, password_hash = '', updated_at = ?1
         WHERE id = 1",
        params![now_ms],
    )?;
    get_stored_security_record(conn)
}

/// Stores the switchable protections. Ranges are checked here and again by the table's CHECK
/// constraints, so a value outside them never reaches the index.
pub fn set_security_preferences(
    conn: &Connection,
    input: &SecurityPreferencesInput,
) -> Result<StoredSecurityRecord, AppError> {
    if !(0..=MAX_AUTO_LOCK_MINUTES).contains(&input.auto_lock_minutes) {
        return Err(AppError::Validation(format!(
            "Auto-lock must be between 0 (off) and {MAX_AUTO_LOCK_MINUTES} minutes"
        )));
    }
    if !(0..=MAX_CLIPBOARD_CLEAR_SECONDS).contains(&input.clipboard_clear_seconds) {
        return Err(AppError::Validation(format!(
            "Clipboard clearing must be between 0 (off) and {MAX_CLIPBOARD_CLEAR_SECONDS} seconds"
        )));
    }
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE security_settings
         SET privacy_veil_enabled = ?1, auto_lock_minutes = ?2, lock_on_minimize = ?3,
             lock_on_session_lock = ?4, clipboard_clear_seconds = ?5, updated_at = ?6
         WHERE id = 1",
        params![
            i64::from(input.privacy_veil_enabled),
            input.auto_lock_minutes,
            i64::from(input.lock_on_minimize),
            i64::from(input.lock_on_session_lock),
            input.clipboard_clear_seconds,
            now_ms
        ],
    )?;
    get_stored_security_record(conn)
}

pub fn set_ambient_seed_metadata(
    conn: &Connection,
    enabled: bool,
    last_seed_at: Option<i64>,
) -> Result<StoredSecurityRecord, AppError> {
    let now_ms = Utc::now().timestamp_millis();
    conn.execute(
        "UPDATE security_settings
         SET ambient_seed_enabled = ?1, last_ambient_seed_at = ?2, updated_at = ?3
         WHERE id = 1",
        params![i64::from(enabled), last_seed_at, now_ms],
    )?;
    get_stored_security_record(conn)
}

fn map_preset_row(row: &Row<'_>) -> rusqlite::Result<ThemePreset> {
    let hc_int: i64 = row.get(3)?;
    Ok(ThemePreset {
        id: row.get(0)?,
        name: row.get(1)?,
        sort_order: row.get(2)?,
        is_high_contrast: hc_int != 0,
        bg_rail_hex: row.get(4)?,
        bg_sidebar_hex: row.get(5)?,
        bg_primary_hex: row.get(6)?,
        bg_elevated_hex: row.get(7)?,
        bg_input_hex: row.get(8)?,
        text_primary_hex: row.get(9)?,
        text_secondary_hex: row.get(10)?,
        text_muted_hex: row.get(11)?,
        border_subtle_hex: row.get(12)?,
        accent_hex: row.get(13)?,
        success_hex: row.get(14)?,
        warning_hex: row.get(15)?,
        danger_hex: row.get(16)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_memory_database;

    #[test]
    fn reads_all_thirty_four_presets_defaults_to_sharp_corners_and_updates_security_settings() {
        let conn = open_memory_database().unwrap();

        let bundle = get_theme_studio_bundle(&conn).unwrap();
        assert_eq!(bundle.presets.len(), 34);
        assert_eq!(bundle.settings.active_preset_id, "discord_ash");
        assert_eq!(bundle.settings.corner_style, CornerStyle::Sharp);
        assert_eq!(bundle.settings.sidebar_width_px, 256);
        assert_eq!(bundle.settings.font_size_px, 15);
        assert!(bundle.settings.category_color_theme_enabled);
        assert!(bundle.settings.server_themes_enabled);
        assert!(bundle.settings.show_channel_entry_counts);
        assert_eq!(bundle.settings.language, "en");

        let updated = update_theme_settings(
            &conn,
            &UpdateThemeSettingsInput {
                active_preset_id: "hc_gold_black".to_string(),
                use_custom_accent: true,
                custom_accent_hex: "#00ff99".to_string(),
                ui_density: UiDensity::Compact,
                sidebar_width_px: 312,
                corner_style: CornerStyle::Soft,
                gradient_mode: GradientMode::Rich,
                font_size_px: 48,
                category_color_theme_enabled: false,
                server_themes_enabled: false,
                show_channel_entry_counts: false,
                language: "de".to_string(),
            },
        )
        .unwrap();

        assert_eq!(updated.active_preset_id, "hc_gold_black");
        assert!(updated.use_custom_accent);
        assert_eq!(updated.custom_accent_hex, "#00FF99");
        assert_eq!(updated.ui_density, UiDensity::Compact);
        assert_eq!(updated.sidebar_width_px, 312);
        assert_eq!(updated.corner_style, CornerStyle::Soft);
        assert_eq!(updated.gradient_mode, GradientMode::Rich);
        assert_eq!(updated.font_size_px, 48);
        assert!(!updated.category_color_theme_enabled);
        assert!(!updated.server_themes_enabled);
        assert!(!updated.show_channel_entry_counts);
        assert_eq!(updated.language, "de");

        let invalid_font = update_theme_settings(
            &conn,
            &UpdateThemeSettingsInput {
                active_preset_id: "pure_oled_black".to_string(),
                use_custom_accent: false,
                custom_accent_hex: "#5865F2".to_string(),
                ui_density: UiDensity::Normal,
                sidebar_width_px: 256,
                corner_style: CornerStyle::Round,
                gradient_mode: GradientMode::Flat,
                font_size_px: 75,
                category_color_theme_enabled: true,
                server_themes_enabled: true,
                show_channel_entry_counts: true,
                language: "en".to_string(),
            },
        );
        assert!(invalid_font.is_err());

        let invalid_sidebar = update_theme_settings(
            &conn,
            &UpdateThemeSettingsInput {
                active_preset_id: "pure_oled_black".to_string(),
                use_custom_accent: false,
                custom_accent_hex: "#5865F2".to_string(),
                ui_density: UiDensity::Normal,
                sidebar_width_px: 120,
                corner_style: CornerStyle::Round,
                gradient_mode: GradientMode::Flat,
                font_size_px: 15,
                category_color_theme_enabled: true,
                server_themes_enabled: true,
                show_channel_entry_counts: true,
                language: "en".to_string(),
            },
        );
        assert!(invalid_sidebar.is_err());

        let initial_sec = get_stored_security_record(&conn).unwrap();
        assert!(!initial_sec.screen_protection_enabled);
        assert!(!initial_sec.password_lock_enabled);

        let enabled_sec = set_screen_protection_preference(&conn, true).unwrap();
        assert!(enabled_sec.screen_protection_enabled);
    }

    fn parse_rgb(hex: &str) -> (f64, f64, f64) {
        let clean = hex.trim_start_matches('#');
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap() as f64 / 255.0;
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap() as f64 / 255.0;
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap() as f64 / 255.0;
        (r, g, b)
    }

    fn relative_luminance(hex: &str) -> f64 {
        let (r, g, b) = parse_rgb(hex);
        let linearize = |c: f64| {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linearize(r) + 0.7152 * linearize(g) + 0.0722 * linearize(b)
    }

    fn contrast_ratio(hex_a: &str, hex_b: &str) -> f64 {
        let l1 = relative_luminance(hex_a);
        let l2 = relative_luminance(hex_b);
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn pick_readable_foreground(hex: &str) -> &'static str {
        let clean = hex.trim_start_matches('#');
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap() as f64;
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap() as f64;
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap() as f64;
        let perceived_luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
        if perceived_luminance > 0.58 {
            "#111216"
        } else {
            "#FFFFFF"
        }
    }

    fn hsl_saturation(hex: &str) -> f64 {
        let (r, g, b) = parse_rgb(hex);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        if d <= f64::EPSILON {
            return 0.0;
        }
        let l = (max + min) / 2.0;
        if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        }
    }

    #[test]
    fn enforces_zero_light_themes_thirteen_oled_and_eye_friendly_palettes() {
        let conn = open_memory_database().unwrap();
        let presets = list_theme_presets(&conn).unwrap();
        assert_eq!(presets.len(), 34);

        for removed_id in ["sandstone_warm", "paper_daylight", "mint_studio_light"] {
            assert!(
                presets.iter().all(|p| p.id != removed_id),
                "Removed Light preset {removed_id} must not exist"
            );
        }

        let oled_ids = [
            "pure_oled_black",
            "hc_gold_black",
            "hc_ice_black",
            "oled_warm_amber",
            "oled_muted_sage",
            "oled_soft_slate",
            "oled_indigo_night",
            "oled_terracotta",
            "oled_graphite",
            "oled_deep_ocean",
            "oled_lavender_mist",
            "oled_sepia_ink",
            "oled_nordic_night",
        ];

        let mut oled_count = 0usize;
        let mut dark_count = 0usize;

        let forbidden_harsh = [
            "#FFD700", "#00FF88", "#00E5FF", "#7DF9FF", "#00FF9D", "#50FA7B", "#2DC770",
            "#FFFFFF", "#10B981", "#34D399",
        ];

        for preset in &presets {
            let bg_lum = relative_luminance(&preset.bg_primary_hex);
            let elevated_lum = relative_luminance(&preset.bg_elevated_hex);
            assert!(
                bg_lum < 0.06,
                "Preset {} bg_primary_hex {} has Light luminance {bg_lum}",
                preset.id,
                preset.bg_primary_hex
            );
            assert!(
                elevated_lum < 0.09,
                "Preset {} bg_elevated_hex {} has high luminance {elevated_lum}",
                preset.id,
                preset.bg_elevated_hex
            );

            if oled_ids.contains(&preset.id.as_str()) {
                oled_count += 1;
                assert!(
                    bg_lum <= 0.002,
                    "OLED preset {} bg_primary_hex {} must have luminance <= 0.002 (got {bg_lum})",
                    preset.id,
                    preset.bg_primary_hex
                );
            } else {
                dark_count += 1;
                assert!(
                    bg_lum > 0.002,
                    "Dark preset {} should not collide with OLED threshold (got {bg_lum})",
                    preset.id
                );
            }

            assert_ne!(
                preset.text_primary_hex, "#FFFFFF",
                "Preset {} must avoid pure #FFFFFF glare",
                preset.id
            );

            let primary_contrast = contrast_ratio(&preset.text_primary_hex, &preset.bg_primary_hex);
            assert!(
                primary_contrast >= 7.0,
                "Preset {} primary contrast too low: {primary_contrast:.2}",
                preset.id
            );

            let accent_contrast = contrast_ratio(&preset.accent_hex, &preset.bg_primary_hex);
            assert!(
                accent_contrast >= 4.5,
                "Preset {} accent contrast too low: {accent_contrast:.2}",
                preset.id
            );

            let fg = pick_readable_foreground(&preset.accent_hex);
            let fg_on_accent_contrast = contrast_ratio(fg, &preset.accent_hex);
            assert!(
                fg_on_accent_contrast >= 4.5,
                "Preset {} readable foreground {fg} on accent {} contrast too low: {fg_on_accent_contrast:.4}",
                preset.id,
                preset.accent_hex
            );

            for color in [
                &preset.text_primary_hex,
                &preset.text_secondary_hex,
                &preset.text_muted_hex,
                &preset.accent_hex,
                &preset.success_hex,
                &preset.warning_hex,
                &preset.danger_hex,
            ] {
                assert!(
                    !forbidden_harsh.contains(&color.as_str()),
                    "Preset {} contains unsoftened color {color}",
                    preset.id
                );
                let sat = hsl_saturation(color);
                assert!(
                    sat <= 0.68,
                    "Preset {} color {color} exceeds max saturation 0.68 ({sat:.3})",
                    preset.id
                );
            }
        }

        assert_eq!(oled_count, 13);
        assert_eq!(dark_count, 21);

        let emerald = get_theme_preset_by_id(&conn, "emerald_canopy").unwrap();
        assert_eq!(emerald.accent_hex, "#6DB396");
        assert_eq!(emerald.success_hex, "#5AA37E");

        let hc_gold = get_theme_preset_by_id(&conn, "hc_gold_black").unwrap();
        assert_eq!(hc_gold.accent_hex, "#D8BF6B");
        assert_eq!(hc_gold.success_hex, "#58AD7C");

        let hc_ice = get_theme_preset_by_id(&conn, "hc_ice_black").unwrap();
        assert_eq!(hc_ice.accent_hex, "#6AC4D1");
        assert_eq!(hc_ice.success_hex, "#57AD86");

        let dracula = get_theme_preset_by_id(&conn, "dracula_vault").unwrap();
        assert_eq!(dracula.success_hex, "#64B882");
    }
}

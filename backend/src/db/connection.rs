// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite connection setup, schema migration runner (V1-V6), and FTS5 runtime verification.

use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use std::fs;
use std::path::Path;
use uuid::Uuid;

const SCHEMA_SQL: &str = include_str!("../../sql/schema.sql");
const TARGET_SCHEMA_USER_VERSION: i64 = 8;

type ThemePresetSeedRow = (
    &'static str,
    &'static str,
    i64,
    i64,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const V6_THEME_PRESETS: &[ThemePresetSeedRow] = &[
    ("discord_ash", "Charcoal Gold Dark", 1, 0, "#111215", "#17181C", "#1D1F24", "#252830", "#292C35", "#EBEDF2", "#B8BDC7", "#858B98", "#2E323C", "#D8B252", "#4EA373", "#D4A24C", "#D4666B"),
    ("pure_oled_black", "Pure OLED Black", 2, 0, "#000000", "#050506", "#000000", "#0B0C0E", "#111216", "#E2E5EB", "#B4BAC4", "#7C828D", "#1E2026", "#606DD1", "#4E9F72", "#D4A148", "#D26065"),
    ("hc_gold_black", "High Contrast Gold on Black", 3, 1, "#000000", "#040402", "#000000", "#0E0C04", "#161307", "#E2CC7D", "#CFC077", "#A9954B", "#A69040", "#D8BF6B", "#58AD7C", "#D69D48", "#D96868"),
    ("hc_ice_black", "High Contrast Ice on Black", 4, 1, "#000000", "#020507", "#000000", "#081116", "#0D1920", "#DCEEF2", "#98CFD8", "#6AA2AC", "#5C9CA8", "#6AC4D1", "#57AD86", "#D8BE5E", "#D66B7B"),
    ("midnight_slate", "Midnight Slate", 5, 0, "#0B0F19", "#111827", "#182132", "#1F2A40", "#243049", "#E6ECF4", "#BFCAD8", "#8797AC", "#2D3B55", "#5FAAD0", "#4F9F72", "#CE9F45", "#CF666A"),
    ("nordic_frost", "Nordic Frost", 6, 0, "#242933", "#2E3440", "#3B4252", "#434C5E", "#4C566A", "#E5E9F0", "#D0D7E2", "#9AA6B8", "#4C566A", "#88B9C9", "#99B886", "#E0C287", "#DF8F95"),
    ("tokyo_storm", "Tokyo Night Storm", 7, 0, "#16161E", "#1A1B26", "#24283B", "#292E42", "#1F2335", "#C8D0F0", "#A4ACD0", "#7B83A8", "#3B4261", "#799CE0", "#8FB970", "#D6A764", "#D97284"),
    ("gruvbox_hearth", "Gruvbox Hearth", 8, 0, "#1D2021", "#282828", "#32302F", "#3C3836", "#49433F", "#E2D4AE", "#CBBBA0", "#9E907C", "#504945", "#D9A648", "#A6AF4E", "#DB8746", "#DC7468"),
    ("dracula_vault", "Dracula Vault", 9, 0, "#191A21", "#21222C", "#282A36", "#323544", "#3A3E50", "#E6E6E0", "#C2C5DA", "#8B93B4", "#44475A", "#A986DE", "#64B882", "#D6C976", "#D87274"),
    ("emerald_canopy", "Emerald Canopy", 10, 0, "#0C1512", "#111E19", "#172721", "#1E322B", "#243B33", "#DCE7E1", "#ACC4B8", "#7B988A", "#2B453B", "#6DB396", "#5AA37E", "#CFA552", "#CE6B6E"),
    ("crimson_forge", "Crimson Forge", 11, 0, "#140B0D", "#1D1114", "#26161A", "#311D22", "#3B2329", "#EAE0E2", "#CDB4B9", "#9E7F86", "#4A2B33", "#DF8393", "#54A176", "#D49B4A", "#D46A6E"),
    ("amber_terminal", "Amber Terminal", 12, 0, "#0F0C07", "#17130B", "#1F190F", "#282114", "#312819", "#EAE0C8", "#CEBC94", "#9E8B64", "#423520", "#CF9544", "#549C76", "#D9A74E", "#D16969"),
    ("cobalt_command", "Cobalt Command", 13, 0, "#0A111D", "#101B2E", "#16243B", "#1E2F4C", "#243859", "#E1E9F4", "#B4C6DF", "#839BBA", "#2D446B", "#72A2E0", "#54A077", "#D29A45", "#D26B6F"),
    ("violet_nebula", "Violet Nebula", 14, 0, "#120D1C", "#1A1328", "#221934", "#2C2142", "#35284E", "#E6E2F0", "#C3B9DA", "#9285AF", "#423261", "#A68CD9", "#58A37F", "#D2A34E", "#D46E73"),
    ("graphite_mono", "Graphite Monochrome", 15, 0, "#121213", "#19191B", "#212124", "#29292D", "#313136", "#E3E4E8", "#B9BBC2", "#878A93", "#3A3B42", "#C6C8CE", "#5CA479", "#CFB054", "#D16C6F"),
    ("copper_espresso", "Copper Espresso", 16, 0, "#14100E", "#1D1714", "#261E1A", "#302621", "#392E28", "#EAE2DA", "#CBB9AC", "#9A8476", "#473931", "#D4926B", "#5CA278", "#D2A352", "#D46F71"),
    ("oceanic_trench", "Oceanic Trench", 17, 0, "#081318", "#0E1D24", "#142730", "#1B333E", "#213D4A", "#DCEAEF", "#A6C8D2", "#7398A4", "#284958", "#68B7C7", "#54A07B", "#D29D48", "#D16A6E"),
    ("oled_warm_amber", "OLED Warm Amber", 18, 0, "#000000", "#050403", "#000000", "#0D0B08", "#14110C", "#E3DDD2", "#B8AFA1", "#827A6E", "#221E18", "#C9934B", "#589C74", "#D4A152", "#CC6462"),
    ("oled_muted_sage", "OLED Muted Sage", 19, 0, "#000000", "#040605", "#000000", "#090E0C", "#101714", "#DCE4DF", "#A8B8AF", "#74857C", "#1C2621", "#70B293", "#5CA37D", "#CEA052", "#C96668"),
    ("oled_soft_slate", "OLED Soft Slate", 20, 0, "#010203", "#05070A", "#040507", "#0C0F14", "#12161D", "#DDE2EA", "#ABB4C2", "#788291", "#1E242E", "#7FA1C8", "#549B74", "#CFA050", "#C96569"),
    ("oled_indigo_night", "OLED Indigo Night", 21, 0, "#000000", "#040508", "#000000", "#0A0B12", "#10121C", "#DFE2EC", "#B0B6C9", "#7B8298", "#1E2130", "#636EC0", "#559D77", "#D0A254", "#CC666B"),
    ("oled_terracotta", "OLED Terracotta", 22, 0, "#010101", "#060504", "#050404", "#100C0A", "#17120F", "#E5DDD6", "#BCADA3", "#86786F", "#261E1A", "#CF8D74", "#589C74", "#D19D52", "#C86360"),
    ("oled_graphite", "OLED Quiet Graphite", 23, 0, "#000000", "#050506", "#000000", "#0C0D0F", "#131417", "#DFDFE4", "#B2B3BA", "#7E8088", "#202226", "#9CA3AF", "#579E75", "#CCA052", "#C86668"),
    ("oled_deep_ocean", "OLED Deep Ocean", 24, 0, "#010304", "#04080A", "#030608", "#0A1115", "#10191F", "#D9E4E8", "#A3B8C0", "#6E858E", "#1B282F", "#6AB0BC", "#529C76", "#CFA052", "#C96568"),
    ("oled_lavender_mist", "OLED Lavender Mist", 25, 0, "#020103", "#060509", "#050407", "#0D0B13", "#14111D", "#E2DFEB", "#B5AFC6", "#827B96", "#221E2E", "#A390CC", "#579E79", "#CFA356", "#CA686E"),
    ("oled_sepia_ink", "OLED Sepia Ink", 26, 0, "#020201", "#070605", "#060504", "#100E0B", "#181510", "#E4DDD0", "#B9B0A0", "#857C6D", "#25211A", "#B59461", "#5D9B72", "#CCA054", "#C66660"),
    ("oled_nordic_night", "OLED Nordic Night", 27, 0, "#010203", "#05080B", "#040608", "#0B0F14", "#11171F", "#DDE3EA", "#AAB5C2", "#768290", "#1D252E", "#76A3B4", "#6E9F7C", "#CFA85C", "#C4686E"),
    ("warm_charcoal", "Warm Charcoal", 28, 0, "#131211", "#181715", "#1C1B1A", "#242220", "#2B2926", "#E3DFD8", "#B8B1A7", "#868076", "#33302C", "#C7A163", "#5E9F74", "#CFA052", "#CE6E6C"),
    ("soft_moss_dark", "Soft Moss Dark", 29, 0, "#101412", "#141A17", "#181E1B", "#202824", "#27302B", "#DCE4DF", "#AAB8AF", "#78877E", "#2D3832", "#77AE8D", "#5CA178", "#CCA154", "#CC6E6E"),
    ("deep_plum_dusk", "Deep Plum Dusk", 30, 0, "#120F17", "#17131D", "#1B1722", "#241F2E", "#2B2537", "#E3DFEA", "#B6AFC4", "#847D94", "#332C40", "#AB8CC6", "#5D9E7A", "#CFA258", "#CE6F75"),
    ("slate_teal_dark", "Slate Teal", 31, 0, "#0E1518", "#121B1E", "#162024", "#1E2B30", "#243339", "#DCE6EA", "#A7B8BF", "#758890", "#2B3A40", "#6EB1BD", "#569D78", "#CEA054", "#CE6E70"),
    ("mocha_paper_dark", "Mocha Paper Dark", 32, 0, "#161210", "#1C1714", "#211C19", "#2A2420", "#322B26", "#E6DDD4", "#BDB0A4", "#8A7E73", "#3A322C", "#C59161", "#5E9E75", "#CFA052", "#CE6E6A"),
    ("ironwood_dark", "Ironwood Dark", 33, 0, "#111317", "#16181D", "#1A1C21", "#23262D", "#2A2D35", "#DFE2E8", "#B0B6C2", "#7E8592", "#31353F", "#8BA2C2", "#599E76", "#CFA154", "#CE6E70"),
    ("rainy_harbor_dark", "Rainy Harbor Dark", 34, 0, "#12151B", "#161B22", "#1B2028", "#232A34", "#2A323E", "#DEE4EC", "#ADB7C5", "#7B8797", "#303946", "#7DA6C0", "#589D78", "#CEA156", "#CE6F73"),
];

pub fn open_database(db_path: &Path) -> Result<Connection, AppError> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_millis(5_000))?;
    ensure_index_is_intact(&conn, db_path)?;
    ensure_schema_is_not_newer(&conn)?;
    back_up_before_schema_migration(&conn, db_path)?;
    initialize_connection(&mut conn)?;
    Ok(conn)
}

/// Refuses an index whose pages SQLite reports as damaged before anything reads or migrates it.
/// Opening it anyway would let the backup automation copy the damaged file over every good
/// snapshot generation, one run at a time.
fn ensure_index_is_intact(conn: &Connection, db_path: &Path) -> Result<(), AppError> {
    let verdict: String = conn.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if verdict.eq_ignore_ascii_case("ok") {
        return Ok(());
    }
    Err(AppError::Database(format!(
        "The SaveThePlan index {} is damaged (SQLite quick_check: {verdict}). SaveThePlan did not change it. Close SaveThePlan, keep a copy of this file, and replace it with the index/savetheplan.db of your latest verified backup snapshot.",
        db_path.display()
    )))
}

/// Refuses an index written by a newer SaveThePlan version. Migrating it would set user_version
/// back to this version's number and later writes would ignore the newer tables and columns.
fn ensure_schema_is_not_newer(conn: &Connection) -> Result<(), AppError> {
    let stored_version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if stored_version > TARGET_SCHEMA_USER_VERSION {
        return Err(AppError::Database(format!(
            "This index uses schema version {stored_version}, which a newer SaveThePlan version wrote. This version supports up to schema version {TARGET_SCHEMA_USER_VERSION}. Please start the newer SaveThePlan version; this one changed nothing."
        )));
    }
    Ok(())
}

/// Copies an index that needs a schema migration to `savetheplan.db.pre_v<to>_from_v<from>.bak`
/// next to it, through SQLite's online backup API, before the first migration step runs. A copy
/// that already exists is kept: it is the state before the first attempt, which a migration that
/// was interrupted and is now retried must not replace. An empty new index needs no copy.
fn back_up_before_schema_migration(conn: &Connection, db_path: &Path) -> Result<(), AppError> {
    if !table_exists(conn, "projects")? {
        return Ok(());
    }
    let stored_version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if stored_version >= TARGET_SCHEMA_USER_VERSION {
        return Ok(());
    }
    let Some(file_name) = db_path.file_name().and_then(|name| name.to_str()) else {
        return Err(AppError::Database(format!(
            "The index path {} has no file name to derive the pre-migration copy from",
            db_path.display()
        )));
    };
    let backup_path = db_path.with_file_name(format!(
        "{file_name}.pre_v{TARGET_SCHEMA_USER_VERSION}_from_v{stored_version}.bak"
    ));
    if backup_path.exists() {
        return Ok(());
    }
    /* Copy into a temporary name first, so a crash during the copy never leaves a partial file
    under the final name that a retry would then keep */
    let temp_path = db_path.with_file_name(format!("{file_name}.pre_migration.tmp"));
    let _ = fs::remove_file(&temp_path);
    let copied: Result<(), AppError> = (|| {
        let mut dest = Connection::open(&temp_path)?;
        let backup = rusqlite::backup::Backup::new(conn, &mut dest)?;
        backup.run_to_completion(256, std::time::Duration::from_millis(0), None)?;
        drop(backup);
        dest.close().map_err(|(_, err)| AppError::from(err))?;
        Ok(())
    })();
    if let Err(err) = copied {
        let _ = fs::remove_file(&temp_path);
        return Err(AppError::Database(format!(
            "The index needs a schema migration, but the safety copy before it could not be written ({err}). Nothing was migrated."
        )));
    }
    fs::rename(&temp_path, &backup_path).map_err(|err| {
        let _ = fs::remove_file(&temp_path);
        AppError::Database(format!(
            "The index needs a schema migration, but the safety copy {} could not be saved ({err}). Nothing was migrated.",
            backup_path.display()
        ))
    })?;
    Ok(())
}

pub fn open_memory_database() -> Result<Connection, AppError> {
    let mut conn = Connection::open_in_memory()?;
    initialize_connection(&mut conn)?;
    Ok(conn)
}

pub fn initialize_connection(conn: &mut Connection) -> Result<(), AppError> {
    let _journal_mode: String =
        conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    /* trusted_schema = OFF: triggers and views stored in an index file may only call SQL
    functions that SQLite marks as harmless, so a tampered index cannot run others */
    conn.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON; PRAGMA temp_store = MEMORY;")?;

    let has_existing_projects = table_exists(conn, "projects")?;
    let pre_migration_version: i64 = if has_existing_projects {
        conn.query_row("PRAGMA user_version", [], |r| r.get(0))?
    } else {
        0
    };
    if has_existing_projects {
        migrate_existing_database_to_v2(conn)?;
        prepare_metadata_tables_for_v6(conn, pre_migration_version)?;
    }

    conn.execute_batch(SCHEMA_SQL)?;

    /* Ensure every existing project has at least one Kanban column */
    seed_missing_default_kanban_columns(conn)?;

    /* V6 migration: per-channel metadata scope and Dark/OLED-only theme catalog */
    if has_existing_projects && pre_migration_version < 6 {
        migrate_metadata_to_category_scope_v6(conn)?;
        migrate_themes_to_v6(conn)?;
    }

    /* V7 migration: switchable protections; the lock tables come from SCHEMA_SQL */
    migrate_security_preferences_to_v7(conn)?;

    /* V8 migration: floating notes. It only adds the tables float_notes, float_note_images and
    float_note_plugin_docs, which SCHEMA_SQL creates with CREATE TABLE IF NOT EXISTS above, so an
    interrupted run is simply repeated at the next start. No existing table, mirror file, FTS5
    index or snapshot file changes; the new <vault>\notes folder is created on first use */

    conn.execute_batch(&format!(
        "PRAGMA foreign_keys = ON; PRAGMA user_version = {TARGET_SCHEMA_USER_VERSION};"
    ))?;
    verify_fts5_runtime_support(conn)?;
    Ok(())
}

pub fn verify_fts5_runtime_support(conn: &Connection) -> Result<(), AppError> {
    let fts5_enabled: i64 = conn.query_row(
        "SELECT sqlite_compileoption_used('ENABLE_FTS5')",
        [],
        |row| row.get(0),
    )?;

    if fts5_enabled != 1 {
        return Err(AppError::Database(
            "SQLite runtime was built without ENABLE_FTS5 support".to_string(),
        ));
    }

    Ok(())
}

fn table_exists(conn: &Connection, table_name: &str) -> Result<bool, AppError> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        params![table_name],
        |r| r.get(0),
    )?;
    Ok(count > 0)
}

fn column_exists(conn: &Connection, table_name: &str, column_name: &str) -> Result<bool, AppError> {
    let pragma_sql = format!("PRAGMA table_info({table_name})");
    let mut stmt = conn.prepare(&pragma_sql)?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(1))?;
    for col_res in rows {
        if col_res?.eq_ignore_ascii_case(column_name) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn kanban_tasks_has_legacy_status_constraint(conn: &Connection) -> Result<bool, AppError> {
    let ddl: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'kanban_tasks'",
            [],
            |r| r.get(0),
        )
        .optional()?;

    let Some(raw_sql) = ddl else {
        return Ok(false);
    };
    let lower = raw_sql.to_ascii_lowercase();
    Ok(lower.contains("'in_progress'") && lower.contains("check"))
}

fn migrate_existing_database_to_v2(conn: &mut Connection) -> Result<(), AppError> {
    let user_version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;

    /* 1. Category Groups table and nullable group_id foreign key on categories */
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS category_groups (
            id TEXT PRIMARY KEY NOT NULL,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            name TEXT NOT NULL CHECK (length(trim(name)) > 0),
            name_normalized TEXT NOT NULL CHECK (length(trim(name_normalized)) > 0),
            sort_order INTEGER NOT NULL DEFAULT 0,
            is_collapsed INTEGER NOT NULL DEFAULT 0 CHECK (is_collapsed IN (0, 1)),
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            UNIQUE (project_id, name_normalized)
        );
        CREATE INDEX IF NOT EXISTS idx_category_groups_project_sort
            ON category_groups (project_id, sort_order ASC, created_at ASC);",
    )?;

    if table_exists(conn, "categories")? && !column_exists(conn, "categories", "group_id")? {
        conn.execute_batch(
            "ALTER TABLE categories ADD COLUMN group_id TEXT REFERENCES category_groups(id) ON DELETE SET NULL;",
        )?;
    }

    /* 2. Dynamic Kanban Columns table and seeding for existing projects */
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS kanban_columns (
            id TEXT PRIMARY KEY NOT NULL,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            slug TEXT NOT NULL CHECK (length(trim(slug)) > 0),
            name TEXT NOT NULL CHECK (length(trim(name)) > 0),
            color_hex TEXT NOT NULL DEFAULT '#E5B842' CHECK (length(color_hex) = 7 AND substr(color_hex, 1, 1) = '#'),
            is_done_column INTEGER NOT NULL DEFAULT 0 CHECK (is_done_column IN (0, 1)),
            position INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            UNIQUE (project_id, slug)
        );
        CREATE INDEX IF NOT EXISTS idx_kanban_columns_project_pos
            ON kanban_columns (project_id, position ASC, created_at ASC);",
    )?;

    seed_missing_default_kanban_columns(conn)?;

    /* 3. Rebuild kanban_tasks if missing column_id or holding legacy three status CHECK constraint */
    if table_exists(conn, "kanban_tasks")? {
        let needs_rebuild = !column_exists(conn, "kanban_tasks", "column_id")?
            || kanban_tasks_has_legacy_status_constraint(conn)?;

        if needs_rebuild {
            rebuild_kanban_tasks_for_dynamic_columns(conn)?;
        }
    }

    /* 4. Migrate untouched default theme_settings corner_style from soft to sharp and add V2/V3 columns */
    if table_exists(conn, "theme_settings")? {
        if user_version < 2 {
            conn.execute(
                "UPDATE theme_settings
                 SET corner_style = 'sharp'
                 WHERE id = 1 AND updated_at = 0 AND corner_style = 'soft'",
                [],
            )?;
        }
        if !column_exists(conn, "theme_settings", "gradient_mode")? {
            conn.execute_batch(
                "ALTER TABLE theme_settings
                 ADD COLUMN gradient_mode TEXT NOT NULL DEFAULT 'subtle' CHECK (gradient_mode IN ('flat', 'subtle', 'rich'));",
            )?;
        }
        if !column_exists(conn, "theme_settings", "category_color_theme_enabled")? {
            conn.execute_batch(
                "ALTER TABLE theme_settings
                 ADD COLUMN category_color_theme_enabled INTEGER NOT NULL DEFAULT 1 CHECK (category_color_theme_enabled IN (0, 1));",
            )?;
        }
        if !column_exists(conn, "theme_settings", "sidebar_width_px")? {
            conn.execute_batch(
                "ALTER TABLE theme_settings
                 ADD COLUMN sidebar_width_px INTEGER NOT NULL DEFAULT 256 CHECK (sidebar_width_px BETWEEN 190 AND 440);",
            )?;
            if column_exists(conn, "theme_settings", "sidebar_width")? {
                conn.execute(
                    "UPDATE theme_settings
                     SET sidebar_width_px = CASE sidebar_width
                         WHEN 'narrow' THEN 204
                         WHEN 'wide' THEN 300
                         ELSE 256
                     END
                     WHERE id = 1",
                    [],
                )?;
            }
        }
        if !column_exists(conn, "theme_settings", "server_themes_enabled")? {
            conn.execute_batch(
                "ALTER TABLE theme_settings
                 ADD COLUMN server_themes_enabled INTEGER NOT NULL DEFAULT 1 CHECK (server_themes_enabled IN (0, 1));",
            )?;
        }
        if !column_exists(conn, "theme_settings", "show_channel_entry_counts")? {
            conn.execute_batch(
                "ALTER TABLE theme_settings
                 ADD COLUMN show_channel_entry_counts INTEGER NOT NULL DEFAULT 1 CHECK (show_channel_entry_counts IN (0, 1));",
            )?;
        }
        if !column_exists(conn, "theme_settings", "language")? {
            conn.execute_batch(
                "ALTER TABLE theme_settings
                 ADD COLUMN language TEXT NOT NULL DEFAULT 'en';",
            )?;
        }
    }

    /* 4b. V3 per-project theme columns and per-category color & highlight columns */
    if table_exists(conn, "projects")? {
        if !column_exists(conn, "projects", "theme_preset_id")? {
            conn.execute_batch(
                "ALTER TABLE projects
                 ADD COLUMN theme_preset_id TEXT REFERENCES theme_presets(id) ON DELETE SET NULL;",
            )?;
        }
        if !column_exists(conn, "projects", "theme_accent_hex")? {
            conn.execute_batch(
                "ALTER TABLE projects
                 ADD COLUMN theme_accent_hex TEXT CHECK (theme_accent_hex IS NULL OR (length(theme_accent_hex) = 7 AND substr(theme_accent_hex, 1, 1) = '#'));",
            )?;
        }
        if !column_exists(conn, "projects", "theme_corner_style")? {
            conn.execute_batch(
                "ALTER TABLE projects
                 ADD COLUMN theme_corner_style TEXT CHECK (theme_corner_style IS NULL OR theme_corner_style IN ('sharp', 'soft', 'round'));",
            )?;
        }
        if !column_exists(conn, "projects", "theme_gradient_mode")? {
            conn.execute_batch(
                "ALTER TABLE projects
                 ADD COLUMN theme_gradient_mode TEXT CHECK (theme_gradient_mode IS NULL OR theme_gradient_mode IN ('flat', 'subtle', 'rich'));",
            )?;
        }
    }

    if table_exists(conn, "category_groups")? && !column_exists(conn, "category_groups", "color_hex")? {
        conn.execute_batch(
            "ALTER TABLE category_groups
             ADD COLUMN color_hex TEXT CHECK (color_hex IS NULL OR (length(color_hex) = 7 AND substr(color_hex, 1, 1) = '#'));",
        )?;
    }

    if table_exists(conn, "categories")? {
        if !column_exists(conn, "categories", "color_hex")? {
            conn.execute_batch(
                "ALTER TABLE categories
                 ADD COLUMN color_hex TEXT CHECK (color_hex IS NULL OR (length(color_hex) = 7 AND substr(color_hex, 1, 1) = '#'));",
            )?;
        }
        if !column_exists(conn, "categories", "is_highlighted")? {
            conn.execute_batch(
                "ALTER TABLE categories
                 ADD COLUMN is_highlighted INTEGER NOT NULL DEFAULT 0 CHECK (is_highlighted IN (0, 1));",
            )?;
        }
    }

    /* 5. Expand security_settings for App Password Lock and Ambient Workspace Seed */
    if table_exists(conn, "security_settings")? {
        if !column_exists(conn, "security_settings", "password_lock_enabled")? {
            conn.execute_batch(
                "ALTER TABLE security_settings
                 ADD COLUMN password_lock_enabled INTEGER NOT NULL DEFAULT 0 CHECK (password_lock_enabled IN (0, 1));",
            )?;
        }
        if !column_exists(conn, "security_settings", "password_hash")? {
            conn.execute_batch(
                "ALTER TABLE security_settings
                 ADD COLUMN password_hash TEXT NOT NULL DEFAULT '';",
            )?;
        }
        if !column_exists(conn, "security_settings", "ambient_seed_enabled")? {
            conn.execute_batch(
                "ALTER TABLE security_settings
                 ADD COLUMN ambient_seed_enabled INTEGER NOT NULL DEFAULT 0 CHECK (ambient_seed_enabled IN (0, 1));",
            )?;
        }
        if !column_exists(conn, "security_settings", "last_ambient_seed_at")? {
            conn.execute_batch(
                "ALTER TABLE security_settings
                 ADD COLUMN last_ambient_seed_at INTEGER;",
            )?;
        }
    }

    Ok(())
}

/// Schema v7 adds the switchable protection columns to security_settings. An index created by
/// v7 already has them from SCHEMA_SQL; an older one gets them here, in one transaction, so an
/// interrupted run leaves either all of them or none. Each column is only added when missing,
/// so a retry after a crash (user_version still 6) is harmless. The new project_locks and
/// category_locks tables are created by SCHEMA_SQL with CREATE TABLE IF NOT EXISTS. Nothing in
/// the mirror files, the FTS5 index or the snapshot layout changes.
fn migrate_security_preferences_to_v7(conn: &mut Connection) -> Result<(), AppError> {
    if !table_exists(conn, "security_settings")? {
        return Ok(());
    }
    const V7_COLUMNS: [(&str, &str); 5] = [
        (
            "privacy_veil_enabled",
            "ALTER TABLE security_settings ADD COLUMN privacy_veil_enabled INTEGER NOT NULL DEFAULT 0 CHECK (privacy_veil_enabled IN (0, 1));",
        ),
        (
            "auto_lock_minutes",
            "ALTER TABLE security_settings ADD COLUMN auto_lock_minutes INTEGER NOT NULL DEFAULT 0 CHECK (auto_lock_minutes BETWEEN 0 AND 1440);",
        ),
        (
            "lock_on_minimize",
            "ALTER TABLE security_settings ADD COLUMN lock_on_minimize INTEGER NOT NULL DEFAULT 0 CHECK (lock_on_minimize IN (0, 1));",
        ),
        (
            "lock_on_session_lock",
            "ALTER TABLE security_settings ADD COLUMN lock_on_session_lock INTEGER NOT NULL DEFAULT 0 CHECK (lock_on_session_lock IN (0, 1));",
        ),
        (
            "clipboard_clear_seconds",
            "ALTER TABLE security_settings ADD COLUMN clipboard_clear_seconds INTEGER NOT NULL DEFAULT 0 CHECK (clipboard_clear_seconds BETWEEN 0 AND 3600);",
        ),
    ];
    let mut missing = Vec::new();
    for (column, ddl) in V7_COLUMNS {
        if !column_exists(conn, "security_settings", column)? {
            missing.push(ddl);
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for ddl in missing {
        tx.execute_batch(ddl)?;
    }
    tx.commit()?;
    Ok(())
}

fn prepare_metadata_tables_for_v6(
    conn: &Connection,
    pre_migration_version: i64,
) -> Result<(), AppError> {
    if table_exists(conn, "contexts")? {
        if !column_exists(conn, "contexts", "category_id")? {
            conn.execute_batch(
                "ALTER TABLE contexts ADD COLUMN category_id TEXT REFERENCES categories(id) ON DELETE CASCADE;",
            )?;
        }
        if pre_migration_version < 6 {
            conn.execute_batch(
                "DROP INDEX IF EXISTS idx_contexts_global_name;
                 DROP INDEX IF EXISTS idx_contexts_project_name;",
            )?;
        }
    }

    if table_exists(conn, "entry_types")? {
        if !column_exists(conn, "entry_types", "category_id")? {
            conn.execute_batch(
                "ALTER TABLE entry_types ADD COLUMN category_id TEXT REFERENCES categories(id) ON DELETE CASCADE;",
            )?;
        }
        if pre_migration_version < 6 {
            conn.execute_batch(
                "DROP INDEX IF EXISTS idx_entry_types_global_name;
                 DROP INDEX IF EXISTS idx_entry_types_project_name;",
            )?;
        }
    }

    Ok(())
}

fn find_or_clone_channel_context(
    tx: &rusqlite::Transaction<'_>,
    project_id: &str,
    category_id: &str,
    name: &str,
    symbol: &str,
    color_preset: &str,
    color_hex: &str,
    sort_order: i64,
    created_at: i64,
    updated_at: i64,
) -> Result<String, AppError> {
    if let Some(existing_id) = tx
        .query_row(
            "SELECT id FROM contexts WHERE category_id = ?1 AND lower(name) = lower(?2) LIMIT 1",
            params![category_id, name],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        return Ok(existing_id);
    }

    let new_id = format!("ctx_{}", Uuid::new_v4().simple());
    tx.execute(
        "INSERT INTO contexts (
            id, project_id, category_id, name, symbol, color_preset, color_hex,
            sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            new_id,
            project_id,
            category_id,
            name,
            symbol,
            color_preset,
            color_hex,
            sort_order,
            created_at,
            updated_at,
        ],
    )?;
    Ok(new_id)
}

fn find_or_clone_channel_entry_type(
    tx: &rusqlite::Transaction<'_>,
    project_id: &str,
    category_id: &str,
    name: &str,
    symbol: &str,
    color_preset: &str,
    color_hex: &str,
    sort_order: i64,
    created_at: i64,
    updated_at: i64,
) -> Result<String, AppError> {
    if let Some(existing_id) = tx
        .query_row(
            "SELECT id FROM entry_types WHERE category_id = ?1 AND lower(name) = lower(?2) LIMIT 1",
            params![category_id, name],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        return Ok(existing_id);
    }

    let new_id = format!("type_{}", Uuid::new_v4().simple());
    tx.execute(
        "INSERT INTO entry_types (
            id, project_id, category_id, name, symbol, color_preset, color_hex,
            sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            new_id,
            project_id,
            category_id,
            name,
            symbol,
            color_preset,
            color_hex,
            sort_order,
            created_at,
            updated_at,
        ],
    )?;
    Ok(new_id)
}

fn migrate_metadata_to_category_scope_v6(conn: &mut Connection) -> Result<(), AppError> {
    if !table_exists(conn, "categories")?
        || !table_exists(conn, "contexts")?
        || !table_exists(conn, "entry_types")?
    {
        return Ok(());
    }

    let tx = conn.transaction()?;

    let channels: Vec<(String, String)> = {
        let mut stmt = tx.prepare("SELECT id, project_id FROM categories ORDER BY created_at ASC")?;
        let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut items = Vec::new();
        for item in mapped {
            items.push(item?);
        }
        items
    };

    for (cat_id, project_id) in &channels {
        let legacy_contexts: Vec<(String, String, String, String, String, i64, i64, i64)> = {
            let mut stmt = tx.prepare(
                "SELECT id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
                 FROM contexts
                 WHERE project_id = ?1 AND category_id IS NULL
                 ORDER BY sort_order ASC, created_at ASC",
            )?;
            let mapped = stmt.query_map(params![project_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            })?;
            let mut items = Vec::new();
            for item in mapped {
                items.push(item?);
            }
            items
        };

        for (old_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at) in
            legacy_contexts
        {
            let target_id = find_or_clone_channel_context(
                &tx,
                project_id,
                cat_id,
                &name,
                &symbol,
                &color_preset,
                &color_hex,
                sort_order,
                created_at,
                updated_at,
            )?;
            tx.execute(
                "UPDATE entries SET context_id = ?1 WHERE category_id = ?2 AND context_id = ?3",
                params![target_id, cat_id, old_id],
            )?;
            tx.execute(
                "UPDATE kanban_tasks SET context_id = ?1 WHERE category_id = ?2 AND context_id = ?3",
                params![target_id, cat_id, old_id],
            )?;
        }

        let legacy_types: Vec<(String, String, String, String, String, i64, i64, i64)> = {
            let mut stmt = tx.prepare(
                "SELECT id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at
                 FROM entry_types
                 WHERE project_id = ?1 AND category_id IS NULL
                 ORDER BY sort_order ASC, created_at ASC",
            )?;
            let mapped = stmt.query_map(params![project_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            })?;
            let mut items = Vec::new();
            for item in mapped {
                items.push(item?);
            }
            items
        };

        for (old_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at) in
            legacy_types
        {
            let target_id = find_or_clone_channel_entry_type(
                &tx,
                project_id,
                cat_id,
                &name,
                &symbol,
                &color_preset,
                &color_hex,
                sort_order,
                created_at,
                updated_at,
            )?;
            tx.execute(
                "UPDATE entries SET entry_type_id = ?1 WHERE category_id = ?2 AND entry_type_id = ?3",
                params![target_id, cat_id, old_id],
            )?;
        }
    }

    /* Clone and remap any remaining global (project_id IS NULL) contexts referenced by entries */
    let global_entry_contexts: Vec<(String, String, String, String, String, String, String, i64, i64, i64)> = {
        let mut stmt = tx.prepare(
            "SELECT DISTINCT e.project_id, e.category_id, c.id, c.name, c.symbol, c.color_preset, c.color_hex, c.sort_order, c.created_at, c.updated_at
             FROM entries e
             INNER JOIN contexts c ON c.id = e.context_id
             WHERE c.project_id IS NULL",
        )?;
        let mapped = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
            ))
        })?;
        let mut items = Vec::new();
        for item in mapped {
            items.push(item?);
        }
        items
    };
    for (project_id, cat_id, old_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at) in
        global_entry_contexts
    {
        let target_id = find_or_clone_channel_context(
            &tx,
            &project_id,
            &cat_id,
            &name,
            &symbol,
            &color_preset,
            &color_hex,
            sort_order,
            created_at,
            updated_at,
        )?;
        tx.execute(
            "UPDATE entries SET context_id = ?1 WHERE category_id = ?2 AND context_id = ?3",
            params![target_id, cat_id, old_id],
        )?;
        tx.execute(
            "UPDATE kanban_tasks SET context_id = ?1 WHERE category_id = ?2 AND context_id = ?3",
            params![target_id, cat_id, old_id],
        )?;
    }

    /* Clone and remap any remaining global contexts referenced by channel-bound kanban_tasks */
    let global_kanban_contexts: Vec<(String, String, String, String, String, String, String, i64, i64, i64)> = {
        let mut stmt = tx.prepare(
            "SELECT DISTINCT k.project_id, k.category_id, c.id, c.name, c.symbol, c.color_preset, c.color_hex, c.sort_order, c.created_at, c.updated_at
             FROM kanban_tasks k
             INNER JOIN contexts c ON c.id = k.context_id
             WHERE k.category_id IS NOT NULL AND c.project_id IS NULL",
        )?;
        let mapped = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
            ))
        })?;
        let mut items = Vec::new();
        for item in mapped {
            items.push(item?);
        }
        items
    };
    for (project_id, cat_id, old_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at) in
        global_kanban_contexts
    {
        let target_id = find_or_clone_channel_context(
            &tx,
            &project_id,
            &cat_id,
            &name,
            &symbol,
            &color_preset,
            &color_hex,
            sort_order,
            created_at,
            updated_at,
        )?;
        tx.execute(
            "UPDATE kanban_tasks SET context_id = ?1 WHERE category_id = ?2 AND context_id = ?3",
            params![target_id, cat_id, old_id],
        )?;
    }

    /* Clone and remap any remaining global entry_types referenced by entries */
    let global_entry_types: Vec<(String, String, String, String, String, String, String, i64, i64, i64)> = {
        let mut stmt = tx.prepare(
            "SELECT DISTINCT e.project_id, e.category_id, et.id, et.name, et.symbol, et.color_preset, et.color_hex, et.sort_order, et.created_at, et.updated_at
             FROM entries e
             INNER JOIN entry_types et ON et.id = e.entry_type_id
             WHERE et.project_id IS NULL",
        )?;
        let mapped = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
            ))
        })?;
        let mut items = Vec::new();
        for item in mapped {
            items.push(item?);
        }
        items
    };
    for (project_id, cat_id, old_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at) in
        global_entry_types
    {
        let target_id = find_or_clone_channel_entry_type(
            &tx,
            &project_id,
            &cat_id,
            &name,
            &symbol,
            &color_preset,
            &color_hex,
            sort_order,
            created_at,
            updated_at,
        )?;
        tx.execute(
            "UPDATE entries SET entry_type_id = ?1 WHERE category_id = ?2 AND entry_type_id = ?3",
            params![target_id, cat_id, old_id],
        )?;
    }

    /* Delete only unreferenced legacy project-level rows (keep any referenced by serverwide kanban tasks) */
    tx.execute(
        "DELETE FROM contexts
         WHERE project_id IS NOT NULL
           AND category_id IS NULL
           AND NOT EXISTS (SELECT 1 FROM entries e WHERE e.context_id = contexts.id)
           AND NOT EXISTS (SELECT 1 FROM kanban_tasks k WHERE k.context_id = contexts.id)",
        [],
    )?;
    tx.execute(
        "DELETE FROM entry_types
         WHERE project_id IS NOT NULL
           AND category_id IS NULL
           AND NOT EXISTS (SELECT 1 FROM entries e WHERE e.entry_type_id = entry_types.id)",
        [],
    )?;

    tx.commit()?;
    Ok(())
}

fn migrate_themes_to_v6(conn: &mut Connection) -> Result<(), AppError> {
    if !table_exists(conn, "theme_presets")? || !table_exists(conn, "theme_settings")? {
        return Ok(());
    }

    let tx = conn.transaction()?;

    for row in V6_THEME_PRESETS {
        tx.execute(
            "INSERT INTO theme_presets (
                id, name, sort_order, is_high_contrast,
                bg_rail_hex, bg_sidebar_hex, bg_primary_hex, bg_elevated_hex, bg_input_hex,
                text_primary_hex, text_secondary_hex, text_muted_hex, border_subtle_hex,
                accent_hex, success_hex, warning_hex, danger_hex
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                sort_order = excluded.sort_order,
                is_high_contrast = excluded.is_high_contrast,
                bg_rail_hex = excluded.bg_rail_hex,
                bg_sidebar_hex = excluded.bg_sidebar_hex,
                bg_primary_hex = excluded.bg_primary_hex,
                bg_elevated_hex = excluded.bg_elevated_hex,
                bg_input_hex = excluded.bg_input_hex,
                text_primary_hex = excluded.text_primary_hex,
                text_secondary_hex = excluded.text_secondary_hex,
                text_muted_hex = excluded.text_muted_hex,
                border_subtle_hex = excluded.border_subtle_hex,
                accent_hex = excluded.accent_hex,
                success_hex = excluded.success_hex,
                warning_hex = excluded.warning_hex,
                danger_hex = excluded.danger_hex",
            params![
                row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8, row.9, row.10,
                row.11, row.12, row.13, row.14, row.15, row.16,
            ],
        )?;
    }

    let placeholders: String = (1..=V6_THEME_PRESETS.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let valid_ids: Vec<&str> = V6_THEME_PRESETS.iter().map(|r| r.0).collect();

    /* Remap theme_settings BEFORE deleting Light presets so PRAGMA foreign_keys = ON never fails */
    let remap_settings_sql = format!(
        "UPDATE theme_settings
         SET active_preset_id = 'discord_ash'
         WHERE active_preset_id IN ('sandstone_warm', 'paper_daylight', 'mint_studio_light')
            OR active_preset_id NOT IN ({placeholders})"
    );
    tx.execute(&remap_settings_sql, params_from_iter(valid_ids.iter().copied()))?;

    if table_exists(&tx, "projects")? && column_exists(&tx, "projects", "theme_preset_id")? {
        let remap_projects_sql = format!(
            "UPDATE projects
             SET theme_preset_id = NULL
             WHERE theme_preset_id IN ('sandstone_warm', 'paper_daylight', 'mint_studio_light')
                OR (theme_preset_id IS NOT NULL AND theme_preset_id NOT IN ({placeholders}))"
        );
        tx.execute(&remap_projects_sql, params_from_iter(valid_ids.iter().copied()))?;
    }

    let delete_sql = format!(
        "DELETE FROM theme_presets
         WHERE id IN ('sandstone_warm', 'paper_daylight', 'mint_studio_light')
            OR id NOT IN ({placeholders})"
    );
    tx.execute(&delete_sql, params_from_iter(valid_ids.iter().copied()))?;

    tx.commit()?;
    Ok(())
}

pub fn seed_default_kanban_columns_for_project(
    conn: &Connection,
    project_id: &str,
    now_ms: i64,
) -> Result<(), AppError> {
    let defaults = [
        ("planned", "Planned", "#E5B842", 0i64, 0i64),
        ("in_progress", "In Progress", "#F0B232", 0i64, 1i64),
        ("done", "Done", "#4EA373", 1i64, 2i64),
    ];

    for (slug, name, color_hex, is_done, pos) in defaults {
        let col_id = format!("kcol_{}", Uuid::new_v4().simple());
        conn.execute(
            "INSERT OR IGNORE INTO kanban_columns (
                id, project_id, slug, name, color_hex, is_done_column, position, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![col_id, project_id, slug, name, color_hex, is_done, pos, now_ms, now_ms],
        )?;
    }

    Ok(())
}

fn seed_missing_default_kanban_columns(conn: &Connection) -> Result<(), AppError> {
    if !table_exists(conn, "projects")? || !table_exists(conn, "kanban_columns")? {
        return Ok(());
    }

    let project_ids: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT p.id
             FROM projects p
             WHERE NOT EXISTS (
                 SELECT 1 FROM kanban_columns kc WHERE kc.project_id = p.id
             )",
        )?;
        let mapped = stmt.query_map([], |r| r.get(0))?;
        let mut ids = Vec::new();
        for item in mapped {
            ids.push(item?);
        }
        ids
    };

    if project_ids.is_empty() {
        return Ok(());
    }

    let now_ms = Utc::now().timestamp_millis();
    for pid in project_ids {
        seed_default_kanban_columns_for_project(conn, &pid, now_ms)?;
    }
    Ok(())
}

fn rebuild_kanban_tasks_for_dynamic_columns(conn: &mut Connection) -> Result<(), AppError> {
    let had_column_id = column_exists(conn, "kanban_tasks", "column_id")?;

    conn.execute_batch("PRAGMA foreign_keys = OFF;")?;

    let rebuild_res = (|| -> Result<(), AppError> {
        let tx = conn.transaction()?;

        tx.execute_batch(
            "DROP TRIGGER IF EXISTS trg_kanban_fts_insert;
             DROP TRIGGER IF EXISTS trg_kanban_fts_update;
             DROP TRIGGER IF EXISTS trg_kanban_fts_delete;
             DROP INDEX IF EXISTS idx_kanban_project_column;
             DROP INDEX IF EXISTS idx_kanban_project_category;
             DROP INDEX IF EXISTS idx_kanban_tasks_source_entry;",
        )?;

        /* Clear duplicate source_entry_id links if a V1 vault promoted the same entry twice */
        tx.execute_batch(
            "UPDATE kanban_tasks
             SET source_entry_id = NULL
             WHERE source_entry_id IS NOT NULL
               AND rowid NOT IN (
                   SELECT MIN(rowid)
                   FROM kanban_tasks
                   WHERE source_entry_id IS NOT NULL
                   GROUP BY source_entry_id
               );",
        )?;

        tx.execute_batch(
            "CREATE TABLE kanban_tasks_v2 (
                id TEXT PRIMARY KEY NOT NULL,
                project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                column_id TEXT NOT NULL REFERENCES kanban_columns(id),
                category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
                source_entry_id TEXT REFERENCES entries(id) ON DELETE SET NULL,
                context_id TEXT REFERENCES contexts(id) ON DELETE SET NULL,
                title TEXT NOT NULL CHECK (length(trim(title)) > 0),
                description TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'planned' CHECK (length(trim(status)) > 0),
                priority TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low', 'normal', 'high', 'urgent')),
                position INTEGER NOT NULL DEFAULT 0,
                vault_file_path TEXT NOT NULL UNIQUE,
                completed_at INTEGER,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );",
        )?;

        if had_column_id {
            tx.execute_batch(
                "INSERT INTO kanban_tasks_v2 (
                    id, project_id, column_id, category_id, source_entry_id, context_id,
                    title, description, status, priority, position,
                    vault_file_path, completed_at, created_at, updated_at
                )
                SELECT
                    k.id,
                    k.project_id,
                    COALESCE(
                        (SELECT kc.id FROM kanban_columns kc WHERE kc.id = k.column_id AND kc.project_id = k.project_id),
                        (SELECT kc.id FROM kanban_columns kc WHERE kc.project_id = k.project_id AND kc.slug = k.status LIMIT 1),
                        (SELECT kc.id FROM kanban_columns kc WHERE kc.project_id = k.project_id ORDER BY kc.position ASC LIMIT 1)
                    ),
                    k.category_id,
                    k.source_entry_id,
                    k.context_id,
                    k.title,
                    k.description,
                    k.status,
                    k.priority,
                    k.position,
                    k.vault_file_path,
                    k.completed_at,
                    k.created_at,
                    k.updated_at
                FROM kanban_tasks k;",
            )?;
        } else {
            tx.execute_batch(
                "INSERT INTO kanban_tasks_v2 (
                    id, project_id, column_id, category_id, source_entry_id, context_id,
                    title, description, status, priority, position,
                    vault_file_path, completed_at, created_at, updated_at
                )
                SELECT
                    k.id,
                    k.project_id,
                    COALESCE(
                        (SELECT kc.id FROM kanban_columns kc WHERE kc.project_id = k.project_id AND kc.slug = k.status LIMIT 1),
                        (SELECT kc.id FROM kanban_columns kc WHERE kc.project_id = k.project_id ORDER BY kc.position ASC LIMIT 1)
                    ),
                    k.category_id,
                    k.source_entry_id,
                    k.context_id,
                    k.title,
                    k.description,
                    k.status,
                    k.priority,
                    k.position,
                    k.vault_file_path,
                    k.completed_at,
                    k.created_at,
                    k.updated_at
                FROM kanban_tasks k;",
            )?;
        }

        tx.execute_batch(
            "DROP TABLE kanban_tasks;
             ALTER TABLE kanban_tasks_v2 RENAME TO kanban_tasks;",
        )?;

        tx.commit()?;
        Ok(())
    })();

    let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
    rebuild_res
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;
    use std::env;

    #[test]
    fn initializes_schema_seeds_sharp_corners_and_enforces_constraints() {
        let conn = open_memory_database().expect("in memory SQLite schema must initialize");

        let fk_on: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk_on, 1);

        let user_ver: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(user_ver, TARGET_SCHEMA_USER_VERSION);

        let (cat_theme_default, server_themes_default, counts_default, width_default, lang_default): (i64, i64, i64, i64, String) = conn
            .query_row(
                "SELECT category_color_theme_enabled, server_themes_enabled, show_channel_entry_counts, sidebar_width_px, language FROM theme_settings WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!(cat_theme_default, 1);
        assert_eq!(server_themes_default, 1);
        assert_eq!(counts_default, 1);
        assert_eq!(width_default, 256);
        assert_eq!(lang_default, "en");

        let preset_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM theme_presets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(preset_count, 34);

        let default_corner: String = conn
            .query_row(
                "SELECT corner_style FROM theme_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(default_corner, "sharp");

        let oled_bg: String = conn
            .query_row(
                "SELECT bg_primary_hex FROM theme_presets WHERE id = 'pure_oled_black'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(oled_bg, "#000000");

        let gold_accent: String = conn
            .query_row(
                "SELECT accent_hex FROM theme_presets WHERE id = 'hc_gold_black'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(gold_accent, "#D8BF6B");

        let too_small_font = conn.execute(
            "UPDATE theme_settings SET font_size_px = 7 WHERE id = 1",
            [],
        );
        assert!(too_small_font.is_err());

        let too_large_font = conn.execute(
            "UPDATE theme_settings SET font_size_px = 73 WHERE id = 1",
            [],
        );
        assert!(too_large_font.is_err());

        conn.execute(
            "UPDATE theme_settings SET font_size_px = 8 WHERE id = 1",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE theme_settings SET font_size_px = 72 WHERE id = 1",
            [],
        )
        .unwrap();
    }

    #[test]
    fn migrates_existing_v1_database_smoothly_without_losing_tasks_or_custom_settings() {
        let sandbox = env::temp_dir().join(format!("stp_v1_mig_{}", Uuid::new_v4()));
        fs::create_dir_all(&sandbox).unwrap();
        let db_path = sandbox.join("legacy_v1.db");

        {
            let legacy_conn = Connection::open(&db_path).unwrap();
            legacy_conn
                .execute_batch(
                    "CREATE TABLE projects (
                        id TEXT PRIMARY KEY NOT NULL,
                        name TEXT NOT NULL,
                        slug TEXT NOT NULL UNIQUE,
                        initials TEXT NOT NULL,
                        icon_image_path TEXT,
                        icon_bg_hex TEXT NOT NULL DEFAULT '#313338',
                        overview_markdown TEXT NOT NULL DEFAULT '',
                        vault_folder_path TEXT NOT NULL UNIQUE,
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        is_archived INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE categories (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                        name TEXT NOT NULL,
                        name_normalized TEXT NOT NULL,
                        slug TEXT NOT NULL,
                        channel_symbol TEXT NOT NULL DEFAULT '#',
                        description TEXT NOT NULL DEFAULT '',
                        vault_folder_path TEXT NOT NULL,
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        is_archived INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE contexts (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
                        name TEXT NOT NULL,
                        symbol TEXT NOT NULL DEFAULT '@',
                        color_preset TEXT NOT NULL DEFAULT 'indigo',
                        color_hex TEXT NOT NULL DEFAULT '#5865F2',
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE entries (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                        category_id TEXT NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
                        context_id TEXT REFERENCES contexts(id) ON DELETE SET NULL,
                        entry_type_id TEXT,
                        body_markdown TEXT NOT NULL,
                        search_tags_cache TEXT NOT NULL DEFAULT '',
                        vault_file_path TEXT NOT NULL UNIQUE,
                        is_pinned INTEGER NOT NULL DEFAULT 0,
                        pinned_at INTEGER,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE kanban_tasks (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                        category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
                        source_entry_id TEXT REFERENCES entries(id) ON DELETE SET NULL,
                        context_id TEXT REFERENCES contexts(id) ON DELETE SET NULL,
                        title TEXT NOT NULL,
                        description TEXT NOT NULL DEFAULT '',
                        status TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'in_progress', 'done')),
                        priority TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low', 'normal', 'high', 'urgent')),
                        position INTEGER NOT NULL DEFAULT 0,
                        vault_file_path TEXT NOT NULL UNIQUE,
                        completed_at INTEGER,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE theme_presets (
                        id TEXT PRIMARY KEY NOT NULL,
                        name TEXT NOT NULL UNIQUE,
                        sort_order INTEGER NOT NULL,
                        is_high_contrast INTEGER NOT NULL DEFAULT 0,
                        bg_rail_hex TEXT NOT NULL,
                        bg_sidebar_hex TEXT NOT NULL,
                        bg_primary_hex TEXT NOT NULL,
                        bg_elevated_hex TEXT NOT NULL,
                        bg_input_hex TEXT NOT NULL,
                        text_primary_hex TEXT NOT NULL,
                        text_secondary_hex TEXT NOT NULL,
                        text_muted_hex TEXT NOT NULL,
                        border_subtle_hex TEXT NOT NULL,
                        accent_hex TEXT NOT NULL,
                        success_hex TEXT NOT NULL,
                        warning_hex TEXT NOT NULL,
                        danger_hex TEXT NOT NULL
                    );
                    INSERT INTO theme_presets VALUES (
                        'discord_ash', 'Charcoal Gold Dark', 1, 0,
                        '#111215', '#17181C', '#1D1F24', '#252830', '#292C35',
                        '#F4F5F7', '#B8BDC7', '#858B98', '#2E323C', '#E5B842',
                        '#2DC770', '#F0B232', '#F23F43'
                    );
                    CREATE TABLE theme_settings (
                        id INTEGER PRIMARY KEY CHECK (id = 1),
                        active_preset_id TEXT NOT NULL DEFAULT 'discord_ash',
                        use_custom_accent INTEGER NOT NULL DEFAULT 0,
                        custom_accent_hex TEXT NOT NULL DEFAULT '#5865F2',
                        ui_density TEXT NOT NULL DEFAULT 'normal',
                        sidebar_width TEXT NOT NULL DEFAULT 'normal',
                        corner_style TEXT NOT NULL DEFAULT 'soft',
                        font_size_px INTEGER NOT NULL DEFAULT 15,
                        updated_at INTEGER NOT NULL
                    );
                    INSERT INTO theme_settings VALUES (1, 'discord_ash', 0, '#E5B842', 'normal', 'normal', 'soft', 15, 0);
                    CREATE TABLE security_settings (
                        id INTEGER PRIMARY KEY CHECK (id = 1),
                        screen_protection_enabled INTEGER NOT NULL DEFAULT 1,
                        updated_at INTEGER NOT NULL
                    );
                    INSERT INTO security_settings VALUES (1, 1, 5000);
                    INSERT INTO projects VALUES ('proj_legacy', 'Legacy Alpha', 'legacy_alpha', 'LA', NULL, '#313338', '', 'C:\\Vault\\projects\\legacy_alpha', 0, 0, 100, 100);
                    INSERT INTO categories VALUES ('cat_legacy', 'proj_legacy', 'General', 'general', 'general', '#', '', 'C:\\Vault\\projects\\legacy_alpha\\categories\\general', 0, 0, 100, 100);
                    INSERT INTO kanban_tasks VALUES ('tsk_legacy', 'proj_legacy', 'cat_legacy', NULL, NULL, 'Ship V2 Migration', 'Seamless SQLite upgrade', 'in_progress', 'high', 0, 'C:\\Vault\\projects\\legacy_alpha\\kanban\\tsk_legacy.json', NULL, 200, 200);",
                )
                .unwrap();
        }

        let upgraded = open_database(&db_path).expect("V1 database must migrate cleanly to V2");

        let corner_after: String = upgraded
            .query_row("SELECT corner_style FROM theme_settings WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(corner_after, "sharp");

        let col_count: i64 = upgraded
            .query_row(
                "SELECT COUNT(*) FROM kanban_columns WHERE project_id = 'proj_legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(col_count, 3);

        let (mapped_slug, mapped_name): (String, String) = upgraded
            .query_row(
                "SELECT kc.slug, kc.name
                 FROM kanban_tasks k
                 INNER JOIN kanban_columns kc ON kc.id = k.column_id
                 WHERE k.id = 'tsk_legacy'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(mapped_slug, "in_progress");
        assert_eq!(mapped_name, "In Progress");

        /* Verify custom column status beyond the old three status constraint works */
        upgraded
            .execute(
                "INSERT INTO kanban_columns (id, project_id, slug, name, color_hex, is_done_column, position, created_at, updated_at)
                 VALUES ('kcol_qa', 'proj_legacy', 'qa_review', 'QA Review', '#38BDF8', 0, 3, 300, 300)",
                [],
            )
            .unwrap();
        upgraded
            .execute(
                "UPDATE kanban_tasks SET column_id = 'kcol_qa', status = 'qa_review' WHERE id = 'tsk_legacy'",
                [],
            )
            .unwrap();

        let (prot_kept, pwd_enabled): (i64, i64) = upgraded
            .query_row(
                "SELECT screen_protection_enabled, password_lock_enabled FROM security_settings WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(prot_kept, 1);
        assert_eq!(pwd_enabled, 0);

        let legacy_ctx_count: i64 = upgraded
            .query_row(
                "SELECT COUNT(*) FROM contexts WHERE project_id = 'proj_legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(legacy_ctx_count, 0);

        let legacy_type_count: i64 = upgraded
            .query_row(
                "SELECT COUNT(*) FROM entry_types WHERE project_id = 'proj_legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(legacy_type_count, 0);

        let user_ver_after: i64 = upgraded
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(user_ver_after, TARGET_SCHEMA_USER_VERSION);
        assert!(column_exists(&upgraded, "contexts", "category_id").unwrap());
        assert!(column_exists(&upgraded, "entry_types", "category_id").unwrap());

        drop(upgraded);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn synchronizes_entries_and_kanban_fts5_triggers_and_resolves_backlinks() {
        let conn = open_memory_database().unwrap();

        conn.execute(
            "INSERT INTO projects (id, name, slug, initials, vault_folder_path, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1000, 1000)",
            params!["proj_1", "Alpha Core", "alpha_core", "AC", r"C:\Vault\projects\alpha_core"],
        )
        .unwrap();

        seed_default_kanban_columns_for_project(&conn, "proj_1", 1000).unwrap();
        let planned_col_id: String = conn
            .query_row(
                "SELECT id FROM kanban_columns WHERE project_id = 'proj_1' AND slug = 'planned'",
                [],
                |r| r.get(0),
            )
            .unwrap();

        conn.execute(
            "INSERT INTO categories (id, project_id, name, name_normalized, slug, vault_folder_path, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1000, 1000)",
            params![
                "cat_general",
                "proj_1",
                "General",
                "general",
                "general",
                r"C:\Vault\projects\alpha_core\categories\general"
            ],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO entries (id, project_id, category_id, context_id, entry_type_id, body_markdown, search_tags_cache, vault_file_path, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1001, 1001)",
            params![
                "entry_1",
                "proj_1",
                "cat_general",
                "ctx_architecture",
                "type_decision",
                "Deploying offline snapshot engine for [[Security Specs]] #storage",
                "storage",
                r"C:\Vault\projects\alpha_core\categories\general\entry_1.md"
            ],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO backlinks (id, project_id, source_entry_id, source_category_id, target_category_id, target_category_name, target_name_normalized, created_at)
             VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, 1001)",
            params![
                "bl_1",
                "proj_1",
                "entry_1",
                "cat_general",
                "Security Specs",
                "security specs"
            ],
        )
        .unwrap();

        let fts_hits_initial: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM entries_fts WHERE entries_fts MATCH 'snapshot'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fts_hits_initial, 1);

        conn.execute(
            "UPDATE entries SET body_markdown = 'Refactored cryptographic manifest verifier' WHERE id = 'entry_1'",
            [],
        )
        .unwrap();

        let old_hits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM entries_fts WHERE entries_fts MATCH 'snapshot'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old_hits, 0);

        let new_hits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM entries_fts WHERE entries_fts MATCH 'cryptographic'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(new_hits, 1);

        conn.execute(
            "INSERT INTO categories (id, project_id, name, name_normalized, slug, vault_folder_path, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1005, 1005)",
            params![
                "cat_sec",
                "proj_1",
                "Security Specs",
                "security specs",
                "security_specs",
                r"C:\Vault\projects\alpha_core\categories\security_specs"
            ],
        )
        .unwrap();

        let resolved_target: Option<String> = conn
            .query_row(
                "SELECT target_category_id FROM backlinks WHERE id = 'bl_1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(resolved_target.as_deref(), Some("cat_sec"));

        conn.execute(
            "INSERT INTO kanban_tasks (id, project_id, column_id, category_id, title, description, status, vault_file_path, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'planned', ?7, 1010, 1010)",
            params![
                "task_1",
                "proj_1",
                planned_col_id,
                "cat_sec",
                "Audit Win32 display affinity",
                "Verify black capture frame under screen recording",
                r"C:\Vault\projects\alpha_core\kanban\task_1.json"
            ],
        )
        .unwrap();

        let kanban_hits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM kanban_tasks_fts WHERE kanban_tasks_fts MATCH 'affinity'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kanban_hits, 1);

        conn.execute("DELETE FROM entries WHERE id = 'entry_1'", [])
            .unwrap();
        let entry_hits_after_delete: i64 = conn
            .query_row("SELECT COUNT(*) FROM entries_fts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(entry_hits_after_delete, 0);

        conn.execute("DELETE FROM kanban_tasks WHERE id = 'task_1'", [])
            .unwrap();
        let kanban_hits_after_delete: i64 = conn
            .query_row("SELECT COUNT(*) FROM kanban_tasks_fts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(kanban_hits_after_delete, 0);
    }

    #[test]
    fn configures_five_second_sqlite_busy_timeout_on_disk_database() {
        let sandbox = env::temp_dir().join(format!("stp_busy_to_{}", Uuid::new_v4()));
        let db_path = sandbox.join("index").join("savetheplan.db");
        let conn = open_database(&db_path).expect("disk SQLite database must open");
        let timeout_ms: i64 = conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(timeout_ms, 5_000);
        drop(conn);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn migrates_v5_database_to_v6_cloning_metadata_per_channel_without_altering_entries() {
        let sandbox = env::temp_dir().join(format!("stp_v5_v6_meta_{}", Uuid::new_v4()));
        fs::create_dir_all(&sandbox).unwrap();
        let db_path = sandbox.join("v5_workspace.db");
        let entry_md_path = sandbox.join("entry_1.md");
        let original_disk_md = "# Preserved Entry\n\nOriginal disk markdown must stay untouched.\n";
        fs::write(&entry_md_path, original_disk_md).unwrap();

        {
            let v5_conn = Connection::open(&db_path).unwrap();
            v5_conn
                .execute_batch(
                    "PRAGMA foreign_keys = ON;
                    CREATE TABLE projects (
                        id TEXT PRIMARY KEY NOT NULL,
                        name TEXT NOT NULL,
                        slug TEXT NOT NULL UNIQUE,
                        initials TEXT NOT NULL,
                        icon_image_path TEXT,
                        icon_bg_hex TEXT NOT NULL DEFAULT '#313338',
                        theme_preset_id TEXT,
                        theme_accent_hex TEXT,
                        theme_corner_style TEXT,
                        theme_gradient_mode TEXT,
                        overview_markdown TEXT NOT NULL DEFAULT '',
                        vault_folder_path TEXT NOT NULL UNIQUE,
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        is_archived INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE category_groups (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                        name TEXT NOT NULL,
                        name_normalized TEXT NOT NULL,
                        color_hex TEXT,
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        is_collapsed INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE categories (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                        group_id TEXT,
                        name TEXT NOT NULL,
                        name_normalized TEXT NOT NULL,
                        slug TEXT NOT NULL,
                        channel_symbol TEXT NOT NULL DEFAULT '#',
                        description TEXT NOT NULL DEFAULT '',
                        color_hex TEXT,
                        is_highlighted INTEGER NOT NULL DEFAULT 0,
                        vault_folder_path TEXT NOT NULL,
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        is_archived INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE contexts (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
                        name TEXT NOT NULL,
                        symbol TEXT NOT NULL DEFAULT '@',
                        color_preset TEXT NOT NULL DEFAULT 'indigo',
                        color_hex TEXT NOT NULL DEFAULT '#5865F2',
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE UNIQUE INDEX idx_contexts_global_name ON contexts (lower(name)) WHERE project_id IS NULL;
                    CREATE UNIQUE INDEX idx_contexts_project_name ON contexts (project_id, lower(name)) WHERE project_id IS NOT NULL;
                    CREATE TABLE entry_types (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
                        name TEXT NOT NULL,
                        symbol TEXT NOT NULL DEFAULT '*',
                        color_preset TEXT NOT NULL DEFAULT 'emerald',
                        color_hex TEXT NOT NULL DEFAULT '#23A55A',
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE UNIQUE INDEX idx_entry_types_global_name ON entry_types (lower(name)) WHERE project_id IS NULL;
                    CREATE UNIQUE INDEX idx_entry_types_project_name ON entry_types (project_id, lower(name)) WHERE project_id IS NOT NULL;
                    CREATE TABLE entries (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                        category_id TEXT NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
                        context_id TEXT REFERENCES contexts(id) ON DELETE SET NULL,
                        entry_type_id TEXT REFERENCES entry_types(id) ON DELETE SET NULL,
                        body_markdown TEXT NOT NULL,
                        search_tags_cache TEXT NOT NULL DEFAULT '',
                        vault_file_path TEXT NOT NULL UNIQUE,
                        is_pinned INTEGER NOT NULL DEFAULT 0,
                        pinned_at INTEGER,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE kanban_columns (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                        slug TEXT NOT NULL,
                        name TEXT NOT NULL,
                        color_hex TEXT NOT NULL DEFAULT '#E5B842',
                        is_done_column INTEGER NOT NULL DEFAULT 0,
                        position INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE kanban_tasks (
                        id TEXT PRIMARY KEY NOT NULL,
                        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                        column_id TEXT NOT NULL REFERENCES kanban_columns(id),
                        category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
                        source_entry_id TEXT REFERENCES entries(id) ON DELETE SET NULL,
                        context_id TEXT REFERENCES contexts(id) ON DELETE SET NULL,
                        title TEXT NOT NULL,
                        description TEXT NOT NULL DEFAULT '',
                        status TEXT NOT NULL DEFAULT 'planned',
                        priority TEXT NOT NULL DEFAULT 'normal',
                        position INTEGER NOT NULL DEFAULT 0,
                        vault_file_path TEXT NOT NULL UNIQUE,
                        completed_at INTEGER,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    INSERT INTO projects VALUES ('proj_v5', 'V5 Project', 'v5_project', 'V5', NULL, '#313338', NULL, NULL, NULL, NULL, '', 'C:\\Vault\\projects\\v5', 0, 0, 1000, 1000);
                    INSERT INTO kanban_columns VALUES ('kcol_v5', 'proj_v5', 'planned', 'Planned', '#E5B842', 0, 0, 1000, 1000);
                    INSERT INTO categories VALUES ('cat_v5_a', 'proj_v5', NULL, 'Alpha', 'alpha', 'alpha', '#', '', NULL, 0, 'C:\\Vault\\projects\\v5\\categories\\alpha', 0, 0, 1001, 1001);
                    INSERT INTO categories VALUES ('cat_v5_b', 'proj_v5', NULL, 'Beta', 'beta', 'beta', '#', '', NULL, 0, 'C:\\Vault\\projects\\v5\\categories\\beta', 1, 0, 1002, 1002);
                    INSERT INTO contexts VALUES ('ctx_global_arch', NULL, 'Architecture', '@', 'indigo', '#5865F2', 1, 0, 0);
                    INSERT INTO contexts VALUES ('ctx_proj_arch', 'proj_v5', 'Architecture', '@', 'indigo', '#5865F2', 1, 1000, 1000);
                    INSERT INTO contexts VALUES ('ctx_proj_ops', 'proj_v5', 'Operations', '!', 'amber', '#F59E0B', 2, 1000, 1000);
                    INSERT INTO contexts VALUES ('ctx_proj_unused', 'proj_v5', 'Unused', '?', 'cyan', '#06B6D4', 3, 1000, 1000);
                    INSERT INTO entry_types VALUES ('type_global_note', NULL, 'Note', '#', 'slate', '#94A3B8', 1, 0, 0);
                    INSERT INTO entry_types VALUES ('type_proj_dec', 'proj_v5', 'Decision', '*', 'emerald', '#23A55A', 1, 1000, 1000);
                    INSERT INTO kanban_tasks VALUES ('tsk_chan_a', 'proj_v5', 'kcol_v5', 'cat_v5_a', NULL, 'ctx_proj_arch', 'Channel A Task', '', 'planned', 'normal', 0, 'C:\\Vault\\projects\\v5\\kanban\\t1.json', NULL, 1005, 1005);
                    INSERT INTO kanban_tasks VALUES ('tsk_serverwide', 'proj_v5', 'kcol_v5', NULL, NULL, 'ctx_proj_ops', 'Serverwide Task', '', 'planned', 'normal', 1, 'C:\\Vault\\projects\\v5\\kanban\\t2.json', NULL, 1006, 1006);
                    PRAGMA user_version = 5;",
                )
                .unwrap();

            v5_conn
                .execute(
                    "INSERT INTO entries VALUES ('ent_v5_1', 'proj_v5', 'cat_v5_a', 'ctx_proj_arch', 'type_proj_dec', 'Preserve exact text   ', '', ?1, 0, NULL, 1003, 999999)",
                    params![entry_md_path.to_string_lossy().to_string()],
                )
                .unwrap();
            v5_conn
                .execute(
                    "INSERT INTO entries VALUES ('ent_v5_global', 'proj_v5', 'cat_v5_b', 'ctx_global_arch', 'type_global_note', 'Global ref entry', '', 'C:\\Vault\\projects\\v5\\categories\\beta\\e2.md', 0, NULL, 1004, 888888)",
                    [],
                )
                .unwrap();
        }

        let migrated = open_database(&db_path).expect("V5 database must migrate cleanly to V6");

        let ver: i64 = migrated
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, TARGET_SCHEMA_USER_VERSION);

        /* Channel A has 3 cloned project contexts; Channel B has 3 cloned project contexts (Global Architecture shares the same name and reuses Channel B's Architecture clone) */
        let ctx_a_count: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM contexts WHERE category_id = 'cat_v5_a'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let ctx_b_count: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM contexts WHERE category_id = 'cat_v5_b'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ctx_a_count, 3);
        assert_eq!(ctx_b_count, 3);

        /* Channel B also received a clone of the global Note entry type referenced by ent_v5_global */
        let type_a_count: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM entry_types WHERE category_id = 'cat_v5_a'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let type_b_count: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM entry_types WHERE category_id = 'cat_v5_b'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(type_a_count, 1);
        assert_eq!(type_b_count, 2);

        /* Entry 1 was remapped to Channel A's cloned context & type without changing text/updated_at/disk */
        let (ent1_ctx, ent1_type, ent1_body, ent1_updated): (String, String, String, i64) = migrated
            .query_row(
                "SELECT context_id, entry_type_id, body_markdown, updated_at FROM entries WHERE id = 'ent_v5_1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_ne!(ent1_ctx, "ctx_proj_arch");
        assert_ne!(ent1_type, "type_proj_dec");
        assert_eq!(ent1_body, "Preserve exact text   ");
        assert_eq!(ent1_updated, 999999);
        assert_eq!(fs::read_to_string(&entry_md_path).unwrap(), original_disk_md);

        let ent1_ctx_cat: String = migrated
            .query_row(
                "SELECT category_id FROM contexts WHERE id = ?1",
                params![ent1_ctx],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ent1_ctx_cat, "cat_v5_a");

        /* Entry 2's global context & type were cloned/remapped onto Channel B */
        let (ent2_ctx_cat, ent2_type_cat): (String, String) = migrated
            .query_row(
                "SELECT c.category_id, et.category_id
                 FROM entries e
                 INNER JOIN contexts c ON c.id = e.context_id
                 INNER JOIN entry_types et ON et.id = e.entry_type_id
                 WHERE e.id = 'ent_v5_global'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(ent2_ctx_cat, "cat_v5_b");
        assert_eq!(ent2_type_cat, "cat_v5_b");

        /* Channel-bound kanban task remapped to Channel A clone; serverwide task kept legacy ref */
        let tsk_chan_ctx: String = migrated
            .query_row(
                "SELECT context_id FROM kanban_tasks WHERE id = 'tsk_chan_a'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tsk_chan_ctx, ent1_ctx);

        let tsk_serverwide_ctx: String = migrated
            .query_row(
                "SELECT context_id FROM kanban_tasks WHERE id = 'tsk_serverwide'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tsk_serverwide_ctx, "ctx_proj_ops");

        /* Unreferenced legacy project rows deleted, referenced serverwide legacy row kept */
        let unreferenced_remaining: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM contexts WHERE id IN ('ctx_proj_arch', 'ctx_proj_unused')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(unreferenced_remaining, 0);

        let serverwide_ref_exists: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM contexts WHERE id = 'ctx_proj_ops'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(serverwide_ref_exists, 1);

        let legacy_types_remaining: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM entry_types WHERE project_id = 'proj_v5' AND category_id IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(legacy_types_remaining, 0);

        /* New channel created post-migration starts with empty metadata */
        migrated
            .execute(
                "INSERT INTO categories (id, project_id, name, name_normalized, slug, vault_folder_path, created_at, updated_at)
                 VALUES ('cat_v6_new', 'proj_v5', 'Fresh', 'fresh', 'fresh', 'C:\\Vault\\projects\\v5\\categories\\fresh', 2000, 2000)",
                [],
            )
            .unwrap();
        let fresh_ctx_count: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM contexts WHERE category_id = 'cat_v6_new'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let fresh_type_count: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM entry_types WHERE category_id = 'cat_v6_new'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fresh_ctx_count, 0);
        assert_eq!(fresh_type_count, 0);

        drop(migrated);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn migrates_v5_light_themes_to_v6_fk_safely_and_softens_existing_presets() {
        let sandbox = env::temp_dir().join(format!("stp_v5_v6_theme_{}", Uuid::new_v4()));
        fs::create_dir_all(&sandbox).unwrap();
        let db_path = sandbox.join("v5_themes.db");

        {
            let v5_conn = Connection::open(&db_path).unwrap();
            v5_conn
                .execute_batch(
                    "PRAGMA foreign_keys = ON;
                    CREATE TABLE theme_presets (
                        id TEXT PRIMARY KEY NOT NULL,
                        name TEXT NOT NULL UNIQUE,
                        sort_order INTEGER NOT NULL,
                        is_high_contrast INTEGER NOT NULL DEFAULT 0 CHECK (is_high_contrast IN (0, 1)),
                        bg_rail_hex TEXT NOT NULL,
                        bg_sidebar_hex TEXT NOT NULL,
                        bg_primary_hex TEXT NOT NULL,
                        bg_elevated_hex TEXT NOT NULL,
                        bg_input_hex TEXT NOT NULL,
                        text_primary_hex TEXT NOT NULL,
                        text_secondary_hex TEXT NOT NULL,
                        text_muted_hex TEXT NOT NULL,
                        border_subtle_hex TEXT NOT NULL,
                        accent_hex TEXT NOT NULL,
                        success_hex TEXT NOT NULL,
                        warning_hex TEXT NOT NULL,
                        danger_hex TEXT NOT NULL
                    );
                    CREATE TABLE theme_settings (
                        id INTEGER PRIMARY KEY CHECK (id = 1),
                        active_preset_id TEXT NOT NULL DEFAULT 'discord_ash' REFERENCES theme_presets(id),
                        use_custom_accent INTEGER NOT NULL DEFAULT 0,
                        custom_accent_hex TEXT NOT NULL DEFAULT '#5865F2',
                        ui_density TEXT NOT NULL DEFAULT 'normal',
                        sidebar_width_px INTEGER NOT NULL DEFAULT 256,
                        corner_style TEXT NOT NULL DEFAULT 'sharp',
                        gradient_mode TEXT NOT NULL DEFAULT 'subtle',
                        font_size_px INTEGER NOT NULL DEFAULT 15,
                        category_color_theme_enabled INTEGER NOT NULL DEFAULT 1,
                        server_themes_enabled INTEGER NOT NULL DEFAULT 1,
                        show_channel_entry_counts INTEGER NOT NULL DEFAULT 1,
                        language TEXT NOT NULL DEFAULT 'en',
                        updated_at INTEGER NOT NULL
                    );
                    CREATE TABLE projects (
                        id TEXT PRIMARY KEY NOT NULL,
                        name TEXT NOT NULL,
                        slug TEXT NOT NULL UNIQUE,
                        initials TEXT NOT NULL,
                        icon_image_path TEXT,
                        icon_bg_hex TEXT NOT NULL DEFAULT '#313338',
                        theme_preset_id TEXT REFERENCES theme_presets(id) ON DELETE SET NULL,
                        theme_accent_hex TEXT,
                        theme_corner_style TEXT,
                        theme_gradient_mode TEXT,
                        overview_markdown TEXT NOT NULL DEFAULT '',
                        vault_folder_path TEXT NOT NULL UNIQUE,
                        sort_order INTEGER NOT NULL DEFAULT 0,
                        is_archived INTEGER NOT NULL DEFAULT 0,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL
                    );
                    INSERT INTO theme_presets VALUES
                        ('discord_ash', 'Charcoal Gold Dark', 1, 0, '#111215', '#17181C', '#1D1F24', '#252830', '#292C35', '#F4F5F7', '#B8BDC7', '#858B98', '#2E323C', '#E5B842', '#2DC770', '#F0B232', '#F23F43'),
                        ('hc_gold_black', 'High Contrast Gold on Black', 3, 1, '#000000', '#000000', '#000000', '#0F0D00', '#171400', '#FFD700', '#FFE866', '#CCB000', '#FFD700', '#FFD700', '#00FF88', '#FFAE00', '#FF4444'),
                        ('tokyo_storm', 'Tokyo Night Storm', 7, 0, '#16161E', '#1A1B26', '#24283B', '#292E42', '#1F2335', '#C0CAF5', '#A9B1D6', '#737AA2', '#3B4261', '#7AA2F7', '#9ECE6A', '#E0AF68', '#F7768E'),
                        ('emerald_canopy', 'Emerald Canopy', 10, 0, '#091410', '#0F201A', '#152B23', '#1D392E', '#234538', '#ECFDF5', '#A7F3D0', '#6EE7B7', '#2A5243', '#10B981', '#34D399', '#FBBF24', '#F87171'),
                        ('sandstone_warm', 'Sandstone Warm Light', 18, 0, '#DDD6CA', '#EAE4DA', '#F5F1EA', '#FFFFFF', '#EAE4DA', '#1F1C18', '#4A443C', '#787065', '#D4CCC0', '#B45309', '#15803D', '#B45309', '#B91C1C'),
                        ('paper_daylight', 'Paper Daylight', 19, 0, '#E2E8F0', '#F1F5F9', '#FFFFFF', '#F8FAFC', '#F1F5F9', '#0F172A', '#334155', '#64748B', '#CBD5E1', '#2563EB', '#16A34A', '#D97706', '#DC2626'),
                        ('mint_studio_light', 'Mint Studio Light', 20, 0, '#D5E6DF', '#E6F2ED', '#F6FBF9', '#FFFFFF', '#E6F2ED', '#0F2920', '#2C4F42', '#5A7D70', '#C2DBD1', '#059669', '#16A34A', '#D97706', '#DC2626');
                    INSERT INTO theme_settings VALUES (1, 'paper_daylight', 0, '#E5B842', 'normal', 256, 'sharp', 'subtle', 15, 1, 1, 1, 'en', 500);
                    INSERT INTO projects VALUES ('proj_light', 'Light Server', 'light_server', 'LS', NULL, '#313338', 'sandstone_warm', NULL, NULL, NULL, '', 'C:\\Vault\\projects\\light', 0, 0, 100, 100);
                    INSERT INTO projects VALUES ('proj_dark', 'Dark Server', 'dark_server', 'DS', NULL, '#313338', 'tokyo_storm', NULL, NULL, NULL, '', 'C:\\Vault\\projects\\dark', 1, 0, 101, 101);
                    PRAGMA user_version = 5;",
                )
                .unwrap();
        }

        let migrated = open_database(&db_path).expect("V5 Light theme DB must migrate to V6 without FK error");

        let user_ver: i64 = migrated
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(user_ver, TARGET_SCHEMA_USER_VERSION);

        let preset_count: i64 = migrated
            .query_row("SELECT COUNT(*) FROM theme_presets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(preset_count, 34);

        let light_count: i64 = migrated
            .query_row(
                "SELECT COUNT(*) FROM theme_presets WHERE id IN ('sandstone_warm', 'paper_daylight', 'mint_studio_light')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(light_count, 0);

        let active_preset: String = migrated
            .query_row("SELECT active_preset_id FROM theme_settings WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(active_preset, "discord_ash");

        let light_proj_preset: Option<String> = migrated
            .query_row("SELECT theme_preset_id FROM projects WHERE id = 'proj_light'", [], |r| r.get(0))
            .unwrap();
        assert!(light_proj_preset.is_none());

        let dark_proj_preset: Option<String> = migrated
            .query_row("SELECT theme_preset_id FROM projects WHERE id = 'proj_dark'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(dark_proj_preset.as_deref(), Some("tokyo_storm"));

        let (emerald_accent, emerald_success): (String, String) = migrated
            .query_row(
                "SELECT accent_hex, success_hex FROM theme_presets WHERE id = 'emerald_canopy'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(emerald_accent, "#6DB396");
        assert_eq!(emerald_success, "#5AA37E");

        let hc_gold_accent: String = migrated
            .query_row(
                "SELECT accent_hex FROM theme_presets WHERE id = 'hc_gold_black'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(hc_gold_accent, "#D8BF6B");

        drop(migrated);
        let _ = fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn migrates_v6_security_settings_to_v7_keeping_the_app_password_and_protection() {
        let mut conn = open_memory_database().unwrap();
        /* Rebuild the v6 shape: security_settings without the v7 columns, no lock tables */
        conn.execute_batch(
            "DROP TABLE project_locks;
             DROP TABLE category_locks;
             DROP TABLE security_settings;
             CREATE TABLE security_settings (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 screen_protection_enabled INTEGER NOT NULL DEFAULT 0 CHECK (screen_protection_enabled IN (0, 1)),
                 password_lock_enabled INTEGER NOT NULL DEFAULT 0 CHECK (password_lock_enabled IN (0, 1)),
                 password_hash TEXT NOT NULL DEFAULT '',
                 ambient_seed_enabled INTEGER NOT NULL DEFAULT 0 CHECK (ambient_seed_enabled IN (0, 1)),
                 last_ambient_seed_at INTEGER,
                 updated_at INTEGER NOT NULL
             );
             INSERT INTO security_settings (id, screen_protection_enabled, password_lock_enabled, password_hash, updated_at)
             VALUES (1, 1, 1, '$argon2id$v=19$test', 42);
             PRAGMA user_version = 6;",
        )
        .unwrap();

        initialize_connection(&mut conn).unwrap();
        /* A second run over the migrated index changes nothing */
        initialize_connection(&mut conn).unwrap();

        let user_ver: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(user_ver, TARGET_SCHEMA_USER_VERSION);
        let rec = crate::db::theme_repo::get_stored_security_record(&conn).unwrap();
        assert!(rec.screen_protection_enabled);
        assert!(rec.password_lock_enabled);
        assert_eq!(rec.password_hash, "$argon2id$v=19$test");
        assert!(!rec.privacy_veil_enabled);
        assert_eq!(rec.auto_lock_minutes, 0);
        assert!(!rec.lock_on_minimize);
        assert!(!rec.lock_on_session_lock);
        assert_eq!(rec.clipboard_clear_seconds, 0);
        assert!(table_exists(&conn, "project_locks").unwrap());
        assert!(table_exists(&conn, "category_locks").unwrap());

        /* The CHECK constraints of the added columns hold */
        assert!(conn
            .execute("UPDATE security_settings SET auto_lock_minutes = 5000 WHERE id = 1", [])
            .is_err());
        let input = crate::domain::models::SecurityPreferencesInput {
            privacy_veil_enabled: true,
            auto_lock_minutes: 5,
            lock_on_minimize: true,
            lock_on_session_lock: true,
            clipboard_clear_seconds: 20,
        };
        let saved = crate::db::theme_repo::set_security_preferences(&conn, &input).unwrap();
        assert!(saved.privacy_veil_enabled && saved.lock_on_minimize && saved.lock_on_session_lock);
        assert_eq!((saved.auto_lock_minutes, saved.clipboard_clear_seconds), (5, 20));
        let too_long = crate::domain::models::SecurityPreferencesInput {
            clipboard_clear_seconds: 3601,
            ..input
        };
        assert!(crate::db::theme_repo::set_security_preferences(&conn, &too_long).is_err());
    }

    #[test]
    fn migrates_v7_index_to_v8_adding_the_floating_note_tables_idempotently() {
        let mut conn = open_memory_database().unwrap();
        /* Rebuild the v7 shape: everything except the floating note tables */
        conn.execute_batch(
            "DROP TABLE float_note_plugin_docs;
             DROP TABLE float_note_images;
             DROP TABLE float_notes;
             PRAGMA user_version = 7;",
        )
        .unwrap();
        assert!(!table_exists(&conn, "float_notes").unwrap());

        initialize_connection(&mut conn).unwrap();
        /* A second run over the migrated index changes nothing */
        initialize_connection(&mut conn).unwrap();

        let user_ver: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(user_ver, 8);
        for table in ["float_notes", "float_note_images", "float_note_plugin_docs"] {
            assert!(table_exists(&conn, table).unwrap(), "{table} must exist");
        }

        /* Constraints and the cascade from a note to its images and plugin documents hold */
        let id = "0123456789abcdef0123456789abcdef";
        conn.execute(
            "INSERT INTO float_notes (id, created_at, updated_at) VALUES (?1, 1, 1)",
            params![id],
        )
        .unwrap();
        assert!(conn
            .execute(
                "INSERT INTO float_notes (id, created_at, updated_at) VALUES ('short', 1, 1)",
                [],
            )
            .is_err());
        assert!(conn
            .execute(
                "UPDATE float_notes SET opacity_percent = 10 WHERE id = ?1",
                params![id],
            )
            .is_err());
        conn.execute(
            "INSERT INTO float_note_images (note_id, id, blake3_hash, file_ext, mime_type, byte_size, created_at)
             VALUES (?1, ?1, ?2, 'png', 'image/png', 10, 1)",
            params![id, "a".repeat(64)],
        )
        .unwrap();
        assert!(conn
            .execute(
                "INSERT INTO float_note_images (note_id, id, blake3_hash, file_ext, mime_type, byte_size, created_at)
                 VALUES (?1, ?1, ?2, 'svg', 'image/svg+xml', 10, 1)",
                params![id, "b".repeat(64)],
            )
            .is_err());
        conn.execute(
            "INSERT INTO float_note_plugin_docs (note_id, plugin_id, view_id, doc_json, updated_at)
             VALUES (?1, 'whiteboard', 'board', '{}', 1)",
            params![id],
        )
        .unwrap();
        conn.execute("DELETE FROM float_notes WHERE id = ?1", params![id])
            .unwrap();
        let leftovers: i64 = conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM float_note_images) + (SELECT COUNT(*) FROM float_note_plugin_docs)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(leftovers, 0);
    }
}

/* ============================================================================
 * A Project by Studio DLLusion (https://www.dllusion.com)
 * Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
 *
 * Created for the free community, against corporate exploitation.
 * Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
 * and the official YouTube channel link must remain intact and unaltered
 * in all copies and derivative works.
 * ============================================================================ */

/* SaveThePlan Local SQLite and FTS5 Schema V3 */
/* 100 percent offline embedded index synchronized with local vault files */

PRAGMA synchronous = FULL;
PRAGMA foreign_keys = ON;
PRAGMA temp_store = MEMORY;

/* 1. Projects */
CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    slug TEXT NOT NULL UNIQUE CHECK (length(trim(slug)) > 0),
    initials TEXT NOT NULL CHECK (length(trim(initials)) BETWEEN 1 AND 4),
    icon_image_path TEXT,
    icon_bg_hex TEXT NOT NULL DEFAULT '#313338' CHECK (length(icon_bg_hex) = 7 AND substr(icon_bg_hex, 1, 1) = '#'),
    theme_preset_id TEXT REFERENCES theme_presets(id) ON DELETE SET NULL,
    theme_accent_hex TEXT CHECK (theme_accent_hex IS NULL OR (length(theme_accent_hex) = 7 AND substr(theme_accent_hex, 1, 1) = '#')),
    theme_corner_style TEXT CHECK (theme_corner_style IS NULL OR theme_corner_style IN ('sharp', 'soft', 'round')),
    theme_gradient_mode TEXT CHECK (theme_gradient_mode IS NULL OR theme_gradient_mode IN ('flat', 'subtle', 'rich')),
    overview_markdown TEXT NOT NULL DEFAULT '',
    vault_folder_path TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0 CHECK (is_archived IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_projects_sort
    ON projects (is_archived, sort_order ASC, created_at ASC);

/* 2. Collapsible Category Groups (Discord style folders) and Text Channels */
CREATE TABLE IF NOT EXISTS category_groups (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    name_normalized TEXT NOT NULL CHECK (length(trim(name_normalized)) > 0),
    color_hex TEXT CHECK (color_hex IS NULL OR (length(color_hex) = 7 AND substr(color_hex, 1, 1) = '#')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_collapsed INTEGER NOT NULL DEFAULT 0 CHECK (is_collapsed IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (project_id, name_normalized)
);

CREATE INDEX IF NOT EXISTS idx_category_groups_project_sort
    ON category_groups (project_id, sort_order ASC, created_at ASC);

CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    group_id TEXT REFERENCES category_groups(id) ON DELETE SET NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    name_normalized TEXT NOT NULL CHECK (length(trim(name_normalized)) > 0),
    slug TEXT NOT NULL CHECK (length(trim(slug)) > 0),
    channel_symbol TEXT NOT NULL DEFAULT '#',
    description TEXT NOT NULL DEFAULT '',
    color_hex TEXT CHECK (color_hex IS NULL OR (length(color_hex) = 7 AND substr(color_hex, 1, 1) = '#')),
    is_highlighted INTEGER NOT NULL DEFAULT 0 CHECK (is_highlighted IN (0, 1)),
    vault_folder_path TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0 CHECK (is_archived IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (project_id, name_normalized),
    UNIQUE (project_id, slug)
);

CREATE INDEX IF NOT EXISTS idx_categories_project_sort
    ON categories (project_id, is_archived, sort_order ASC, created_at ASC);

CREATE INDEX IF NOT EXISTS idx_categories_project_group_sort
    ON categories (project_id, group_id, is_archived, sort_order ASC, created_at ASC);

/* 3. Optional Entry Contexts with custom name, symbol, and color preset */
CREATE TABLE IF NOT EXISTS contexts (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    category_id TEXT REFERENCES categories(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    symbol TEXT NOT NULL DEFAULT '@',
    color_preset TEXT NOT NULL DEFAULT 'indigo',
    color_hex TEXT NOT NULL DEFAULT '#5865F2' CHECK (length(color_hex) = 7 AND substr(color_hex, 1, 1) = '#'),
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_contexts_global_name
    ON contexts (lower(name))
    WHERE project_id IS NULL AND category_id IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_contexts_project_name
    ON contexts (project_id, lower(name))
    WHERE project_id IS NOT NULL AND category_id IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_contexts_category_name
    ON contexts (category_id, lower(name))
    WHERE category_id IS NOT NULL;

/* 4. Optional Entry Types */
CREATE TABLE IF NOT EXISTS entry_types (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    category_id TEXT REFERENCES categories(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    symbol TEXT NOT NULL DEFAULT '*',
    color_preset TEXT NOT NULL DEFAULT 'emerald',
    color_hex TEXT NOT NULL DEFAULT '#4A9E73' CHECK (length(color_hex) = 7 AND substr(color_hex, 1, 1) = '#'),
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_entry_types_global_name
    ON entry_types (lower(name))
    WHERE project_id IS NULL AND category_id IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_entry_types_project_name
    ON entry_types (project_id, lower(name))
    WHERE project_id IS NOT NULL AND category_id IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_entry_types_category_name
    ON entry_types (category_id, lower(name))
    WHERE category_id IS NOT NULL;

/* 5. Channel Stream Entries */
CREATE TABLE IF NOT EXISTS entries (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    category_id TEXT NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    context_id TEXT REFERENCES contexts(id) ON DELETE SET NULL,
    entry_type_id TEXT REFERENCES entry_types(id) ON DELETE SET NULL,
    body_markdown TEXT NOT NULL,
    search_tags_cache TEXT NOT NULL DEFAULT '',
    vault_file_path TEXT NOT NULL UNIQUE,
    is_pinned INTEGER NOT NULL DEFAULT 0 CHECK (is_pinned IN (0, 1)),
    pinned_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_entries_category_timeline
    ON entries (category_id, created_at ASC);

CREATE INDEX IF NOT EXISTS idx_entries_category_pinned
    ON entries (category_id, is_pinned, pinned_at DESC)
    WHERE is_pinned = 1;

CREATE INDEX IF NOT EXISTS idx_entries_project_recent
    ON entries (project_id, created_at DESC);

/* 6. Local File Attachments on Entries */
CREATE TABLE IF NOT EXISTS entry_attachments (
    id TEXT PRIMARY KEY NOT NULL,
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    original_file_name TEXT NOT NULL,
    stored_vault_path TEXT NOT NULL,
    extension TEXT NOT NULL DEFAULT '',
    byte_size INTEGER NOT NULL CHECK (byte_size >= 0),
    blake3_hash TEXT NOT NULL CHECK (length(blake3_hash) = 64),
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_attachments_entry
    ON entry_attachments (entry_id);

CREATE INDEX IF NOT EXISTS idx_attachments_project_hash
    ON entry_attachments (project_id, blake3_hash);

/* 7. Double Bracket Category Backlinks */
CREATE TABLE IF NOT EXISTS backlinks (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    source_entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    source_category_id TEXT NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    target_category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
    target_category_name TEXT NOT NULL,
    target_name_normalized TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (source_entry_id, target_name_normalized)
);

CREATE INDEX IF NOT EXISTS idx_backlinks_target_category
    ON backlinks (target_category_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_backlinks_unresolved_lookup
    ON backlinks (project_id, target_name_normalized);

CREATE TRIGGER IF NOT EXISTS trg_categories_resolve_backlinks
AFTER INSERT ON categories
BEGIN
    UPDATE backlinks
    SET target_category_id = NEW.id,
        target_category_name = NEW.name
    WHERE project_id = NEW.project_id
      AND target_name_normalized = NEW.name_normalized
      AND target_category_id IS NULL;
END;

CREATE TRIGGER IF NOT EXISTS trg_categories_rename_backlinks
AFTER UPDATE OF name, name_normalized ON categories
BEGIN
    UPDATE backlinks
    SET target_category_name = NEW.name
    WHERE target_category_id = NEW.id;

    UPDATE backlinks
    SET target_category_id = NEW.id,
        target_category_name = NEW.name
    WHERE project_id = NEW.project_id
      AND target_name_normalized = NEW.name_normalized
      AND target_category_id IS NULL;
END;

/* 8. Hashtag Topics and Entry Topic Links */
CREATE TABLE IF NOT EXISTS topics (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    tag_normalized TEXT NOT NULL CHECK (length(trim(tag_normalized)) > 0),
    display_tag TEXT NOT NULL CHECK (length(trim(display_tag)) > 0),
    created_at INTEGER NOT NULL,
    UNIQUE (project_id, tag_normalized)
);

CREATE TABLE IF NOT EXISTS entry_topics (
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    topic_id TEXT NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
    PRIMARY KEY (entry_id, topic_id)
);

CREATE INDEX IF NOT EXISTS idx_entry_topics_topic
    ON entry_topics (topic_id);

/* 9. Dynamic User Customizable Project Plan Columns and Tasks */
CREATE TABLE IF NOT EXISTS kanban_columns (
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
    ON kanban_columns (project_id, position ASC, created_at ASC);

CREATE TABLE IF NOT EXISTS kanban_tasks (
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
);

CREATE INDEX IF NOT EXISTS idx_kanban_project_column
    ON kanban_tasks (project_id, column_id, position ASC, created_at ASC);

CREATE INDEX IF NOT EXISTS idx_kanban_project_category
    ON kanban_tasks (project_id, category_id, column_id, position ASC);

CREATE UNIQUE INDEX IF NOT EXISTS idx_kanban_tasks_source_entry
    ON kanban_tasks (source_entry_id)
    WHERE source_entry_id IS NOT NULL;

/* 10. FTS5 Instant Global Search Virtual Tables and Sync Triggers */
CREATE VIRTUAL TABLE IF NOT EXISTS entries_fts USING fts5 (
    entry_id UNINDEXED,
    project_id UNINDEXED,
    category_id UNINDEXED,
    body_markdown,
    search_tags_cache,
    tokenize = 'porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS trg_entries_fts_insert
AFTER INSERT ON entries
BEGIN
    INSERT INTO entries_fts (entry_id, project_id, category_id, body_markdown, search_tags_cache)
    VALUES (NEW.id, NEW.project_id, NEW.category_id, NEW.body_markdown, NEW.search_tags_cache);
END;

CREATE TRIGGER IF NOT EXISTS trg_entries_fts_update
AFTER UPDATE OF body_markdown, search_tags_cache, category_id ON entries
BEGIN
    DELETE FROM entries_fts WHERE entry_id = OLD.id;
    INSERT INTO entries_fts (entry_id, project_id, category_id, body_markdown, search_tags_cache)
    VALUES (NEW.id, NEW.project_id, NEW.category_id, NEW.body_markdown, NEW.search_tags_cache);
END;

CREATE TRIGGER IF NOT EXISTS trg_entries_fts_delete
AFTER DELETE ON entries
BEGIN
    DELETE FROM entries_fts WHERE entry_id = OLD.id;
END;

CREATE VIRTUAL TABLE IF NOT EXISTS kanban_tasks_fts USING fts5 (
    task_id UNINDEXED,
    project_id UNINDEXED,
    category_id UNINDEXED,
    title,
    description,
    tokenize = 'porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS trg_kanban_fts_insert
AFTER INSERT ON kanban_tasks
BEGIN
    INSERT INTO kanban_tasks_fts (task_id, project_id, category_id, title, description)
    VALUES (NEW.id, NEW.project_id, COALESCE(NEW.category_id, ''), NEW.title, NEW.description);
END;

CREATE TRIGGER IF NOT EXISTS trg_kanban_fts_update
AFTER UPDATE OF title, description, category_id ON kanban_tasks
BEGIN
    DELETE FROM kanban_tasks_fts WHERE task_id = OLD.id;
    INSERT INTO kanban_tasks_fts (task_id, project_id, category_id, title, description)
    VALUES (NEW.id, NEW.project_id, COALESCE(NEW.category_id, ''), NEW.title, NEW.description);
END;

CREATE TRIGGER IF NOT EXISTS trg_kanban_fts_delete
AFTER DELETE ON kanban_tasks
BEGIN
    DELETE FROM kanban_tasks_fts WHERE task_id = OLD.id;
END;

/* 11. Multi Path Local Backup Targets, Snapshots, and Incremental File Hashes */
CREATE TABLE IF NOT EXISTS backup_targets (
    id TEXT PRIMARY KEY NOT NULL,
    label TEXT NOT NULL CHECK (length(trim(label)) > 0),
    target_path TEXT NOT NULL UNIQUE CHECK (length(trim(target_path)) > 0),
    is_enabled INTEGER NOT NULL DEFAULT 1 CHECK (is_enabled IN (0, 1)),
    interval_minutes INTEGER NOT NULL DEFAULT 30 CHECK (interval_minutes BETWEEN 5 AND 10080),
    max_snapshots INTEGER NOT NULL DEFAULT 20 CHECK (max_snapshots BETWEEN 1 AND 500),
    last_backup_at INTEGER,
    last_verified_at INTEGER,
    last_status TEXT NOT NULL DEFAULT 'idle' CHECK (last_status IN ('idle', 'running', 'verified', 'failed')),
    last_error TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_snapshots (
    id TEXT PRIMARY KEY NOT NULL,
    target_id TEXT NOT NULL REFERENCES backup_targets(id) ON DELETE CASCADE,
    snapshot_folder_name TEXT NOT NULL,
    manifest_blake3_hash TEXT NOT NULL CHECK (length(manifest_blake3_hash) = 64),
    files_copied_count INTEGER NOT NULL DEFAULT 0 CHECK (files_copied_count >= 0),
    files_reused_count INTEGER NOT NULL DEFAULT 0 CHECK (files_reused_count >= 0),
    total_bytes INTEGER NOT NULL DEFAULT 0 CHECK (total_bytes >= 0),
    is_hash_verified INTEGER NOT NULL DEFAULT 0 CHECK (is_hash_verified IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'verified' CHECK (status IN ('running', 'verified', 'failed')),
    error_message TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    verified_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_backup_snapshots_target
    ON backup_snapshots (target_id, created_at DESC);

CREATE TABLE IF NOT EXISTS backup_file_hashes (
    target_id TEXT NOT NULL REFERENCES backup_targets(id) ON DELETE CASCADE,
    relative_vault_path TEXT NOT NULL,
    blake3_hash TEXT NOT NULL CHECK (length(blake3_hash) = 64),
    byte_size INTEGER NOT NULL CHECK (byte_size >= 0),
    last_snapshot_id TEXT NOT NULL REFERENCES backup_snapshots(id) ON DELETE CASCADE,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (target_id, relative_vault_path)
);

/* 12. Appearance Engine: 34 Local Dark & OLED Theme Presets and Live Theme Settings */
CREATE TABLE IF NOT EXISTS theme_presets (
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

CREATE TABLE IF NOT EXISTS theme_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    active_preset_id TEXT NOT NULL DEFAULT 'discord_ash' REFERENCES theme_presets(id),
    use_custom_accent INTEGER NOT NULL DEFAULT 0 CHECK (use_custom_accent IN (0, 1)),
    custom_accent_hex TEXT NOT NULL DEFAULT '#5865F2' CHECK (length(custom_accent_hex) = 7 AND substr(custom_accent_hex, 1, 1) = '#'),
    ui_density TEXT NOT NULL DEFAULT 'normal' CHECK (ui_density IN ('compact', 'normal', 'spacious')),
    sidebar_width_px INTEGER NOT NULL DEFAULT 256 CHECK (sidebar_width_px BETWEEN 190 AND 440),
    corner_style TEXT NOT NULL DEFAULT 'sharp' CHECK (corner_style IN ('sharp', 'soft', 'round')),
    gradient_mode TEXT NOT NULL DEFAULT 'subtle' CHECK (gradient_mode IN ('flat', 'subtle', 'rich')),
    font_size_px INTEGER NOT NULL DEFAULT 15 CHECK (font_size_px BETWEEN 8 AND 72),
    category_color_theme_enabled INTEGER NOT NULL DEFAULT 1 CHECK (category_color_theme_enabled IN (0, 1)),
    server_themes_enabled INTEGER NOT NULL DEFAULT 1 CHECK (server_themes_enabled IN (0, 1)),
    show_channel_entry_counts INTEGER NOT NULL DEFAULT 1 CHECK (show_channel_entry_counts IN (0, 1)),
    language TEXT NOT NULL DEFAULT 'en',
    updated_at INTEGER NOT NULL
);

/* 13. Local Window Capture Protection, App Password Lock, and Ambient Workspace Seed */
CREATE TABLE IF NOT EXISTS security_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    screen_protection_enabled INTEGER NOT NULL DEFAULT 0 CHECK (screen_protection_enabled IN (0, 1)),
    password_lock_enabled INTEGER NOT NULL DEFAULT 0 CHECK (password_lock_enabled IN (0, 1)),
    password_hash TEXT NOT NULL DEFAULT '',
    ambient_seed_enabled INTEGER NOT NULL DEFAULT 0 CHECK (ambient_seed_enabled IN (0, 1)),
    last_ambient_seed_at INTEGER,
    /* Schema v7: switchable protections, all off by default */
    privacy_veil_enabled INTEGER NOT NULL DEFAULT 0 CHECK (privacy_veil_enabled IN (0, 1)),
    auto_lock_minutes INTEGER NOT NULL DEFAULT 0 CHECK (auto_lock_minutes BETWEEN 0 AND 1440),
    lock_on_minimize INTEGER NOT NULL DEFAULT 0 CHECK (lock_on_minimize IN (0, 1)),
    lock_on_session_lock INTEGER NOT NULL DEFAULT 0 CHECK (lock_on_session_lock IN (0, 1)),
    clipboard_clear_seconds INTEGER NOT NULL DEFAULT 0 CHECK (clipboard_clear_seconds BETWEEN 0 AND 3600),
    updated_at INTEGER NOT NULL
);

/* 13b. Schema v7: optional Argon2id passwords for single projects (servers) and channels.
Access locks only: the content itself stays unencrypted in the index and the mirror files.
The hashes are never written to the mirror files; deleting the item removes its lock row. */
CREATE TABLE IF NOT EXISTS project_locks (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    password_hash TEXT NOT NULL CHECK (length(trim(password_hash)) > 0),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS category_locks (
    category_id TEXT PRIMARY KEY NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    password_hash TEXT NOT NULL CHECK (length(trim(password_hash)) > 0),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

/* 14. Projects created by the Ambient Workspace Seed, the only list its cleanup deletes */
CREATE TABLE IF NOT EXISTS ambient_seed_projects (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    seeded_at INTEGER NOT NULL
);

/* 15. Schema v8: floating notes, small always-on-top note windows that belong to no project.
Text, layout and window preferences live here; images are BLAKE3 named files below
<vault>\notes\<id>\images and are mirrored together with note.md and note.json. Ids are simple
UUIDs (32 lowercase hex digits), the repository refuses anything else before it gets here */
CREATE TABLE IF NOT EXISTS float_notes (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 32),
    title TEXT NOT NULL DEFAULT '' CHECK (length(title) <= 200),
    body TEXT NOT NULL DEFAULT '' CHECK (length(body) <= 1000000),
    view_mode TEXT NOT NULL DEFAULT 'workbench' CHECK (length(view_mode) BETWEEN 1 AND 80),
    canvas_json TEXT NOT NULL DEFAULT '{}' CHECK (length(canvas_json) <= 200000),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    is_pinned INTEGER NOT NULL DEFAULT 1 CHECK (is_pinned IN (0, 1)),
    opacity_percent INTEGER NOT NULL DEFAULT 100 CHECK (opacity_percent BETWEEN 20 AND 100),
    window_x INTEGER,
    window_y INTEGER,
    window_width INTEGER CHECK (window_width IS NULL OR window_width BETWEEN 200 AND 10000),
    window_height INTEGER CHECK (window_height IS NULL OR window_height BETWEEN 120 AND 10000),
    is_open INTEGER NOT NULL DEFAULT 0 CHECK (is_open IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_float_notes_updated ON float_notes(updated_at DESC);

CREATE TABLE IF NOT EXISTS float_note_images (
    note_id TEXT NOT NULL REFERENCES float_notes(id) ON DELETE CASCADE,
    id TEXT NOT NULL CHECK (length(id) = 32),
    blake3_hash TEXT NOT NULL CHECK (length(blake3_hash) = 64),
    file_ext TEXT NOT NULL CHECK (file_ext IN ('png', 'jpg', 'gif', 'webp', 'bmp')),
    mime_type TEXT NOT NULL CHECK (mime_type IN ('image/png', 'image/jpeg', 'image/gif', 'image/webp', 'image/bmp')),
    original_name TEXT NOT NULL DEFAULT '' CHECK (length(original_name) <= 255),
    byte_size INTEGER NOT NULL CHECK (byte_size > 0),
    pixel_width INTEGER CHECK (pixel_width IS NULL OR pixel_width > 0),
    pixel_height INTEGER CHECK (pixel_height IS NULL OR pixel_height > 0),
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (note_id, id),
    UNIQUE (note_id, blake3_hash)
);

/* Documents of installed plugin views (for example the Whiteboard), opaque JSON to the app */
CREATE TABLE IF NOT EXISTS float_note_plugin_docs (
    note_id TEXT NOT NULL REFERENCES float_notes(id) ON DELETE CASCADE,
    plugin_id TEXT NOT NULL CHECK (length(plugin_id) BETWEEN 2 AND 40),
    view_id TEXT NOT NULL CHECK (length(view_id) BETWEEN 1 AND 32),
    doc_json TEXT NOT NULL CHECK (length(doc_json) BETWEEN 2 AND 4194304),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (note_id, plugin_id, view_id)
);

/* Seed all 34 Local Dark and OLED Color Presets */
INSERT OR IGNORE INTO theme_presets (
    id, name, sort_order, is_high_contrast,
    bg_rail_hex, bg_sidebar_hex, bg_primary_hex, bg_elevated_hex, bg_input_hex,
    text_primary_hex, text_secondary_hex, text_muted_hex, border_subtle_hex,
    accent_hex, success_hex, warning_hex, danger_hex
) VALUES
    ('discord_ash', 'Charcoal Gold Dark', 1, 0, '#111215', '#17181C', '#1D1F24', '#252830', '#292C35', '#EBEDF2', '#B8BDC7', '#858B98', '#2E323C', '#D8B252', '#4EA373', '#D4A24C', '#D4666B'),
    ('pure_oled_black', 'Pure OLED Black', 2, 0, '#000000', '#050506', '#000000', '#0B0C0E', '#111216', '#E2E5EB', '#B4BAC4', '#7C828D', '#1E2026', '#606DD1', '#4E9F72', '#D4A148', '#D26065'),
    ('hc_gold_black', 'High Contrast Gold on Black', 3, 1, '#000000', '#040402', '#000000', '#0E0C04', '#161307', '#E2CC7D', '#CFC077', '#A9954B', '#A69040', '#D8BF6B', '#58AD7C', '#D69D48', '#D96868'),
    ('hc_ice_black', 'High Contrast Ice on Black', 4, 1, '#000000', '#020507', '#000000', '#081116', '#0D1920', '#DCEEF2', '#98CFD8', '#6AA2AC', '#5C9CA8', '#6AC4D1', '#57AD86', '#D8BE5E', '#D66B7B'),
    ('midnight_slate', 'Midnight Slate', 5, 0, '#0B0F19', '#111827', '#182132', '#1F2A40', '#243049', '#E6ECF4', '#BFCAD8', '#8797AC', '#2D3B55', '#5FAAD0', '#4F9F72', '#CE9F45', '#CF666A'),
    ('nordic_frost', 'Nordic Frost', 6, 0, '#242933', '#2E3440', '#3B4252', '#434C5E', '#4C566A', '#E5E9F0', '#D0D7E2', '#9AA6B8', '#4C566A', '#88B9C9', '#99B886', '#E0C287', '#DF8F95'),
    ('tokyo_storm', 'Tokyo Night Storm', 7, 0, '#16161E', '#1A1B26', '#24283B', '#292E42', '#1F2335', '#C8D0F0', '#A4ACD0', '#7B83A8', '#3B4261', '#799CE0', '#8FB970', '#D6A764', '#D97284'),
    ('gruvbox_hearth', 'Gruvbox Hearth', 8, 0, '#1D2021', '#282828', '#32302F', '#3C3836', '#49433F', '#E2D4AE', '#CBBBA0', '#9E907C', '#504945', '#D9A648', '#A6AF4E', '#DB8746', '#DC7468'),
    ('dracula_vault', 'Dracula Vault', 9, 0, '#191A21', '#21222C', '#282A36', '#323544', '#3A3E50', '#E6E6E0', '#C2C5DA', '#8B93B4', '#44475A', '#A986DE', '#64B882', '#D6C976', '#D87274'),
    ('emerald_canopy', 'Emerald Canopy', 10, 0, '#0C1512', '#111E19', '#172721', '#1E322B', '#243B33', '#DCE7E1', '#ACC4B8', '#7B988A', '#2B453B', '#6DB396', '#5AA37E', '#CFA552', '#CE6B6E'),
    ('crimson_forge', 'Crimson Forge', 11, 0, '#140B0D', '#1D1114', '#26161A', '#311D22', '#3B2329', '#EAE0E2', '#CDB4B9', '#9E7F86', '#4A2B33', '#DF8393', '#54A176', '#D49B4A', '#D46A6E'),
    ('amber_terminal', 'Amber Terminal', 12, 0, '#0F0C07', '#17130B', '#1F190F', '#282114', '#312819', '#EAE0C8', '#CEBC94', '#9E8B64', '#423520', '#CF9544', '#549C76', '#D9A74E', '#D16969'),
    ('cobalt_command', 'Cobalt Command', 13, 0, '#0A111D', '#101B2E', '#16243B', '#1E2F4C', '#243859', '#E1E9F4', '#B4C6DF', '#839BBA', '#2D446B', '#72A2E0', '#54A077', '#D29A45', '#D26B6F'),
    ('violet_nebula', 'Violet Nebula', 14, 0, '#120D1C', '#1A1328', '#221934', '#2C2142', '#35284E', '#E6E2F0', '#C3B9DA', '#9285AF', '#423261', '#A68CD9', '#58A37F', '#D2A34E', '#D46E73'),
    ('graphite_mono', 'Graphite Monochrome', 15, 0, '#121213', '#19191B', '#212124', '#29292D', '#313136', '#E3E4E8', '#B9BBC2', '#878A93', '#3A3B42', '#C6C8CE', '#5CA479', '#CFB054', '#D16C6F'),
    ('copper_espresso', 'Copper Espresso', 16, 0, '#14100E', '#1D1714', '#261E1A', '#302621', '#392E28', '#EAE2DA', '#CBB9AC', '#9A8476', '#473931', '#D4926B', '#5CA278', '#D2A352', '#D46F71'),
    ('oceanic_trench', 'Oceanic Trench', 17, 0, '#081318', '#0E1D24', '#142730', '#1B333E', '#213D4A', '#DCEAEF', '#A6C8D2', '#7398A4', '#284958', '#68B7C7', '#54A07B', '#D29D48', '#D16A6E'),
    ('oled_warm_amber', 'OLED Warm Amber', 18, 0, '#000000', '#050403', '#000000', '#0D0B08', '#14110C', '#E3DDD2', '#B8AFA1', '#827A6E', '#221E18', '#C9934B', '#589C74', '#D4A152', '#CC6462'),
    ('oled_muted_sage', 'OLED Muted Sage', 19, 0, '#000000', '#040605', '#000000', '#090E0C', '#101714', '#DCE4DF', '#A8B8AF', '#74857C', '#1C2621', '#70B293', '#5CA37D', '#CEA052', '#C96668'),
    ('oled_soft_slate', 'OLED Soft Slate', 20, 0, '#010203', '#05070A', '#040507', '#0C0F14', '#12161D', '#DDE2EA', '#ABB4C2', '#788291', '#1E242E', '#7FA1C8', '#549B74', '#CFA050', '#C96569'),
    ('oled_indigo_night', 'OLED Indigo Night', 21, 0, '#000000', '#040508', '#000000', '#0A0B12', '#10121C', '#DFE2EC', '#B0B6C9', '#7B8298', '#1E2130', '#636EC0', '#559D77', '#D0A254', '#CC666B'),
    ('oled_terracotta', 'OLED Terracotta', 22, 0, '#010101', '#060504', '#050404', '#100C0A', '#17120F', '#E5DDD6', '#BCADA3', '#86786F', '#261E1A', '#CF8D74', '#589C74', '#D19D52', '#C86360'),
    ('oled_graphite', 'OLED Quiet Graphite', 23, 0, '#000000', '#050506', '#000000', '#0C0D0F', '#131417', '#DFDFE4', '#B2B3BA', '#7E8088', '#202226', '#9CA3AF', '#579E75', '#CCA052', '#C86668'),
    ('oled_deep_ocean', 'OLED Deep Ocean', 24, 0, '#010304', '#04080A', '#030608', '#0A1115', '#10191F', '#D9E4E8', '#A3B8C0', '#6E858E', '#1B282F', '#6AB0BC', '#529C76', '#CFA052', '#C96568'),
    ('oled_lavender_mist', 'OLED Lavender Mist', 25, 0, '#020103', '#060509', '#050407', '#0D0B13', '#14111D', '#E2DFEB', '#B5AFC6', '#827B96', '#221E2E', '#A390CC', '#579E79', '#CFA356', '#CA686E'),
    ('oled_sepia_ink', 'OLED Sepia Ink', 26, 0, '#020201', '#070605', '#060504', '#100E0B', '#181510', '#E4DDD0', '#B9B0A0', '#857C6D', '#25211A', '#B59461', '#5D9B72', '#CCA054', '#C66660'),
    ('oled_nordic_night', 'OLED Nordic Night', 27, 0, '#010203', '#05080B', '#040608', '#0B0F14', '#11171F', '#DDE3EA', '#AAB5C2', '#768290', '#1D252E', '#76A3B4', '#6E9F7C', '#CFA85C', '#C4686E'),
    ('warm_charcoal', 'Warm Charcoal', 28, 0, '#131211', '#181715', '#1C1B1A', '#242220', '#2B2926', '#E3DFD8', '#B8B1A7', '#868076', '#33302C', '#C7A163', '#5E9F74', '#CFA052', '#CE6E6C'),
    ('soft_moss_dark', 'Soft Moss Dark', 29, 0, '#101412', '#141A17', '#181E1B', '#202824', '#27302B', '#DCE4DF', '#AAB8AF', '#78877E', '#2D3832', '#77AE8D', '#5CA178', '#CCA154', '#CC6E6E'),
    ('deep_plum_dusk', 'Deep Plum Dusk', 30, 0, '#120F17', '#17131D', '#1B1722', '#241F2E', '#2B2537', '#E3DFEA', '#B6AFC4', '#847D94', '#332C40', '#AB8CC6', '#5D9E7A', '#CFA258', '#CE6F75'),
    ('slate_teal_dark', 'Slate Teal', 31, 0, '#0E1518', '#121B1E', '#162024', '#1E2B30', '#243339', '#DCE6EA', '#A7B8BF', '#758890', '#2B3A40', '#6EB1BD', '#569D78', '#CEA054', '#CE6E70'),
    ('mocha_paper_dark', 'Mocha Paper Dark', 32, 0, '#161210', '#1C1714', '#211C19', '#2A2420', '#322B26', '#E6DDD4', '#BDB0A4', '#8A7E73', '#3A322C', '#C59161', '#5E9E75', '#CFA052', '#CE6E6A'),
    ('ironwood_dark', 'Ironwood Dark', 33, 0, '#111317', '#16181D', '#1A1C21', '#23262D', '#2A2D35', '#DFE2E8', '#B0B6C2', '#7E8592', '#31353F', '#8BA2C2', '#599E76', '#CFA154', '#CE6E70'),
    ('rainy_harbor_dark', 'Rainy Harbor Dark', 34, 0, '#12151B', '#161B22', '#1B2028', '#232A34', '#2A323E', '#DEE4EC', '#ADB7C5', '#7B8797', '#303946', '#7DA6C0', '#589D78', '#CEA156', '#CE6F73');

/* Seed Singleton Theme Settings and Security Settings */
INSERT OR IGNORE INTO theme_settings (
    id, active_preset_id, use_custom_accent, custom_accent_hex,
    ui_density, sidebar_width_px, corner_style, gradient_mode, font_size_px,
    category_color_theme_enabled, server_themes_enabled, show_channel_entry_counts,
    language, updated_at
) VALUES (
    1, 'discord_ash', 0, '#E5B842',
    'normal', 256, 'sharp', 'subtle', 15,
    1, 1, 1,
    'en', 0
);

INSERT OR IGNORE INTO security_settings (
    id, screen_protection_enabled, password_lock_enabled, password_hash,
    ambient_seed_enabled, last_ambient_seed_at, updated_at
) VALUES (
    1, 0, 0, '', 0, NULL, 0
);

/* Seed Default Optional Global Contexts and Entry Types */
INSERT OR IGNORE INTO contexts (id, project_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at) VALUES
    ('ctx_architecture', NULL, 'Architecture', '@', 'indigo', '#5865F2', 1, 0, 0),
    ('ctx_research', NULL, 'Research', '?', 'cyan', '#06B6D4', 2, 0, 0),
    ('ctx_operations', NULL, 'Operations', '!', 'amber', '#F59E0B', 3, 0, 0),
    ('ctx_release', NULL, 'Release', '^', 'emerald', '#4A9E73', 4, 0, 0);

INSERT OR IGNORE INTO entry_types (id, project_id, name, symbol, color_preset, color_hex, sort_order, created_at, updated_at) VALUES
    ('type_note', NULL, 'Note', '#', 'slate', '#94A3B8', 1, 0, 0),
    ('type_decision', NULL, 'Decision', '*', 'emerald', '#4A9E73', 2, 0, 0),
    ('type_blocker', NULL, 'Blocker', '!', 'crimson', '#F23F43', 3, 0, 0),
    ('type_idea', NULL, 'Idea', '+', 'violet', '#8B5CF6', 4, 0, 0);

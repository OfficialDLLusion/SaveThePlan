// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Optional per project (server) and per channel passwords (schema v7). The rows only hold
//! salted Argon2id PHC strings; nothing here is mirrored into the vault files. These are access
//! locks inside SaveThePlan: the content itself stays unencrypted in the index and the mirror.

use crate::domain::models::ContentLockKind;
use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;

/// Every project and channel that currently has a password.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LockedIds {
    pub projects: HashSet<String>,
    pub categories: HashSet<String>,
}

/// An item a command reads or changes, resolved to the project and channel it belongs to.
#[derive(Debug, Clone, Copy)]
pub enum ContentRef<'a> {
    Project(&'a str),
    Category(&'a str),
    Entry(&'a str),
    KanbanTask(&'a str),
    KanbanColumn(&'a str),
    CategoryGroup(&'a str),
    Context(&'a str),
    EntryType(&'a str),
}

/// The project and (for channel content) the channel an item belongs to. `None` when the item
/// does not exist or is global (a metadata row without project and channel): the command then
/// reports its usual not-found error, or the global row needs no password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentScope {
    pub project_id: String,
    pub category_id: Option<String>,
}

fn table_and_key(kind: ContentLockKind) -> (&'static str, &'static str) {
    match kind {
        ContentLockKind::Project => ("project_locks", "project_id"),
        ContentLockKind::Category => ("category_locks", "category_id"),
    }
}

pub fn list_locked_ids(conn: &Connection) -> Result<LockedIds, AppError> {
    let mut locked = LockedIds::default();
    {
        let mut stmt = conn.prepare("SELECT project_id FROM project_locks")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for row in rows {
            locked.projects.insert(row?);
        }
    }
    {
        let mut stmt = conn.prepare("SELECT category_id FROM category_locks")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for row in rows {
            locked.categories.insert(row?);
        }
    }
    Ok(locked)
}

pub fn get_lock_hash(
    conn: &Connection,
    kind: ContentLockKind,
    target_id: &str,
) -> Result<Option<String>, AppError> {
    let (table, key) = table_and_key(kind);
    /* Table and column names are fixed literals above; the id is always bound */
    let sql = format!("SELECT password_hash FROM {table} WHERE {key} = ?1");
    conn.query_row(&sql, params![target_id], |r| r.get::<_, String>(0))
        .optional()
        .map_err(AppError::from)
}

fn ensure_target_exists(
    conn: &Connection,
    kind: ContentLockKind,
    target_id: &str,
) -> Result<(), AppError> {
    let (sql, label) = match kind {
        ContentLockKind::Project => ("SELECT COUNT(*) FROM projects WHERE id = ?1", "Project"),
        ContentLockKind::Category => ("SELECT COUNT(*) FROM categories WHERE id = ?1", "Channel"),
    };
    let count: i64 = conn.query_row(sql, params![target_id], |r| r.get(0))?;
    if count == 0 {
        return Err(AppError::Validation(format!("{label} not found")));
    }
    Ok(())
}

/// Creates or replaces the password of one project or channel.
pub fn set_lock_hash(
    conn: &Connection,
    kind: ContentLockKind,
    target_id: &str,
    phc_hash: &str,
) -> Result<(), AppError> {
    ensure_target_exists(conn, kind, target_id)?;
    let (table, key) = table_and_key(kind);
    let now_ms = Utc::now().timestamp_millis();
    let sql = format!(
        "INSERT INTO {table} ({key}, password_hash, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?3)
         ON CONFLICT({key}) DO UPDATE SET password_hash = excluded.password_hash,
                                          updated_at = excluded.updated_at"
    );
    conn.execute(&sql, params![target_id, phc_hash, now_ms])?;
    Ok(())
}

pub fn clear_lock(
    conn: &Connection,
    kind: ContentLockKind,
    target_id: &str,
) -> Result<(), AppError> {
    let (table, key) = table_and_key(kind);
    let sql = format!("DELETE FROM {table} WHERE {key} = ?1");
    conn.execute(&sql, params![target_id])?;
    Ok(())
}

/// Resolves an item to its project and channel with one parameterized lookup.
pub fn resolve_scope(
    conn: &Connection,
    item: ContentRef<'_>,
) -> Result<Option<ContentScope>, AppError> {
    let project_only = |sql: &str, id: &str| -> Result<Option<ContentScope>, AppError> {
        Ok(conn
            .query_row(sql, params![id], |r| r.get::<_, String>(0))
            .optional()?
            .map(|project_id| ContentScope {
                project_id,
                category_id: None,
            }))
    };
    match item {
        ContentRef::Project(id) => project_only("SELECT id FROM projects WHERE id = ?1", id),
        /* A task tied to a channel is channel content: promoted tasks carry the entry text */
        ContentRef::KanbanTask(id) => Ok(conn
            .query_row(
                "SELECT project_id, category_id FROM kanban_tasks WHERE id = ?1",
                params![id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()?
            .map(|(project_id, category_id)| ContentScope {
                project_id,
                category_id,
            })),
        ContentRef::KanbanColumn(id) => {
            project_only("SELECT project_id FROM kanban_columns WHERE id = ?1", id)
        }
        ContentRef::CategoryGroup(id) => {
            project_only("SELECT project_id FROM category_groups WHERE id = ?1", id)
        }
        ContentRef::Category(id) => Ok(conn
            .query_row(
                "SELECT project_id FROM categories WHERE id = ?1",
                params![id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(|project_id| ContentScope {
                project_id,
                category_id: Some(id.to_string()),
            })),
        ContentRef::Entry(id) => Ok(conn
            .query_row(
                "SELECT project_id, category_id FROM entries WHERE id = ?1",
                params![id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?
            .map(|(project_id, category_id)| ContentScope {
                project_id,
                category_id: Some(category_id),
            })),
        ContentRef::Context(id) => resolve_metadata_scope(conn, "contexts", id),
        ContentRef::EntryType(id) => resolve_metadata_scope(conn, "entry_types", id),
    }
}

fn resolve_metadata_scope(
    conn: &Connection,
    table: &'static str,
    id: &str,
) -> Result<Option<ContentScope>, AppError> {
    let sql = format!(
        "SELECT COALESCE(m.project_id, c.project_id), m.category_id
         FROM {table} m LEFT JOIN categories c ON c.id = m.category_id
         WHERE m.id = ?1"
    );
    let row: Option<(Option<String>, Option<String>)> = conn
        .query_row(&sql, params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    Ok(match row {
        Some((Some(project_id), category_id)) => Some(ContentScope {
            project_id,
            category_id,
        }),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::open_memory_database;

    fn seed(conn: &Connection) {
        conn.execute_batch(
            "INSERT INTO projects (id, name, slug, initials, vault_folder_path, created_at, updated_at)
             VALUES ('p1', 'Alpha', 'alpha', 'AL', 'X:\\v\\projects\\alpha', 1, 1);
             INSERT INTO categories (id, project_id, name, name_normalized, slug, vault_folder_path, created_at, updated_at)
             VALUES ('c1', 'p1', 'General', 'general', 'general', 'X:\\v\\projects\\alpha\\categories\\general', 1, 1);",
        )
        .unwrap();
    }

    #[test]
    fn stores_replaces_resolves_and_cascades_locks() {
        let conn = open_memory_database().unwrap();
        seed(&conn);

        assert!(list_locked_ids(&conn).unwrap().projects.is_empty());
        set_lock_hash(&conn, ContentLockKind::Category, "c1", "$argon2id$one").unwrap();
        set_lock_hash(&conn, ContentLockKind::Category, "c1", "$argon2id$two").unwrap();
        set_lock_hash(&conn, ContentLockKind::Project, "p1", "$argon2id$p").unwrap();
        assert_eq!(
            get_lock_hash(&conn, ContentLockKind::Category, "c1")
                .unwrap()
                .as_deref(),
            Some("$argon2id$two")
        );
        assert!(set_lock_hash(&conn, ContentLockKind::Project, "nope", "$x").is_err());

        let scope = resolve_scope(&conn, ContentRef::Category("c1"))
            .unwrap()
            .unwrap();
        assert_eq!(scope.project_id, "p1");
        assert_eq!(scope.category_id.as_deref(), Some("c1"));
        assert!(resolve_scope(&conn, ContentRef::Entry("missing"))
            .unwrap()
            .is_none());

        conn.execute("DELETE FROM categories WHERE id = 'c1'", [])
            .unwrap();
        let locked = list_locked_ids(&conn).unwrap();
        assert!(locked.categories.is_empty());
        assert!(locked.projects.contains("p1"));

        clear_lock(&conn, ContentLockKind::Project, "p1").unwrap();
        assert!(list_locked_ids(&conn).unwrap().projects.is_empty());
    }
}

// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! SQLite repository for double bracket Category Backlinks and hashtag Topics.

use crate::domain::message_parser::ParsedEntryMetadata;
use crate::domain::models::{Backlink, Topic};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use uuid::Uuid;

pub fn sync_entry_links_and_topics_in_tx(
    tx: &Transaction<'_>,
    project_id: &str,
    entry_id: &str,
    source_category_id: &str,
    parsed: &ParsedEntryMetadata,
    now_ms: i64,
) -> Result<(), AppError> {
    tx.execute(
        "DELETE FROM backlinks WHERE source_entry_id = ?1",
        params![entry_id],
    )?;
    tx.execute(
        "DELETE FROM entry_topics WHERE entry_id = ?1",
        params![entry_id],
    )?;

    for link in &parsed.backlinks {
        let resolved_target_id: Option<String> = tx
            .query_row(
                "SELECT id FROM categories WHERE project_id = ?1 AND name_normalized = ?2",
                params![project_id, link.target_normalized],
                |r| r.get(0),
            )
            .optional()?;

        let resolved_display_name: String = if let Some(ref cat_id) = resolved_target_id {
            tx.query_row(
                "SELECT name FROM categories WHERE id = ?1",
                params![cat_id],
                |r| r.get(0),
            )?
        } else {
            link.target_name.clone()
        };

        let backlink_id = format!("bl_{}", Uuid::new_v4().simple());
        tx.execute(
            "INSERT INTO backlinks (
                id, project_id, source_entry_id, source_category_id,
                target_category_id, target_category_name, target_name_normalized, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                backlink_id,
                project_id,
                entry_id,
                source_category_id,
                resolved_target_id,
                resolved_display_name,
                link.target_normalized,
                now_ms,
            ],
        )?;
    }

    for topic in &parsed.topics {
        let existing_topic_id: Option<String> = tx
            .query_row(
                "SELECT id FROM topics WHERE project_id = ?1 AND tag_normalized = ?2",
                params![project_id, topic.tag_normalized],
                |r| r.get(0),
            )
            .optional()?;

        let topic_id = match existing_topic_id {
            Some(id) => id,
            None => {
                let new_id = format!("top_{}", Uuid::new_v4().simple());
                tx.execute(
                    "INSERT INTO topics (id, project_id, tag_normalized, display_tag, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        new_id,
                        project_id,
                        topic.tag_normalized,
                        topic.display_tag,
                        now_ms,
                    ],
                )?;
                new_id
            }
        };

        tx.execute(
            "INSERT OR IGNORE INTO entry_topics (entry_id, topic_id) VALUES (?1, ?2)",
            params![entry_id, topic_id],
        )?;
    }

    prune_orphaned_project_topics_in_tx(tx, project_id)?;
    Ok(())
}

pub fn prune_orphaned_project_topics_in_tx(
    tx: &Transaction<'_>,
    project_id: &str,
) -> Result<(), AppError> {
    tx.execute(
        "DELETE FROM topics
         WHERE project_id = ?1
           AND NOT EXISTS (
               SELECT 1 FROM entry_topics et WHERE et.topic_id = topics.id
           )",
        params![project_id],
    )?;
    Ok(())
}

pub fn list_incoming_backlinks_for_category(
    conn: &Connection,
    target_category_id: &str,
) -> Result<Vec<Backlink>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT b.id, b.project_id, b.source_entry_id, b.source_category_id,
                sc.name, e.body_markdown, b.target_category_id,
                b.target_category_name, b.target_name_normalized, b.created_at
         FROM backlinks b
         INNER JOIN entries e ON e.id = b.source_entry_id
         INNER JOIN categories sc ON sc.id = b.source_category_id
         WHERE b.target_category_id = ?1
         ORDER BY b.created_at DESC",
    )?;

    let rows = stmt.query_map(params![target_category_id], |row| {
        let full_body: String = row.get(5)?;
        let excerpt = build_clean_excerpt(&full_body, 160);
        Ok(Backlink {
            id: row.get(0)?,
            project_id: row.get(1)?,
            source_entry_id: row.get(2)?,
            source_category_id: row.get(3)?,
            source_category_name: Some(row.get(4)?),
            source_entry_excerpt: Some(excerpt),
            target_category_id: row.get(6)?,
            target_category_name: row.get(7)?,
            target_name_normalized: row.get(8)?,
            created_at: row.get(9)?,
        })
    })?;

    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn list_outgoing_link_names_for_entry(
    conn: &Connection,
    entry_id: &str,
) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT target_category_name
         FROM backlinks
         WHERE source_entry_id = ?1
         ORDER BY created_at ASC, rowid ASC",
    )?;
    let rows = stmt.query_map(params![entry_id], |r| r.get(0))?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn list_topic_tags_for_entry(
    conn: &Connection,
    entry_id: &str,
) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT t.display_tag
         FROM topics t
         INNER JOIN entry_topics et ON et.topic_id = t.id
         WHERE et.entry_id = ?1
         ORDER BY lower(t.display_tag) ASC",
    )?;
    let rows = stmt.query_map(params![entry_id], |r| r.get(0))?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn list_topics_for_project(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<Topic>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.project_id, t.tag_normalized, t.display_tag,
                COUNT(et.entry_id) AS entry_count, t.created_at
         FROM topics t
         LEFT JOIN entry_topics et ON et.topic_id = t.id
         WHERE t.project_id = ?1
         GROUP BY t.id
         HAVING COUNT(et.entry_id) > 0
         ORDER BY entry_count DESC, lower(t.display_tag) ASC",
    )?;

    let rows = stmt.query_map(params![project_id], |row| {
        Ok(Topic {
            id: row.get(0)?,
            project_id: row.get(1)?,
            tag_normalized: row.get(2)?,
            display_tag: row.get(3)?,
            entry_count: row.get(4)?,
            created_at: row.get(5)?,
        })
    })?;

    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn list_entry_ids_by_topic(
    conn: &Connection,
    project_id: &str,
    tag_normalized: &str,
) -> Result<Vec<String>, AppError> {
    let normalized = tag_normalized.trim().trim_start_matches('#').to_lowercase();
    let mut stmt = conn.prepare(
        "SELECT e.id
         FROM entries e
         INNER JOIN entry_topics et ON et.entry_id = e.id
         INNER JOIN topics t ON t.id = et.topic_id
         WHERE t.project_id = ?1 AND t.tag_normalized = ?2
         ORDER BY e.created_at DESC",
    )?;

    let rows = stmt.query_map(params![project_id, normalized], |r| r.get(0))?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

fn build_clean_excerpt(markdown: &str, max_chars: usize) -> String {
    let single_line: String = markdown.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.chars().count() <= max_chars {
        single_line
    } else {
        let truncated: String = single_line.chars().take(max_chars).collect();
        format!("{truncated}...")
    }
}

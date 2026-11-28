//! Named playhead positions per video (`video_bookmarks`, v28). Never written
//! to the video file or its sidecar.

use anyhow::{Context, Result};
use rusqlite::{params, Row};
use serde::{Deserialize, Serialize};

use super::Catalog;
use crate::text::clean_text;
use crate::{now_ms, MediaId};

/// Longest bookmark name kept, in characters.
const MAX_NAME_CHARS: usize = 200;

/// The query behind [`Catalog::bookmarks_for`]; the unique index serves it.
const BOOKMARKS_SQL: &str = "SELECT id, media_id, position_ms, name, created_epoch_ms \
     FROM video_bookmarks WHERE media_id = ?1 ORDER BY position_ms ASC";

/// One bookmark. `name` is `None` when the user gave none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: i64,
    pub media_id: MediaId,
    pub position_ms: i64,
    pub name: Option<String>,
    pub created_epoch_ms: i64,
}

fn from_row(row: &Row) -> rusqlite::Result<Bookmark> {
    Ok(Bookmark {
        id: row.get(0)?,
        media_id: MediaId(row.get::<_, i64>(1)? as u64),
        position_ms: row.get(2)?,
        name: row.get(3)?,
        created_epoch_ms: row.get(4)?,
    })
}

impl Catalog {
    /// The bookmarks of `id`, earliest position first.
    pub fn bookmarks_for(&self, id: MediaId) -> Result<Vec<Bookmark>> {
        let conn = self.conn.read();
        let mut stmt = conn.prepare_cached(BOOKMARKS_SQL)?;
        let rows = stmt.query_map([id.0 as i64], from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds an unnamed bookmark; `Ok(None)` when `id` already has one at
    /// `position_ms`. Fails for an unknown media id.
    pub fn add_bookmark(&self, id: MediaId, position_ms: i64) -> Result<Option<Bookmark>> {
        let conn = self.conn.lock();
        let created = now_ms();
        let added = conn
            .execute(
                "INSERT OR IGNORE INTO video_bookmarks (media_id, position_ms, created_epoch_ms) \
                 VALUES (?1, ?2, ?3);",
                params![id.0 as i64, position_ms, created],
            )
            .context("could not add the bookmark")?;
        if added == 0 {
            return Ok(None);
        }
        Ok(Some(Bookmark {
            id: conn.last_insert_rowid(),
            media_id: id,
            position_ms,
            name: None,
            created_epoch_ms: created,
        }))
    }

    /// Sets the name of bookmark `id`; blank clears it.
    pub fn rename_bookmark(&self, id: i64, name: &str) -> Result<()> {
        let name = clean_text(name, MAX_NAME_CHARS);
        let name = (!name.is_empty()).then_some(name);
        self.conn
            .lock()
            .execute(
                "UPDATE video_bookmarks SET name = ?1 WHERE id = ?2;",
                params![name, id],
            )
            .context("could not rename the bookmark")?;
        Ok(())
    }

    /// Deletes bookmark `id`.
    pub fn delete_bookmark(&self, id: i64) -> Result<()> {
        self.conn
            .lock()
            .execute("DELETE FROM video_bookmarks WHERE id = ?1;", [id])
            .context("could not delete the bookmark")?;
        Ok(())
    }

    /// Re-inserts `b` exactly as it was, id and created time included (undo
    /// of a delete). A row already at its id or position is left alone.
    pub fn restore_bookmark(&self, b: &Bookmark) -> Result<()> {
        self.conn
            .lock()
            .execute(
                "INSERT OR IGNORE INTO video_bookmarks \
                 (id, media_id, position_ms, name, created_epoch_ms) VALUES (?1, ?2, ?3, ?4, ?5);",
                params![
                    b.id,
                    b.media_id.0 as i64,
                    b.position_ms,
                    b.name,
                    b.created_epoch_ms
                ],
            )
            .context("could not restore the bookmark")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::tests_support::video_item as item;
    use crate::{DeletionTarget, SCHEMA_VERSION};

    fn plain(catalog: &Catalog, path: &str) -> MediaId {
        catalog.insert_or_update_batch(&[item(path)]).unwrap()[0].id
    }

    fn rows(catalog: &Catalog) -> i64 {
        catalog
            .conn
            .lock()
            .query_row("SELECT COUNT(*) FROM video_bookmarks", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn crud_ascending_and_duplicate() {
        let c = Catalog::open_in_memory().unwrap();
        let a = plain(&c, "/lib/a.mp4");
        let late = c.add_bookmark(a, 9_000).unwrap().unwrap();
        let early = c.add_bookmark(a, 1_000).unwrap().unwrap();
        assert!(
            c.add_bookmark(a, 1_000).unwrap().is_none(),
            "same millisecond is a duplicate"
        );
        assert_eq!(rows(&c), 2, "a duplicate leaves one row");
        let list = c.bookmarks_for(a).unwrap();
        assert_eq!(list, vec![early.clone(), late.clone()], "ascending order");

        c.rename_bookmark(early.id, "  Intro\n  ").unwrap();
        assert_eq!(
            c.bookmarks_for(a).unwrap()[0].name.as_deref(),
            Some("Intro")
        );
        c.rename_bookmark(early.id, &"x".repeat(300)).unwrap();
        assert_eq!(
            c.bookmarks_for(a).unwrap()[0]
                .name
                .as_deref()
                .unwrap()
                .chars()
                .count(),
            200
        );
        c.rename_bookmark(early.id, "   ").unwrap();
        assert_eq!(c.bookmarks_for(a).unwrap()[0].name, None, "blank clears");

        c.delete_bookmark(late.id).unwrap();
        assert_eq!(c.bookmarks_for(a).unwrap().len(), 1);
    }

    #[test]
    fn unknown_media_fails_without_a_row() {
        let c = Catalog::open_in_memory().unwrap();
        assert!(c.add_bookmark(MediaId(9_999), 5).is_err());
        assert_eq!(rows(&c), 0, "no partial row");
    }

    #[test]
    fn restore_brings_back_the_exact_row() {
        let c = Catalog::open_in_memory().unwrap();
        let a = plain(&c, "/lib/a.mp4");
        let b = c.add_bookmark(a, 2_000).unwrap().unwrap();
        c.rename_bookmark(b.id, "Scene").unwrap();
        let named = c.bookmarks_for(a).unwrap().remove(0);
        c.delete_bookmark(b.id).unwrap();
        c.restore_bookmark(&named).unwrap();
        assert_eq!(c.bookmarks_for(a).unwrap(), vec![named]);
    }

    #[test]
    fn trash_keeps_and_permanent_delete_cascades() {
        let c = Catalog::open_in_memory().unwrap();
        let a = plain(&c, "/lib/a.mp4");
        c.add_bookmark(a, 1).unwrap();
        c.set_trashed(a, true).unwrap();
        assert_eq!(rows(&c), 1, "Trash keeps bookmarks");
        c.set_trashed(a, false).unwrap();
        assert_eq!(
            c.bookmarks_for(a).unwrap().len(),
            1,
            "restore brings them back"
        );

        // Missing file: delete_from_disk of a nonexistent path is the same
        // path other trash tests use via a real temp file.
        let dir = std::env::temp_dir().join(format!("lumina_bm_del_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("b.mp4");
        std::fs::write(&file, b"x").unwrap();
        let b = plain(&c, file.to_str().unwrap());
        c.add_bookmark(b, 7).unwrap();
        c.permanently_delete_items(&[b], DeletionTarget::PermanentDisk)
            .unwrap();
        assert_eq!(rows(&c), 1, "only the deleted item's bookmarks go");
        assert!(c.bookmarks_for(b).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn migration_from_v27_is_idempotent() {
        let dir = std::env::temp_dir().join(format!(
            "lumina_bm_migration_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("catalog.db");
        {
            let c = Catalog::open(&db).unwrap();
            c.conn
                .lock()
                .execute_batch("DROP TABLE video_bookmarks; PRAGMA user_version = 27;")
                .unwrap();
        }
        for _ in 0..2 {
            let c = Catalog::open(&db).unwrap();
            assert_eq!(c.schema_version().unwrap(), SCHEMA_VERSION);
            let a = plain(&c, "/lib/a.mp4");
            c.add_bookmark(a, 10).unwrap();
            assert_eq!(c.bookmarks_for(a).unwrap().len(), 1);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn fold_into_keeps_the_folded_rows_bookmarks() {
        let c = Catalog::open_in_memory().unwrap();
        let keep = plain(&c, "/lib/new.mp4");
        let other = plain(&c, "/lib/old.mp4");
        c.add_bookmark(keep, 1_000).unwrap();
        c.add_bookmark(other, 1_000).unwrap();
        c.add_bookmark(other, 2_000).unwrap();
        c.fold_into(keep, other).unwrap();
        let positions: Vec<i64> = c
            .bookmarks_for(keep)
            .unwrap()
            .iter()
            .map(|b| b.position_ms)
            .collect();
        assert_eq!(positions, vec![1_000, 2_000]);
        assert_eq!(rows(&c), 2);
    }

    #[test]
    fn bookmarks_for_uses_the_unique_index() {
        let c = Catalog::open_in_memory().unwrap();
        let plan = c
            .explain_query_plan(&BOOKMARKS_SQL.replace("?1", "1"))
            .unwrap();
        assert!(
            plan.iter()
                .any(|s| s.contains("idx_video_bookmarks_media_pos")),
            "bookmarks_for must seek the media/position index: {plan:?}"
        );
    }
}

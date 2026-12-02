//! Custom poster frame timestamps per video (`video_posters`, v29). Never
//! written to the video file or its sidecar.

use anyhow::{bail, Context, Result};
use rusqlite::{params, OptionalExtension};

use super::Catalog;
use crate::{now_ms, MediaId};

impl Catalog {
    /// Returns the custom poster timestamp in milliseconds for `id`, or `None`
    /// when the video uses its default thumbnail frame.
    pub fn video_poster_ms(&self, id: MediaId) -> Result<Option<i64>> {
        let conn = self.conn.read();
        let mut stmt =
            conn.prepare_cached("SELECT position_ms FROM video_posters WHERE media_id = ?1;")?;
        stmt.query_row([id.0 as i64], |row| row.get(0))
            .optional()
            .context("could not read the video poster timestamp")
    }

    /// Sets the custom poster timestamp in milliseconds for `id`, returning the
    /// previous custom timestamp (if any) for undo.
    pub fn set_video_poster(&self, id: MediaId, position_ms: i64) -> Result<Option<i64>> {
        if position_ms < 0 {
            bail!("video poster timestamp must be non-negative, got {position_ms}");
        }
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let previous: Option<i64> = tx
            .prepare_cached("SELECT position_ms FROM video_posters WHERE media_id = ?1;")?
            .query_row([id.0 as i64], |row| row.get(0))
            .optional()?;
        tx.execute(
            "INSERT INTO video_posters (media_id, position_ms, updated_epoch_ms)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(media_id) DO UPDATE SET
                 position_ms = excluded.position_ms,
                 updated_epoch_ms = excluded.updated_epoch_ms;",
            params![id.0 as i64, position_ms, now_ms()],
        )
        .context("could not save the video thumbnail timestamp")?;
        tx.commit()?;
        Ok(previous)
    }

    /// Clears the custom poster timestamp for `id`, returning the previous
    /// timestamp (if one was set).
    pub fn clear_video_poster(&self, id: MediaId) -> Result<Option<i64>> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let previous: Option<i64> = tx
            .prepare_cached("SELECT position_ms FROM video_posters WHERE media_id = ?1;")?
            .query_row([id.0 as i64], |row| row.get(0))
            .optional()?;
        if previous.is_some() {
            tx.execute(
                "DELETE FROM video_posters WHERE media_id = ?1;",
                [id.0 as i64],
            )
            .context("could not reset the video thumbnail")?;
        }
        tx.commit()?;
        Ok(previous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::tests_support::video_item as item;
    use crate::{DeletionTarget, SCHEMA_VERSION};

    fn add_video(catalog: &Catalog, path: &str) -> MediaId {
        catalog.insert_or_update_batch(&[item(path)]).unwrap()[0].id
    }

    #[test]
    fn set_overwrite_clear_and_cascade() {
        let catalog = Catalog::open_in_memory().unwrap();
        let id = add_video(&catalog, "/tmp/clip.mp4");
        assert_eq!(catalog.video_poster_ms(id).unwrap(), None);

        assert_eq!(catalog.set_video_poster(id, 4_500).unwrap(), None);
        assert_eq!(catalog.video_poster_ms(id).unwrap(), Some(4_500));

        assert_eq!(catalog.set_video_poster(id, 9_000).unwrap(), Some(4_500));
        assert_eq!(catalog.video_poster_ms(id).unwrap(), Some(9_000));

        assert_eq!(catalog.clear_video_poster(id).unwrap(), Some(9_000));
        assert_eq!(catalog.video_poster_ms(id).unwrap(), None);
        assert_eq!(catalog.clear_video_poster(id).unwrap(), None);

        // Unknown media id and negative timestamps are rejected.
        assert!(catalog.set_video_poster(MediaId(9_999), 1_000).is_err());
        assert!(catalog.set_video_poster(id, -1).is_err());

        // Permanent delete cascades to video_posters.
        catalog.set_video_poster(id, 2_000).unwrap();
        catalog
            .permanently_delete_items(&[id], DeletionTarget::CatalogOnly)
            .unwrap();
        let remaining: i64 = catalog
            .conn
            .read()
            .query_row("SELECT COUNT(*) FROM video_posters", [], |r| r.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
    }

    #[test]
    fn migration_creates_video_posters_idempotently() {
        let db = std::env::temp_dir().join(format!(
            "lumina_posters_mig_{}_{}.db",
            std::process::id(),
            now_ms()
        ));
        {
            let catalog = Catalog::open(&db).unwrap();
            let conn = catalog.conn.lock();
            conn.execute_batch("DROP TABLE video_posters; PRAGMA user_version = 28;")
                .unwrap();
        }
        let reopened = Catalog::open(&db).unwrap();
        assert_eq!(reopened.schema_version().unwrap(), SCHEMA_VERSION);
        let id = add_video(&reopened, "/tmp/migrated.mp4");
        reopened.set_video_poster(id, 1_500).unwrap();
        assert_eq!(reopened.video_poster_ms(id).unwrap(), Some(1_500));
        let _ = std::fs::remove_file(&db);
    }
}

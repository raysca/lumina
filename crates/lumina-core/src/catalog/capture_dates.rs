//! One-time re-datings of items an older scanner dated differently:
//!
//! * v1: before the scanner looked past EXIF DateTimeOriginal, items fell
//!   back to the file's modification time, which for a downloaded or copied
//!   file is the day it arrived, so they sat at the top of the timeline.
//! * v2: video and file dates were stored as UTC while EXIF dates are the
//!   camera's wall clock, so a video sat hours (sometimes a day) away from
//!   the photos taken beside it. They are now local wall clock too.

use anyhow::Result;
use rusqlite::params;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::files::PRESENT;
use super::Catalog;

/// `app_config` key set once the v1 re-dating has finished.
const CAPTURE_DATES_KEY: &str = "capture_dates_v1";
/// `app_config` key set once the v2 (UTC to wall clock) re-dating has
/// finished.
const WALL_CLOCK_KEY: &str = "capture_dates_v2";
/// A day in ms: a fallback date this close to the import time is the
/// import day, whatever the time zone.
const DAY_MS: i64 = 86_400_000;

impl Catalog {
    /// Records that every stored date comes from the current scanner, so
    /// [`Catalog::backfill_capture_dates`] never runs (a new catalog).
    pub fn mark_capture_dates_current(&self) -> Result<()> {
        self.set_config(CAPTURE_DATES_KEY, "1")?;
        self.set_config(WALL_CLOCK_KEY, "1")
    }

    /// Re-dates, once, the present items whose date is the old fallback on
    /// their import day: date not edited, equal to the file's modification
    /// time (so no embedded date was found) and within a day of when the
    /// item was added. `measure` gives the date the scanner would store now
    /// (`None` for an unreadable file, which keeps its date). Files are read
    /// with the lock released; a write lands only if the row still holds the
    /// date read before, so a rescan or an edit in between wins. Returns how
    /// many rows changed.
    ///
    /// Finding candidates is one pass over the table; only candidates are
    /// read from disk, a header each. The marker is set when done, so later
    /// calls return at once; a cancelled run leaves it unset and the next
    /// scan starts over.
    pub fn backfill_capture_dates(
        &self,
        measure: impl Fn(&Path) -> Option<i64>,
        cancel: &AtomicBool,
    ) -> Result<usize> {
        self.redate(
            CAPTURE_DATES_KEY,
            &format!(
                "m.timestamp_epoch_ms = m.mtime_epoch_ms
                 AND ABS(m.timestamp_epoch_ms - m.added_epoch_ms) < {DAY_MS}"
            ),
            measure,
            cancel,
        )
    }

    /// Re-dates, once, the present items whose stored date may be a UTC
    /// instant from an older scanner, date not edited: videos (their header
    /// time), items dated by their modification time, and items with no
    /// camera data (likely dated by a file birth time). An EXIF-dated row
    /// among them measures the same and is left alone. As
    /// [`Catalog::backfill_capture_dates`] otherwise; `measure` gives the
    /// wall-clock date the scanner stores now. Offline items are skipped and
    /// keep a UTC date until their file changes.
    pub fn backfill_wall_clock_dates(
        &self,
        measure: impl Fn(&Path) -> Option<i64>,
        cancel: &AtomicBool,
    ) -> Result<usize> {
        self.redate(
            WALL_CLOCK_KEY,
            "(m.media_type = 'video' OR m.timestamp_epoch_ms = m.mtime_epoch_ms
               OR (m.make IS NULL AND m.model IS NULL))
             AND m.timestamp_epoch_ms != 0",
            measure,
            cancel,
        )
    }

    /// One re-dating pass over the rows matching `candidates` (SQL over
    /// `media_items m`), marked done under `key`.
    fn redate(
        &self,
        key: &str,
        candidates: &str,
        measure: impl Fn(&Path) -> Option<i64>,
        cancel: &AtomicBool,
    ) -> Result<usize> {
        if self.get_config(key)?.is_some() {
            return Ok(0);
        }
        let rows: Vec<(i64, String, i64)> = {
            let conn = self.conn.lock();
            let mut stmt = conn.prepare(&format!(
                "SELECT m.id, m.file_path, m.timestamp_epoch_ms FROM media_items m
                 WHERE m.date_edited = 0 AND {candidates} AND {PRESENT}
                 ORDER BY m.id;"
            ))?;
            let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut changes = Vec::new();
        for (id, path, old) in rows {
            if cancel.load(Ordering::Relaxed) {
                return Ok(0);
            }
            match measure(&super::paths::decode(&path)) {
                Some(new) if new != old => changes.push((id, old, new)),
                _ => {}
            }
        }
        let mut fixed = 0;
        if !changes.is_empty() {
            let mut conn = self.conn.lock();
            let tx = conn.transaction()?;
            {
                let mut stmt = tx.prepare(
                    "UPDATE media_items SET timestamp_epoch_ms = ?1, year = ?2, month = ?3, day = ?4
                     WHERE id = ?5 AND timestamp_epoch_ms = ?6 AND date_edited = 0;",
                )?;
                for (id, old, new) in &changes {
                    let (year, month, day) = crate::scanner::epoch_to_date_components(*new);
                    fixed += stmt.execute(params![new, year, month, day, id, old])?;
                }
            }
            Self::rebuild_timeline_buckets(&tx)?;
            tx.commit()?;
        }
        self.set_config(key, "1")?;
        Ok(fixed)
    }
}

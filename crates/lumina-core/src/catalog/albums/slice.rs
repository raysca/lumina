//! One page of an album in the view's sort order. Two plans, picked per page:
//! sort the album's members, or walk the sort's media index and keep members.

use anyhow::Result;
use rusqlite::params;

use crate::catalog::Catalog;
use crate::{MediaItem, SortSpec};

impl Catalog {
    /// The member-sort plan [`Self::query_album_sorted`] runs for a sparse
    /// album: `?1` album id, `?2` limit, `?3` offset. Public so the query
    /// plan can be checked.
    ///
    /// The members are found through the album's primary key, so no media
    /// index can give the order and every page sorts the whole album. The
    /// subquery sorts only ids and sort keys, and full rows are read for
    /// the one page. Cost grows with the album, not the library.
    pub fn album_slice_sql(sort: SortSpec) -> String {
        format!(
            r#"
            SELECT {columns}
            FROM media_items m
            WHERE m.id IN (
                SELECT am.id FROM album_items ai
                JOIN media_items am ON am.id = ai.media_id
                WHERE ai.album_id = ?1 AND am.is_trashed = 0 AND am.is_hidden = 0
                ORDER BY {inner}
                LIMIT ?2 OFFSET ?3
            )
            ORDER BY {outer};
            "#,
            columns = crate::sql::media_columns("m."),
            inner = sort.order_by("am."),
            outer = sort.order_by("m.")
        )
    }

    /// The index-walk plan [`Self::query_album_sorted`] runs for a dense
    /// album, same parameters. Public so the query plan can be checked.
    ///
    /// Walks the sort's partial media index (active rows only, already in
    /// order, covering) and keeps rows the album's primary key contains, so
    /// it stops after the page with no sort and no full-row reads. Cost grows
    /// with how much of the library it passes, so it suits an album that is
    /// a large share of the library.
    pub fn album_walk_sql(sort: SortSpec) -> String {
        format!(
            r#"
            SELECT {columns}
            FROM media_items m
            WHERE m.id IN (
                SELECT w.id FROM media_items w
                WHERE w.is_trashed = 0 AND w.is_hidden = 0
                  AND EXISTS (
                      SELECT 1 FROM album_items ai
                      WHERE ai.album_id = ?1 AND ai.media_id = w.id
                  )
                ORDER BY {inner}
                LIMIT ?2 OFFSET ?3
            )
            ORDER BY {outer};
            "#,
            columns = crate::sql::media_columns("m."),
            inner = sort.order_by("w."),
            outer = sort.order_by("m.")
        )
    }

    /// A page of an album's active members in `sort` order.
    pub fn query_album_sorted(
        &self,
        id: i64,
        limit: usize,
        offset: usize,
        sort: SortSpec,
    ) -> Result<Vec<MediaItem>> {
        let conn = self.conn.read();
        let members: i64 = conn
            .prepare_cached("SELECT COUNT(*) FROM album_items WHERE album_id = ?1;")?
            .query_row(params![id], |row| row.get(0))?;
        // MAX(id) is one index step; deleted ids only overstate the library,
        // which errs toward the member sort.
        let library: i64 = conn
            .prepare_cached("SELECT COALESCE(MAX(id), 0) FROM media_items;")?
            .query_row([], |row| row.get(0))?;
        let sql = if walk_is_cheaper(members, library, offset + limit) {
            Self::album_walk_sql(sort)
        } else {
            Self::album_slice_sql(sort)
        };
        let mut stmt = conn.prepare_cached(&sql)?;
        Self::map_query_rows(&mut stmt, params![id, limit as i64, offset as i64])
    }
}

/// Whether walking the media index reaches row `end` of the album sooner
/// than sorting the album. The walk passes about `end * library / members`
/// index entries, each cheap (covering index, membership probe); the sort
/// reads every member's sort keys, measured at about twice the cost per row.
/// So walk when `end * library / members < 2 * members`.
///
/// Benchmark (25k library, debug build): a 20k-member album's first page
/// went from 10.1 ms to 0.9 ms and its page at 19,000 from 17.6 ms to
/// 11.1 ms; the 500-member album keeps the member sort.
/// ponytail: a dense album's last pages still walk most of the index; walking
/// from the far end needs the exact active-member count, add if they matter.
pub(super) fn walk_is_cheaper(members: i64, library: i64, end: usize) -> bool {
    if members <= 0 {
        return false;
    }
    let (members, library, end) = (members as i128, library as i128, end as i128);
    end * library < 2 * members * members
}

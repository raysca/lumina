use crate::search::SqlParts;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemAlbum {
    Favorites,
    Videos,
    /// Items added to the catalog in the last 30 days.
    RecentlyAdded,
    /// Items Lumina downloaded from a URL.
    Downloaded,
    Raw,
    Screenshots,
    LongExposures,
    Panoramas,
    Bursts,
    RecentlyDeleted,
    Places,
    /// Items whose file is gone from disk; their metadata is kept.
    Missing,
}

impl SystemAlbum {
    pub fn all() -> &'static [SystemAlbum] {
        &[
            SystemAlbum::Favorites,
            SystemAlbum::Videos,
            SystemAlbum::RecentlyAdded,
            SystemAlbum::Downloaded,
            SystemAlbum::Raw,
            SystemAlbum::Screenshots,
            SystemAlbum::LongExposures,
            SystemAlbum::Panoramas,
            SystemAlbum::Bursts,
            SystemAlbum::RecentlyDeleted,
            SystemAlbum::Places,
            SystemAlbum::Missing,
        ]
    }

    pub fn title(&self) -> &'static str {
        match self {
            SystemAlbum::Favorites => "Favorites",
            SystemAlbum::Videos => "Videos",
            SystemAlbum::RecentlyAdded => "Recently Added",
            SystemAlbum::Downloaded => "Downloaded",
            SystemAlbum::Raw => "RAW Media",
            SystemAlbum::Screenshots => "Screenshots",
            SystemAlbum::LongExposures => "Long Exposures",
            SystemAlbum::Panoramas => "Panoramas",
            SystemAlbum::Bursts => "Bursts",
            SystemAlbum::RecentlyDeleted => "Recently Deleted",
            SystemAlbum::Places => "Places",
            SystemAlbum::Missing => "Missing",
        }
    }

    pub fn icon_name(&self) -> &'static str {
        match self {
            SystemAlbum::Favorites => "heart",
            SystemAlbum::Videos => "video",
            SystemAlbum::RecentlyAdded => "clock",
            SystemAlbum::Downloaded => "arrow-down-to-line",
            SystemAlbum::Raw => "aperture",
            SystemAlbum::Screenshots => "camera",
            SystemAlbum::LongExposures => "clock",
            SystemAlbum::Panoramas => "maximize",
            SystemAlbum::Bursts => "layers",
            SystemAlbum::RecentlyDeleted => "trash",
            SystemAlbum::Places => "map-pin",
            SystemAlbum::Missing => "triangle-alert",
        }
    }

    pub fn build_where_clause(&self) -> &'static str {
        match self {
            SystemAlbum::Favorites => {
                "m.is_favorite = 1 AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::Videos => {
                "m.media_type = 'video' AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::RecentlyAdded => {
                // ponytail: no index on added_epoch_ms, so this scans like Places and
                // Screenshots do. The search_tests gate runs on a tiny catalog and won't
                // see it; add an index if large libraries feel it.
                "m.added_epoch_ms >= (CAST(strftime('%s', 'now') AS INTEGER) - 30 * 86400) * 1000 AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::Downloaded => {
                // ponytail: every page sorts all downloads, fine for URL imports (past the
                // 8 ms gate near 15-20k downloads). Choose EXISTS by size if that ever happens.
                "m.id IN (SELECT s.media_id FROM media_sources s WHERE s.downloaded = 1) AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::Raw => {
                "(m.media_type = 'raw' OR m.file_name LIKE '%.arw' OR m.file_name LIKE '%.cr3' OR m.file_name LIKE '%.cr2' OR m.file_name LIKE '%.nef' OR m.file_name LIKE '%.dng' OR m.file_name LIKE '%.rw2' OR m.file_name LIKE '%.orf' OR m.file_name LIKE '%.raf') AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::Screenshots => {
                // Images only (a screen recording is a video). A file named as
                // macOS, Windows, GNOME and Android name screenshots, or an
                // iPhone-style one: a PNG with no camera data in a phone's
                // aspect. A camera-less JPEG at 16:9 is an export or a
                // wallpaper, not a screenshot. The unary `+` keeps SQLite
                // off idx_media_type, whose pick would sort every image on
                // each page instead of walking the timeline index.
                "+m.media_type = 'image' AND (m.file_name LIKE '%screenshot%' OR m.file_name LIKE 'screen shot%' OR (m.file_name LIKE '%.png' AND m.make IS NULL AND m.model IS NULL AND m.lens IS NULL AND m.focal_length IS NULL AND m.iso IS NULL AND m.width > 0 AND m.height > 0 AND ((CAST(m.width AS REAL)/m.height >= 1.5 AND CAST(m.width AS REAL)/m.height <= 2.4) OR (CAST(m.height AS REAL)/m.width >= 1.5 AND CAST(m.height AS REAL)/m.width <= 2.4)))) AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::LongExposures => {
                "m.exposure_time IS NOT NULL AND m.exposure_time != '' AND m.exposure_time NOT LIKE '%/%' AND CAST(m.exposure_time AS REAL) >= 1.0 AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::Panoramas => {
                "m.width > 0 AND m.height > 0 AND (CAST(m.width AS REAL) / m.height >= 2.8 OR CAST(m.height AS REAL) / m.width >= 2.8) AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::Bursts => {
                "(m.file_name LIKE '%burst%' OR m.file_name LIKE '%BURST%') AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::RecentlyDeleted => {
                "m.is_trashed = 1"
            }
            SystemAlbum::Places => {
                "m.latitude IS NOT NULL AND m.longitude IS NOT NULL AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
            SystemAlbum::Missing => {
                "EXISTS (SELECT 1 FROM media_file_state s WHERE s.media_id = m.id AND s.missing_since_epoch_ms IS NOT NULL) AND m.is_trashed = 0 AND m.is_hidden = 0"
            }
        }
    }

    pub fn synthesize_query_sorted(
        &self,
        limit: usize,
        offset: usize,
        sort: crate::SortSpec,
    ) -> SqlParts {
        let where_clause = self.build_where_clause();
        let sql = format!(
            r#"
            SELECT {columns}
            FROM media_items m
            WHERE {where_clause}
            ORDER BY {order}
            LIMIT ?1 OFFSET ?2;
            "#,
            columns = crate::sql::media_columns("m."),
            order = sort.order_by("m.")
        );

        let params = vec![(limit as i64).into(), (offset as i64).into()];

        (sql, params)
    }

    pub fn synthesize_count_query(&self) -> SqlParts {
        let where_clause = self.build_where_clause();
        let sql = format!(
            r#"
            SELECT COUNT(*)
            FROM media_items m
            WHERE {};
            "#,
            where_clause
        );

        (sql, Vec::new())
    }
}

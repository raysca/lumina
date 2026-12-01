//! Bookmarks on the open video: session state and the actions on them.
//!
//! The catalog owns the rows. The list here is read once when a video loads
//! and again after every write, so what the viewer shows is always what the
//! catalog holds (a failed write needs no separate revert).

use gpui::*;
use lumina_core::text::clean_text;
use lumina_core::{Bookmark, LuminaEngine, MediaId};

use crate::app::types::format_clock;
use crate::app::undo::UndoAction;
use crate::app::LuminaApp;
use crate::i18n::t;

/// Longest bookmark name the rename field takes.
pub(crate) const MAX_BOOKMARK_NAME_CHARS: usize = 200;

/// "Previous bookmark" ignores one this close behind the playhead, so a
/// second press does not stick on the bookmark just jumped to.
const PREVIOUS_GRACE_MS: i64 = 1000;

/// The open video's bookmarks, for this session only.
#[derive(Debug, Default)]
pub struct VideoBookmarks {
    /// Ascending by position, as the catalog returns them.
    pub list: Vec<Bookmark>,
    pub menu_open: bool,
    /// Index into `list` of the popover row that has the keyboard focus.
    pub focused: Option<usize>,
    /// The bookmark whose name field is open, in the popover or the panel.
    pub renaming: Option<BookmarkRename>,
    pub rename_buffer: String,
}

/// The one open bookmark name field. `media` is stored so a commit writes to
/// the video the rename began on, loaded in the player or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookmarkRename {
    pub media: MediaId,
    pub bookmark: i64,
    /// True for the info panel's field, false for the viewer popover's.
    pub in_panel: bool,
}

#[cfg(test)]
thread_local! {
    /// Makes [`LuminaApp::bookmark_write`] fail without writing on this
    /// test thread: the UI crate has no SQL handle to break.
    pub(crate) static BOOKMARK_WRITE_FAILS: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// Index of the bookmark `[`/`]` jumps to from `playhead_ms`: the first one
/// strictly after it, or the last one more than a second before it.
/// `positions_ms` is ascending. `None` when nothing lies that way.
pub(crate) fn bookmark_target(
    positions_ms: &[i64],
    playhead_ms: i64,
    forward: bool,
) -> Option<usize> {
    if forward {
        positions_ms.iter().position(|&p| p > playhead_ms)
    } else {
        positions_ms
            .iter()
            .rposition(|&p| p + PREVIOUS_GRACE_MS < playhead_ms)
    }
}

/// Index of the last bookmark at or before the playhead; `None` before the
/// first or when there are none. `positions_ms` is ascending.
pub(crate) fn current_bookmark(positions_ms: &[i64], playhead_ms: i64) -> Option<usize> {
    positions_ms.iter().rposition(|&p| p <= playhead_ms)
}

/// A bookmark's row, marker tooltip and palette text: its name, or
/// "Bookmark m:ss" when it has none.
pub(crate) fn bookmark_label(bookmark: &Bookmark) -> String {
    match bookmark.name.as_deref().map(str::trim) {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => t("video.bookmark_unnamed").replace("{time}", &bookmark_time(bookmark.position_ms)),
    }
}

/// "m:ss", or "h:mm:ss" from an hour on.
pub(crate) fn bookmark_time(position_ms: i64) -> String {
    format_clock(position_ms as f64 / 1000.0, false)
}

impl LuminaApp {
    pub(crate) fn bookmark_media(&self) -> Option<MediaId> {
        self.video.item.as_ref().map(|item| item.id)
    }

    /// The row of `media`'s bookmark `id`: from the player's list when that
    /// video is open, else from the info panel's cache.
    fn bookmark_row(&self, media: MediaId, id: i64) -> Option<Bookmark> {
        let player = (self.bookmark_media() == Some(media)).then_some(&self.video.bookmarks.list);
        let cache = self
            .panel_bookmarks
            .as_ref()
            .filter(|b| b.id == media)
            .map(|b| &b.list);
        player
            .into_iter()
            .chain(cache)
            .find_map(|list| list.iter().find(|b| b.id == id))
            .cloned()
    }

    /// Runs a bookmark write. On failure the error banner shows it, it is
    /// logged, `media`'s list is re-read from the catalog, and `None` comes back.
    fn bookmark_write<T>(
        &mut self,
        media: Option<MediaId>,
        write: impl FnOnce(&LuminaEngine) -> anyhow::Result<T>,
        cx: &mut Context<Self>,
    ) -> Option<T> {
        let engine = self.grid_state.as_ref()?.engine.clone();
        #[cfg(test)]
        let result = if BOOKMARK_WRITE_FAILS.with(std::cell::Cell::get) {
            Err(anyhow::anyhow!("database is locked").context("writing the bookmark"))
        } else {
            write(&engine)
        };
        #[cfg(not(test))]
        let result = write(&engine);
        match result {
            Ok(value) => Some(value),
            Err(err) => {
                log::error!("bookmark write failed: {err:?}");
                self.set_error(format!("{}: {err:#}", t("video.bookmark_failed")), cx);
                if let Some(media) = media {
                    self.refresh_bookmarks_of(media);
                }
                None
            }
        }
    }

    /// Re-reads the open video's bookmarks from the catalog.
    pub fn reload_bookmarks(&mut self) {
        let (Some(id), Some(engine)) = (
            self.bookmark_media(),
            self.grid_state.as_ref().map(|state| state.engine.clone()),
        ) else {
            self.video.bookmarks.list.clear();
            return;
        };
        match engine.bookmarks_for(id) {
            Ok(list) => self.video.bookmarks.list = list,
            Err(err) => log::error!("could not read bookmarks of {id:?}: {err:?}"),
        }
        let count = self.video.bookmarks.list.len();
        if self.video.bookmarks.focused.is_some_and(|i| i >= count) {
            self.video.bookmarks.focused = count.checked_sub(1);
        }
    }

    /// After a write to `media`'s bookmarks: reloads the player's list if it
    /// is that video, and the info panel cache if it is for it.
    pub fn refresh_bookmarks_of(&mut self, media: MediaId) {
        if self.bookmark_media() == Some(media) {
            self.reload_bookmarks();
        }
        if self.panel_bookmarks.as_ref().is_some_and(|b| b.id == media) {
            // ponytail: synchronous indexed read on the UI thread, the same
            // as `reload_bookmarks`; move to the executor if it ever shows.
            let Some(engine) = self.grid_state.as_ref().map(|s| s.engine.clone()) else {
                return;
            };
            match engine.bookmarks_for(media) {
                Ok(list) => {
                    if let Some(cache) = self.panel_bookmarks.as_mut() {
                        cache.list = list;
                    }
                }
                Err(err) => log::error!("could not read bookmarks of {media:?}: {err:?}"),
            }
        }
        if let Some(rename) = self.video.bookmarks.renaming.filter(|r| r.media == media) {
            let exists = if self.bookmark_media() == Some(media) {
                self.video
                    .bookmarks
                    .list
                    .iter()
                    .any(|b| b.id == rename.bookmark)
            } else {
                self.panel_bookmarks
                    .as_ref()
                    .filter(|b| b.id == media)
                    .is_some_and(|b| b.list.iter().any(|row| row.id == rename.bookmark))
            };
            if !exists {
                self.video.bookmarks.renaming = None;
                self.video.bookmarks.rename_buffer.clear();
            }
        }
    }

    /// Adds an unnamed bookmark at the playhead. Nothing happens, and no
    /// toast shows, when one already sits at that millisecond.
    pub fn add_bookmark_at_playhead(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.bookmark_media() else {
            return;
        };
        let at = self.current_player_position();
        let position_ms = if at.is_finite() && at > 0.0 {
            (at * 1000.0).round() as i64
        } else {
            0
        };
        let Some(Some(added)) =
            self.bookmark_write(Some(id), |e| e.add_bookmark(id, position_ms), cx)
        else {
            return;
        };
        self.refresh_bookmarks_of(id);
        let message =
            t("video.bookmark_added").replace("{time}", &bookmark_time(added.position_ms));
        self.push_undo(UndoAction::Bookmark {
            id,
            before: None,
            after: Some(added),
        });
        self.show_undo_toast(message, cx);
        cx.notify();
    }

    /// Moves the playhead to a bookmark, within the clip.
    pub fn seek_to_bookmark(&mut self, bookmark_id: i64, cx: &mut Context<Self>) {
        let Some(position_ms) = self
            .video
            .bookmarks
            .list
            .iter()
            .find(|b| b.id == bookmark_id)
            .map(|b| b.position_ms)
        else {
            return;
        };
        let duration = self.video_scrub_duration();
        let mut secs = position_ms as f64 / 1000.0;
        if duration > 0.0 {
            secs = secs.min(duration);
        }
        self.seek_video_to_time(secs.max(0.0));
        cx.notify();
    }

    /// `]` / `[`: jump to the next or previous bookmark. With none that way
    /// the playhead stays.
    pub fn jump_bookmark(&mut self, forward: bool, cx: &mut Context<Self>) {
        let positions: Vec<i64> = self
            .video
            .bookmarks
            .list
            .iter()
            .map(|b| b.position_ms)
            .collect();
        let playhead_ms = (self.current_player_position() * 1000.0).round() as i64;
        if let Some(index) = bookmark_target(&positions, playhead_ms, forward) {
            let id = self.video.bookmarks.list[index].id;
            self.seek_to_bookmark(id, cx);
        }
    }

    /// Opens a name field for a bookmark, prefilled, replacing any other
    /// open one (popover or info panel).
    pub fn begin_bookmark_rename(
        &mut self,
        media: MediaId,
        bookmark_id: i64,
        in_panel: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.bookmark_row(media, bookmark_id) else {
            return;
        };
        // Clear competing inline inputs so `text_target()` routes keys to the
        // bookmark rename field cleanly.
        self.tag_input_active = false;
        self.search_focused = false;
        self.albums.renaming = None;
        self.video.bookmarks.rename_buffer = row.name.unwrap_or_default();
        self.video.bookmarks.renaming = Some(BookmarkRename {
            media,
            bookmark: bookmark_id,
            in_panel,
        });
        cx.notify();
    }

    /// Saves the typed name (trimmed; blank clears it) to the video the
    /// rename began on. The popover stays.
    pub fn commit_bookmark_rename(&mut self, cx: &mut Context<Self>) {
        let Some(BookmarkRename {
            media,
            bookmark: bookmark_id,
            ..
        }) = self.video.bookmarks.renaming.take()
        else {
            return;
        };
        let typed = std::mem::take(&mut self.video.bookmarks.rename_buffer);
        cx.notify();
        let Some(before) = self.bookmark_row(media, bookmark_id) else {
            return;
        };
        let name = clean_text(&typed, MAX_BOOKMARK_NAME_CHARS);
        if before.name.as_deref().unwrap_or("") == name {
            return;
        }
        if self
            .bookmark_write(Some(media), |e| e.rename_bookmark(bookmark_id, &name), cx)
            .is_none()
        {
            return;
        }
        self.refresh_bookmarks_of(media);
        // What the catalog stored, which may differ from what was typed.
        let after = self.bookmark_row(media, bookmark_id);
        self.push_undo(UndoAction::Bookmark {
            id: media,
            before: Some(before),
            after,
        });
    }

    /// Discards the edit; the popover stays open.
    pub fn cancel_bookmark_rename(&mut self, cx: &mut Context<Self>) {
        self.video.bookmarks.renaming = None;
        self.video.bookmarks.rename_buffer.clear();
        cx.notify();
    }

    /// Drops an open info-panel rename when the selection moves on, so
    /// nothing is written to an item that is no longer shown.
    pub(crate) fn cancel_panel_bookmark_rename(&mut self) {
        let b = &mut self.video.bookmarks;
        if b.renaming.is_some_and(|r| r.in_panel) {
            b.renaming = None;
            b.rename_buffer.clear();
        }
    }

    /// Removes a bookmark (never the video).
    pub fn delete_bookmark(&mut self, media: MediaId, bookmark_id: i64, cx: &mut Context<Self>) {
        let Some(before) = self.bookmark_row(media, bookmark_id) else {
            return;
        };
        if self
            .bookmark_write(Some(media), |e| e.delete_bookmark(bookmark_id), cx)
            .is_none()
        {
            return;
        }
        self.refresh_bookmarks_of(media);
        self.push_undo(UndoAction::Bookmark {
            id: media,
            before: Some(before),
            after: None,
        });
        cx.notify();
    }

    /// Opens or closes the bookmarks popover; it and the speed and audio
    /// menus never show together.
    pub fn toggle_bookmarks_menu(&mut self, cx: &mut Context<Self>) {
        let open = !self.video.bookmarks.menu_open;
        self.close_bookmarks_menu();
        self.video.bookmarks.menu_open = open;
        if open {
            self.video.speed_menu_open = false;
            self.video.tracks.audio_menu_open = false;
        }
        cx.notify();
    }

    /// Closes the popover and drops its focus and any popover name field
    /// (preserving an active Info Panel rename for another video).
    pub(crate) fn close_bookmarks_menu(&mut self) {
        let b = &mut self.video.bookmarks;
        b.menu_open = false;
        b.focused = None;
        if b.renaming.is_some_and(|r| !r.in_panel) {
            b.renaming = None;
            b.rename_buffer.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bookmark(position_ms: i64, name: Option<&str>) -> Bookmark {
        Bookmark {
            id: 1,
            media_id: MediaId(1),
            position_ms,
            name: name.map(str::to_string),
            created_epoch_ms: 0,
        }
    }

    #[core::prelude::v1::test]
    fn next_is_strictly_after_the_playhead() {
        let marks = [1_000, 5_000, 9_000];
        assert_eq!(bookmark_target(&marks, 0, true), Some(0));
        assert_eq!(
            bookmark_target(&marks, 5_000, true),
            Some(2),
            "not the one under the playhead"
        );
        assert_eq!(bookmark_target(&marks, 9_000, true), None);
        assert_eq!(bookmark_target(&[], 0, true), None);
    }

    #[core::prelude::v1::test]
    fn previous_skips_bookmarks_within_a_second_behind() {
        let marks = [1_000, 5_000, 9_000];
        assert_eq!(bookmark_target(&marks, 9_500, false), Some(1));
        assert_eq!(bookmark_target(&marks, 10_001, false), Some(2));
        assert_eq!(
            bookmark_target(&marks, 10_000, false),
            Some(1),
            "exactly 1 s behind is not more"
        );
        assert_eq!(bookmark_target(&marks, 2_000, false), None);
        assert_eq!(bookmark_target(&[], 5_000, false), None);
    }

    #[core::prelude::v1::test]
    fn current_is_the_last_one_at_or_before_the_playhead() {
        let marks = [1_000, 5_000, 9_000];
        assert_eq!(current_bookmark(&marks, 500), None, "before the first");
        assert_eq!(current_bookmark(&marks, 1_000), Some(0), "on a bookmark");
        assert_eq!(current_bookmark(&marks, 7_000), Some(1), "between");
        assert_eq!(current_bookmark(&marks, 99_000), Some(2), "past the last");
        assert_eq!(current_bookmark(&[], 5_000), None);
    }

    #[core::prelude::v1::test]
    fn labels_use_the_name_or_the_time() {
        assert_eq!(bookmark_label(&bookmark(83_000, None)), "Bookmark 1:23");
        assert_eq!(bookmark_label(&bookmark(83_000, Some("Intro"))), "Intro");
        assert_eq!(
            bookmark_label(&bookmark(83_000, Some("  "))),
            "Bookmark 1:23"
        );
        assert_eq!(
            bookmark_label(&bookmark(3_723_000, None)),
            "Bookmark 1:02:03"
        );
    }
}

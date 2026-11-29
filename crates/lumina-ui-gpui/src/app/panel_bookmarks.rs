//! Bookmarks of the selected video for the info panel, read from the catalog
//! when the video is not loaded in the player.

// The info panel section that calls these arrives with the view task.
#![allow(dead_code)]

use gpui::*;
use lumina_core::{Bookmark, MediaId, MediaItem};
use std::path::PathBuf;

use crate::app::info_details::INFO_DETAILS_SETTLE;
use crate::app::LuminaApp;

/// Bookmarks for one item. Keyed by id and path like `InfoDetails`: ids
/// restart per catalog. `list` stays empty until the background read lands.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelBookmarks {
    pub id: MediaId,
    pub path: PathBuf,
    pub list: Vec<Bookmark>,
}

impl PanelBookmarks {
    fn is_for(&self, item: &MediaItem) -> bool {
        self.id == item.id && self.path == item.path
    }
}

impl LuminaApp {
    /// Loads the selected item's bookmarks once the selection has rested,
    /// unless they are loaded or in flight. The read runs on the background
    /// executor; a reply for an item no longer shown is dropped.
    pub fn ensure_panel_bookmarks_settled(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item.as_ref() else {
            return;
        };
        if self
            .panel_bookmarks
            .as_ref()
            .is_some_and(|b| b.is_for(item))
        {
            return;
        }
        let (id, path) = (item.id, item.path.clone());
        let engine = self.grid_state.as_ref().map(|state| state.engine.clone());
        self.panel_bookmarks = Some(PanelBookmarks {
            id,
            path: path.clone(),
            list: Vec::new(),
        });
        let read = async move {
            engine
                .as_ref()
                .map(|engine| {
                    engine.bookmarks_for(id).unwrap_or_else(|err| {
                        log::warn!("reading bookmarks for {id:?}: {err:#}");
                        Vec::new()
                    })
                })
                .unwrap_or_default()
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(INFO_DETAILS_SETTLE).await;
            let current = this
                .read_with(cx, |this, _| {
                    this.panel_bookmarks
                        .as_ref()
                        .is_some_and(|b| b.id == id && b.path == path)
                })
                .unwrap_or(false);
            if !current {
                return;
            }
            let list = cx.background_executor().spawn(read).await;
            // The app may be gone; nothing to show then.
            let _ = this.update(cx, |this, cx| {
                if let Some(cache) = this
                    .panel_bookmarks
                    .as_mut()
                    .filter(|b| b.id == id && b.path == path)
                {
                    cache.list = list;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The bookmarks to show for `item`: the player's list while this video
    /// is loaded (`duration > 0`, so its list has been read), else the cache.
    /// Never another item's list.
    pub fn panel_bookmarks_for(&self, item: &MediaItem) -> &[Bookmark] {
        if self.video.item.as_ref().is_some_and(|v| v.id == item.id) && self.video.duration > 0.0 {
            return &self.video.bookmarks.list;
        }
        self.panel_bookmarks
            .as_ref()
            .filter(|b| b.is_for(item))
            .map_or(&[], |b| &b.list)
    }

    /// Jumps to a bookmark from the info panel: seeks when the video is
    /// loaded, otherwise opens it in the viewer and seeks once it loads.
    pub fn jump_to_panel_bookmark(
        &mut self,
        item: &MediaItem,
        bookmark_id: i64,
        cx: &mut Context<Self>,
    ) {
        if self.video.item.as_ref().is_some_and(|v| v.id == item.id) && self.video.duration > 0.0 {
            self.seek_to_bookmark(bookmark_id, cx);
            return;
        }
        let Some(position_ms) = self
            .panel_bookmarks_for(item)
            .iter()
            .find(|b| b.id == bookmark_id)
            .map(|b| b.position_ms)
        else {
            return;
        };
        let secs = (position_ms as f64 / 1000.0).max(0.0);
        self.open_viewer(item.clone(), cx);
        if self.video.item.is_some() {
            self.seek_video_to_time(secs);
        } else {
            self.video.pending_load_seek = Some(secs);
        }
    }
}

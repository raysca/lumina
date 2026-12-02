//! Undo/redo for catalog mutations.
//!
//! Only operations that are fully reversible in the catalog are recorded:
//! ratings, flags, color labels, favorites, captions, tags, trash/restore, rotation,
//! quick edits (exposure, auto-enhance, Revert to Original),
//! metadata template applies, global keyword rename/merge/delete (exact rows, aliases
//! and smart-album rules), smart album deletion, album rename and deletion,
//! album membership and album key photos.
//! Permanent deletion is intentionally excluded.

use anyhow::Result;
use gpui::*;
use lumina_core::{
    Album, Bookmark, Edits, LuminaEngine, MediaId, SmartAlbum, TagChange, TagReplay, TemplateChange,
};

use crate::app::tag_undo::TagViewRefs;
use crate::app::LuminaApp;
use crate::views::sidebar::AlbumSelection;

pub(crate) const MAX_UNDO: usize = 100;

use lumina_core::Coordinates;
/// One (id, before, after) row in a grouped batch location edit.
pub type BatchLocationChange = (MediaId, Coordinates, Coordinates);

/// Metadata field a grouped batch edit covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchField {
    Title,
    Caption,
}

#[derive(Debug, Clone)]
pub enum UndoAction {
    /// (id, before, after); one entry covers a whole batch.
    Rating { changes: Vec<(MediaId, u8, u8)> },
    /// (id, before, after); one entry covers a whole batch.
    ColorLabel { changes: Vec<(MediaId, u8, u8)> },
    /// (id, before, after) culling flags; one entry covers a whole batch.
    Flag {
        changes: Vec<(MediaId, lumina_core::Flag, lumina_core::Flag)>,
    },
    /// (id, before, after) quarter turns; one entry covers a whole batch.
    Rotation { changes: Vec<(MediaId, u8, u8)> },
    /// (id, before, after) edits, rotation included: one Done in edit mode
    /// or one Revert to Original for a whole selection.
    Edits {
        changes: Vec<(MediaId, Edits, Edits)>,
    },
    /// (id, before, after)
    Favorite { changes: Vec<(MediaId, bool, bool)> },
    Caption {
        id: MediaId,
        before: Option<String>,
        after: Option<String>,
    },
    Title {
        id: MediaId,
        before: Option<String>,
        after: Option<String>,
    },
    Date {
        id: MediaId,
        before: i64,
        after: i64,
    },
    Location {
        id: MediaId,
        before: (Option<f64>, Option<f64>),
        after: (Option<f64>, Option<f64>),
    },
    /// Tags were added (\`added = true\`) or removed.
    Tags {
        ids: Vec<MediaId>,
        tag: String,
        added: bool,
    },
    /// (id, before, after)
    Trashed { changes: Vec<(MediaId, bool, bool)> },
    /// A duplicate merge (one group, or Merge all): each keeper's metadata
    /// from before and the copies it took in. Undo puts the keepers back as
    /// they were and takes their copies out of Recently Deleted, in one
    /// transaction; a keeper whose copy was permanently deleted since stays
    /// merged. Redo merges the restored groups again. Each step replaces
    /// `merge` with what it did, for the next one.
    DuplicateMerge { merge: lumina_core::DuplicateMerge },
    /// One grouped undo entry for a batch title/caption edit: a single undo
    /// restores every touched item.
    BatchMetadata {
        field: BatchField,
        /// (id, before, after)
        changes: Vec<(MediaId, Option<String>, Option<String>)>,
    },
    /// One grouped undo entry for a batch date edit.
    /// (id, before_epoch_ms, after_epoch_ms)
    BatchDate { changes: Vec<(MediaId, i64, i64)> },
    /// One grouped undo entry for a batch location edit.
    /// (id, before, after)
    BatchLocation { changes: Vec<BatchLocationChange> },
    /// A deleted smart album; undo restores it under the same id.
    SmartAlbumDeleted { album: SmartAlbum },
    /// An album renamed in the sidebar.
    AlbumRenamed {
        id: i64,
        before: String,
        after: String,
    },
    /// A deleted album and every member it had; undo restores both under
    /// the same id (members purged since are skipped).
    AlbumDeleted { album: Album, members: Vec<MediaId> },
    /// Items put in (`added = true`) or taken out of an album; `ids` are
    /// only those the step changed.
    AlbumMembership {
        album: i64,
        ids: Vec<MediaId>,
        added: bool,
    },
    /// An album's stored key photo changed (`None`: none stored). Applying
    /// a side whose item has left the album since clears the key photo.
    AlbumCover {
        album: i64,
        before: Option<MediaId>,
        after: Option<MediaId>,
    },
    /// One metadata template apply: undo restores every item's rights and
    /// removes only the keywords the apply added.
    Template { change: TemplateChange },
    /// A global keyword rename, merge or delete (one entry for a bulk
    /// delete or a multi-tag merge): undo puts back the exact rows, aliases
    /// and smart-album rules.
    TagRows {
        label: &'static str,
        change: TagChange,
        /// The view before the op and right after it; see [`TagViewRefs`].
        view_before: TagViewRefs,
        view_after: TagViewRefs,
        /// True for a rename or move onto a new path: the tag view holds the
        /// same items on both sides, so grid positions stay valid.
        keeps_positions: bool,
        /// `(old, new)` keyword paths the op moved, for a keyword view
        /// opened after it; see `push_tag_rows_undo`.
        moves: Vec<(String, String)>,
    },
    /// A bookmark added (`before` None), deleted (`after` None) or renamed.
    /// Undo and redo write the catalog even with the video closed.
    Bookmark {
        id: MediaId,
        before: Option<Bookmark>,
        after: Option<Bookmark>,
    },
    /// Custom video poster timestamp (in ms) in the catalog.
    VideoPoster {
        id: MediaId,
        before: Option<i64>,
        after: Option<i64>,
    },
    /// A deleted metadata template (user config, not the catalog); undo
    /// puts it back at `index`.
    TemplateDeleted {
        index: usize,
        template: crate::app::templates::MetadataTemplate,
    },
}

#[derive(Default)]
pub struct UndoState {
    pub undo_stack: Vec<UndoAction>,
    pub redo_stack: Vec<UndoAction>,
    /// Rows every push, undo and redo could have moved, summed; it only
    /// grows (compare's held selection widens by its difference).
    pub moves: usize,
}

impl UndoAction {
    /// IDs whose XMP sidecar should be refreshed after applying this action.
    pub fn affected_ids(&self) -> Vec<MediaId> {
        match self {
            UndoAction::Rating { changes } | UndoAction::ColorLabel { changes } => {
                changes.iter().map(|(id, _, _)| *id).collect()
            }
            UndoAction::Caption { id, .. }
            | UndoAction::Title { id, .. }
            | UndoAction::Date { id, .. }
            | UndoAction::Location { id, .. } => vec![*id],
            UndoAction::Favorite { changes } | UndoAction::Trashed { changes } => {
                changes.iter().map(|(id, _, _)| *id).collect()
            }
            UndoAction::DuplicateMerge { merge } => merge
                .trashed()
                .into_iter()
                .chain(merge.keepers.iter().map(|k| k.keep_id()))
                .collect(),
            UndoAction::BatchMetadata { changes, .. } => {
                changes.iter().map(|(id, _, _)| *id).collect()
            }
            UndoAction::BatchDate { changes } => changes.iter().map(|(id, _, _)| *id).collect(),
            UndoAction::BatchLocation { changes } => changes.iter().map(|(id, _, _)| *id).collect(),
            UndoAction::Tags { ids, .. } => ids.clone(),
            // Rotation and edits are not written to sidecars.
            UndoAction::Rotation { .. }
            | UndoAction::Flag { .. }
            | UndoAction::Edits { .. }
            | UndoAction::SmartAlbumDeleted { .. }
            | UndoAction::AlbumRenamed { .. }
            | UndoAction::AlbumDeleted { .. }
            | UndoAction::AlbumMembership { .. }
            | UndoAction::AlbumCover { .. }
            // Bookmarks and custom video posters live in the catalog only.
            | UndoAction::Bookmark { .. }
            | UndoAction::VideoPoster { .. }
            | UndoAction::TemplateDeleted { .. } => Vec::new(),
            UndoAction::Template { change } => change.affected_ids(),
            UndoAction::TagRows { change, .. } => change.affected_ids(),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            UndoAction::Rating { .. } => "rating",
            UndoAction::ColorLabel { .. } => "color label",
            UndoAction::Rotation { .. } => "rotation",
            UndoAction::Flag { .. } => "flag",
            UndoAction::Edits { .. } => "edit",
            UndoAction::Favorite { .. } => "favorite",
            UndoAction::Caption { .. } => "caption",
            UndoAction::Title { .. } => "title",
            UndoAction::Date { .. } => "date",
            UndoAction::Location { .. } => "location",
            UndoAction::Tags { .. } => "tag edit",
            UndoAction::Trashed { .. } => "trash",
            UndoAction::DuplicateMerge { .. } => "merge",
            UndoAction::BatchMetadata { field, .. } => match field {
                BatchField::Title => "batch title",
                BatchField::Caption => "batch caption",
            },
            UndoAction::BatchDate { .. } => "batch date",
            UndoAction::BatchLocation { .. } => "batch location",
            UndoAction::SmartAlbumDeleted { .. } => "smart album delete",
            UndoAction::AlbumRenamed { .. } => "album rename",
            UndoAction::AlbumDeleted { .. } => "album delete",
            UndoAction::AlbumMembership { added: true, .. } => "add to album",
            UndoAction::AlbumMembership { added: false, .. } => "remove from album",
            UndoAction::AlbumCover { .. } => "album cover",
            UndoAction::Bookmark { .. } => "bookmark",
            UndoAction::VideoPoster { .. } => "video thumbnail",
            UndoAction::Template { .. } => "template",
            UndoAction::TemplateDeleted { .. } => "template delete",
            UndoAction::TagRows { label, .. } => label,
        }
    }

    /// Applies one side and returns the toast's note on what it left alone,
    /// or `""`. Only a keyword change (rows, aliases or albums changed
    /// since) and a merge undo (copies purged since) can leave anything.
    fn apply(&mut self, engine: &LuminaEngine, before: bool) -> Result<String> {
        let done = match self {
            UndoAction::Rating { changes } => engine.set_ratings(&pick(changes, before)),
            UndoAction::ColorLabel { changes } => engine.set_color_labels(&pick(changes, before)),
            UndoAction::Rotation { changes } => engine.set_rotations(&pick(changes, before)),
            UndoAction::Flag { changes } => engine.set_flags(&pick(changes, before)),
            UndoAction::Edits { changes } => engine.set_edits(&pick(changes, before)),
            UndoAction::Favorite { changes } => set_bool_changes(changes, before, |ids, value| {
                engine.batch_set_favorite(ids, value)
            }),
            UndoAction::Caption {
                id,
                before: b,
                after: a,
            } => {
                let value = if before { b } else { a };
                engine.set_caption(*id, value.as_deref().unwrap_or(""))
            }
            UndoAction::Title {
                id,
                before: b,
                after: a,
            } => {
                let value = if before { b } else { a };
                engine.set_title(*id, value.as_deref())
            }
            UndoAction::Date {
                id,
                before: b,
                after: a,
            } => engine.set_timestamp(*id, if before { *b } else { *a }),
            UndoAction::Location {
                id,
                before: b,
                after: a,
            } => {
                let (lat, lon) = if before { b } else { a };
                engine.set_location(*id, *lat, *lon)
            }
            UndoAction::Tags { ids, tag, added } => {
                let tags = std::slice::from_ref(tag);
                let present = if before { !*added } else { *added };
                if present {
                    engine.add_tags_batch(ids, tags)
                } else {
                    engine.remove_tags_batch(ids, tags)
                }
            }
            UndoAction::Trashed { changes } => set_bool_changes(changes, before, |ids, value| {
                engine.batch_set_trashed(ids, value)
            }),
            UndoAction::DuplicateMerge { merge } if before => {
                let undo = engine.catalog().undo_duplicate_merge(merge)?;
                *merge = undo.restored;
                return Ok(plural_note("duplicates.kept_merged", undo.kept_merged));
            }
            UndoAction::DuplicateMerge { merge } => {
                let redone = engine.catalog().redo_duplicate_merge(merge)?;
                let skipped = merge.trashed().len() - redone.trashed().len();
                *merge = redone;
                return Ok(plural_note("duplicates.redo_skipped", skipped));
            }
            UndoAction::BatchMetadata { field, changes } => {
                let values: Vec<(MediaId, Option<&str>)> = changes
                    .iter()
                    .map(|(id, b, a)| (*id, if before { b } else { a }.as_deref()))
                    .collect();
                match field {
                    BatchField::Title => engine.set_titles(&values),
                    BatchField::Caption => engine.set_captions(
                        &values
                            .iter()
                            .map(|&(id, caption)| (id, caption.unwrap_or("")))
                            .collect::<Vec<_>>(),
                    ),
                }
            }
            UndoAction::BatchDate { changes } => engine.set_timestamps(&pick(changes, before)),
            UndoAction::BatchLocation { changes } => engine.set_locations(&pick(changes, before)),
            UndoAction::SmartAlbumDeleted { album } => {
                if before {
                    engine.restore_smart_album(album)
                } else {
                    engine.delete_smart_album(album.id).map(|_| ())
                }
            }
            UndoAction::AlbumRenamed {
                id,
                before: b,
                after: a,
            } => match engine.rename_album(*id, if before { b } else { a }) {
                Ok(true) => Ok(()),
                Ok(false) => Err(anyhow::anyhow!("the album no longer exists")),
                Err(err) => Err(err),
            },
            UndoAction::AlbumDeleted { album, members } => {
                if before {
                    engine.restore_album(album, members)
                } else {
                    engine.delete_album(album.id).map(|_| ())
                }
            }
            UndoAction::AlbumMembership { album, ids, added } => {
                // Undo of an add removes; undo of a remove adds back.
                if before != *added {
                    engine.add_to_album(*album, ids).map(|_| ())
                } else {
                    engine.remove_from_album(*album, ids).map(|_| ())
                }
            }
            UndoAction::AlbumCover {
                album,
                before: b,
                after: a,
            } => {
                let cover = if before { *b } else { *a };
                set_album_cover_or_clear(engine, *album, cover)
            }
            UndoAction::Bookmark {
                before: b,
                after: a,
                ..
            } => {
                let (from, to) = if before { (&*a, &*b) } else { (&*b, &*a) };
                match (from, to) {
                    (None, Some(row)) => engine.restore_bookmark(row),
                    (Some(row), None) => engine.delete_bookmark(row.id),
                    (Some(_), Some(row)) => {
                        engine.rename_bookmark(row.id, row.name.as_deref().unwrap_or(""))
                    }
                    (None, None) => Ok(()),
                }
            }
            UndoAction::VideoPoster {
                id,
                before: b,
                after: a,
            } => {
                let target = if before { *b } else { *a };
                match target {
                    Some(ms) => engine.set_video_poster(*id, ms).map(|_| ()),
                    None => engine.clear_video_poster(*id).map(|_| ()),
                }
            }
            UndoAction::Template { change } => engine.replay_template_change(change, before),
            // Config, not the catalog: `apply_history_action` handles it.
            UndoAction::TemplateDeleted { .. } => Ok(()),
            UndoAction::TagRows { change, .. } => {
                return engine.apply_tag_rows(change, before).map(replay_note)
            }
        };
        done.map(|()| String::new())
    }
}

/// The toast's note on the `n` keepers a merge undo left merged or copies
/// a redo left alone (`key`), or `""`.
fn plural_note(key: &str, n: usize) -> String {
    if n == 0 {
        return String::new();
    }
    crate::i18n::t(&crate::i18n::plural_key(key, n)).replace("{n}", &n.to_string())
}

/// Puts back an album's key photo. An item that left the album since is
/// cleared instead (the album falls back to its newest member) rather than
/// failing the step; any error fails it, so it shows in the banner.
fn set_album_cover_or_clear(
    engine: &LuminaEngine,
    album: i64,
    cover: Option<MediaId>,
) -> Result<()> {
    let cover = match cover {
        Some(id) if !engine.album_contains(album, id)? => {
            log::info!("album cover {id:?} left the album; cleared instead");
            None
        }
        other => other,
    };
    // The album write test hook fails the write itself, after the check.
    #[cfg(test)]
    if crate::app::albums::ALBUM_WRITE_FAILS.with(std::cell::Cell::get) {
        anyhow::bail!("database is locked");
    }
    engine.set_album_cover(album, cover)
}

/// The toast's note on what a replay left alone, or `""`.
fn replay_note(skipped: TagReplay) -> String {
    let kept = |n: usize, one: &str, many: &str| match n {
        0 => String::new(),
        1 => format!("; 1 {one} since was kept"),
        n => format!("; {n} {many} since were kept"),
    };
    kept(skipped.aliases, "alias changed", "aliases changed")
        + &kept(skipped.albums, "smart album edited", "smart albums edited")
}

/// The `before` or `after` side of (id, before, after) rows.
fn pick<T: Copy>(changes: &[(MediaId, T, T)], before: bool) -> Vec<(MediaId, T)> {
    changes
        .iter()
        .map(|&(id, b, a)| (id, if before { b } else { a }))
        .collect()
}

fn set_bool_changes(
    changes: &[(MediaId, bool, bool)],
    before: bool,
    mut apply: impl FnMut(&[MediaId], bool) -> Result<()>,
) -> Result<()> {
    let mut true_ids = Vec::new();
    let mut false_ids = Vec::new();
    for (id, b, a) in changes {
        let value = if before { *b } else { *a };
        if value {
            true_ids.push(*id);
        } else {
            false_ids.push(*id);
        }
    }
    if !false_ids.is_empty() {
        apply(&false_ids, false)?;
    }
    if !true_ids.is_empty() {
        apply(&true_ids, true)?;
    }
    Ok(())
}

impl LuminaApp {
    pub fn push_undo(&mut self, action: UndoAction) {
        if self.undo.undo_stack.len() >= MAX_UNDO {
            self.undo.undo_stack.remove(0);
        }
        self.undo.moves += crate::app::present::history_moves(&action);
        self.undo.undo_stack.push(action);
        self.undo.redo_stack.clear();
    }

    pub fn undo_last(&mut self, cx: &mut Context<Self>) {
        // Merge all pushes its entry when it lands; a step now would race it.
        if self.refuse_during_merge_all(cx) {
            return;
        }
        let Some(mut action) = self.undo.undo_stack.pop() else {
            self.set_last_action("Nothing to undo");
            cx.notify();
            return;
        };
        if let Some(note) = self.apply_history_action(&mut action, true, cx) {
            // Every group stayed merged (each lost a copy for good): nothing
            // changed, so there is nothing to redo.
            if matches!(&action, UndoAction::DuplicateMerge { merge } if merge.keepers.is_empty()) {
                self.show_warning_toast(crate::i18n::t("duplicates.undo_kept_all"), cx);
                cx.notify();
                return;
            }
            let label = action.label();
            let affected = action.affected_ids();
            self.undo.moves += crate::app::present::history_moves(&action);
            self.undo.redo_stack.push(action);
            self.refresh_after_history(cx);
            self.sync_metadata_sidecars(&affected, cx);
            self.set_last_action(format!("Undid {label}"));
            self.announce_history(format!("Undid {label}{note}"), false, cx);
        } else {
            self.undo.undo_stack.push(action);
        }
        cx.notify();
    }

    pub fn redo_last(&mut self, cx: &mut Context<Self>) {
        if self.refuse_during_merge_all(cx) {
            return;
        }
        let Some(mut action) = self.undo.redo_stack.pop() else {
            self.set_last_action("Nothing to redo");
            cx.notify();
            return;
        };
        if let Some(note) = self.apply_history_action(&mut action, false, cx) {
            // Every copy changed on disk since the undo: nothing was merged.
            if matches!(&action, UndoAction::DuplicateMerge { merge } if merge.keepers.is_empty()) {
                self.show_warning_toast(crate::i18n::t("duplicates.redo_skipped_all"), cx);
                cx.notify();
                return;
            }
            let label = action.label();
            let affected = action.affected_ids();
            self.undo.moves += crate::app::present::history_moves(&action);
            self.undo.undo_stack.push(action);
            self.refresh_after_history(cx);
            self.sync_metadata_sidecars(&affected, cx);
            self.set_last_action(format!("Redid {label}"));
            // Redo pushes the action back onto the undo stack, so the toast can
            // offer Undo to reverse it again.
            self.announce_history(format!("Redid {label}{note}"), true, cx);
        } else {
            self.undo.redo_stack.push(action);
        }
        cx.notify();
    }

    /// Mirrors a successful history step into the toast channel so keyboard
    /// undo/redo gets the same feedback as other reversible actions.
    fn announce_history(&mut self, message: String, undo_available: bool, cx: &mut Context<Self>) {
        if undo_available {
            self.show_undo_toast(message, cx);
        } else {
            self.show_toast(message, cx);
        }
    }

    fn apply_history_action(
        &mut self,
        action: &mut UndoAction,
        before: bool,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        // ⌘Z is absorbed in edit mode, but the toast's Undo is not: never
        // change the catalog under an open draft.
        if self.edits.session.is_some() {
            self.show_warning_toast("Finish editing the photo first", cx);
            return None;
        }
        if matches!(
            action,
            UndoAction::Trashed { .. } | UndoAction::DuplicateMerge { .. }
        ) && self.delete_busy(cx)
        {
            return None;
        }
        if let UndoAction::TemplateDeleted { index, template } = action {
            return self
                .replay_template_delete(*index, template, before, cx)
                .then(String::new);
        }
        let Some(engine) = self.grid_state.as_ref().map(|state| state.engine.clone()) else {
            self.set_error("Open a library before undoing", cx);
            return None;
        };
        // Flags and ratings can reorder or filter the view; see selection_by_id.
        let held = self.hold_for_history(action);
        match action.apply(&engine, before) {
            Ok(note) => {
                let action: &UndoAction = action;
                if let Some(held) = held {
                    self.reselect_held(held, cx);
                }
                // Redoing an album delete must not leave the view on it: an
                // album falls back to the Albums overview, as its confirm
                // does; a smart album to the library.
                let deleted = match (action, before) {
                    (UndoAction::SmartAlbumDeleted { album }, false) => {
                        Some((AlbumSelection::User(album.id), AlbumSelection::AllLibrary))
                    }
                    (UndoAction::AlbumDeleted { album, .. }, false) => Some((
                        AlbumSelection::Album(album.id),
                        AlbumSelection::AlbumsOverview,
                    )),
                    _ => None,
                };
                if let Some((open, fallback)) = deleted {
                    if self.selection == open {
                        self.selection = fallback;
                        self.clear_selection(cx);
                    }
                }
                // Items joined or left the open album: positions shifted.
                if let UndoAction::AlbumMembership { album, .. } = action {
                    if self.selection == AlbumSelection::Album(*album) {
                        self.clear_selection(cx);
                    }
                }
                let edited: Vec<MediaId> = match action {
                    UndoAction::Rotation { changes } => changes.iter().map(|c| c.0).collect(),
                    UndoAction::Edits { changes } => changes.iter().map(|c| c.0).collect(),
                    _ => Vec::new(),
                };
                if !edited.is_empty() {
                    self.after_edits_written(&edited, cx);
                }
                if let UndoAction::Bookmark { id, .. } = action {
                    self.refresh_bookmarks_of(*id);
                }
                if let UndoAction::VideoPoster { id, .. } = action {
                    self.evict_grid_thumbnails(&[*id]);
                }
                if let UndoAction::DuplicateMerge { merge } = action {
                    for keeper in &merge.keepers {
                        self.refresh_bookmarks_of(keeper.keep_id());
                        self.evict_grid_thumbnails(&[keeper.keep_id()]);
                    }
                }
                // Get Info caches rights per item; reload them.
                if matches!(action, UndoAction::Template { .. }) {
                    self.info_details = None;
                }
                // The tag manager's detail grid lists the focused keyword's
                // items; counts and aliases reload in refresh_after_history.
                if let UndoAction::TagRows {
                    view_before,
                    view_after,
                    keeps_positions,
                    moves,
                    ..
                } = action
                {
                    let (from, to) = if before {
                        (view_after, view_before)
                    } else {
                        (view_before, view_after)
                    };
                    let replay = crate::app::tag_undo::TagReplay {
                        from,
                        to,
                        keeps_positions: *keeps_positions,
                        moves,
                        undo: before,
                    };
                    self.restore_tag_view_refs(replay, cx);
                    self.load_tag_manager_items();
                }
                Some(note)
            }
            Err(err) => {
                self.set_error(format!("History action failed: {err:#}"), cx);
                None
            }
        }
    }

    pub(crate) fn refresh_after_history(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = self.grid_state.as_ref() {
            let updated_selected = self
                .selected_item
                .as_ref()
                .and_then(|item| state.engine.get_item_by_id(item.id));
            if let Some(item) = updated_selected {
                self.set_selected_from_catalog(item);
            }
        }
        // Reloads the metadata maps too; undoing a merge also drops the
        // alias it added, which this reloads with the counts.
        self.refresh_album_counts();
        // Covers both a single item and a multi-selection (per-tag counts).
        self.refresh_selected_tags();
        // Batch labels and mixed-value summaries read the refreshed maps.
        self.update_batch_summary();
        cx.notify();
    }
}

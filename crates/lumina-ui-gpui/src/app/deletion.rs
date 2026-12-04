use gpui::*;
use lumina_core::{DeletionTarget, MediaId, MediaType, SystemAlbum};

use crate::app::types::{DeleteConfirmState, DeleteIntent};
use crate::app::undo::UndoAction;
use crate::app::LuminaApp;
use crate::views::sidebar::AlbumSelection;

impl LuminaApp {
    pub fn trash_or_restore_selected(&mut self, cx: &mut Context<Self>) {
        if self.delete_busy(cx) {
            return;
        }
        let Some(item) = self.selected_item.clone() else {
            return;
        };
        let new_trashed = !item.is_trashed;
        let result = if let Some(ref state) = self.grid_state {
            state.engine.set_trashed(item.id, new_trashed)
        } else {
            Ok(())
        };
        match result {
            Ok(()) => {
                if let Some(ref mut current) = self.selected_item {
                    current.is_trashed = new_trashed;
                }
                self.push_undo(UndoAction::Trashed {
                    changes: vec![(item.id, item.is_trashed, new_trashed)],
                });
                self.refresh_album_counts();
                let closed_pip = new_trashed && self.close_pip_for_removed(&[item.id], cx);
                self.show_undo_toast(
                    match (new_trashed, closed_pip) {
                        (true, true) => "Moved to Trash · Picture-in-Picture closed",
                        (true, false) => "Moved to Trash",
                        _ => "Restored from Trash",
                    },
                    cx,
                );
                if let Some(idx) = self.selected_index {
                    self.select_index(idx, cx);
                } else {
                    cx.notify();
                }
            }
            Err(err) => self.set_error(format!("Could not update Trash: {err:#}"), cx),
        }
    }

    pub fn batch_trash_or_restore(&mut self, cx: &mut Context<Self>) {
        if self.delete_busy(cx) {
            return;
        }
        let items = self.get_selected_items();
        if items.is_empty() {
            return;
        }
        let is_trash_view = self.selection == AlbumSelection::Trash;
        let new_trashed = !is_trash_view;
        let ids: Vec<MediaId> = items.iter().map(|i| i.id).collect();
        let changes: Vec<(MediaId, bool, bool)> = items
            .iter()
            .map(|item| (item.id, item.is_trashed, new_trashed))
            .collect();
        self.apply_trash(ids, changes, new_trashed, cx);
    }

    /// Moves `ids` in or out of the Trash in one write, with one undo step
    /// (`changes` holds each item's before/after), then clears the selection.
    pub(crate) fn apply_trash(
        &mut self,
        ids: Vec<MediaId>,
        changes: Vec<(MediaId, bool, bool)>,
        new_trashed: bool,
        cx: &mut Context<Self>,
    ) {
        let result = if let Some(ref state) = self.grid_state {
            state.engine.batch_set_trashed(&ids, new_trashed)
        } else {
            Ok(())
        };
        if let Err(err) = result {
            self.set_error(format!("Could not update Trash: {err:#}"), cx);
            return;
        }
        self.push_undo(UndoAction::Trashed { changes });
        let closed_pip = new_trashed && self.close_pip_for_removed(&ids, cx);
        let message = match (new_trashed, closed_pip) {
            (true, true) => format!(
                "Moved {} to Trash · Picture-in-Picture closed",
                crate::i18n::plural("header.items", ids.len())
            ),
            (true, false) => format!(
                "Moved {} to Trash",
                crate::i18n::plural("header.items", ids.len())
            ),
            _ => format!(
                "Restored {}",
                crate::i18n::plural("header.items", ids.len())
            ),
        };
        self.set_last_action(message.clone());
        self.refresh_album_counts();
        self.show_undo_toast(message, cx);
        self.clear_selection(cx);
    }

    /// True (and says so) while a permanent delete still runs: a restore or
    /// a second delete meanwhile could act on the items it is removing.
    pub(crate) fn delete_busy(&mut self, cx: &mut Context<Self>) -> bool {
        if self.delete_in_flight {
            self.show_toast(
                "Lumina is still deleting. Try again when it finishes.".to_string(),
                cx,
            );
        }
        self.delete_in_flight
    }

    pub fn prompt_empty_trash(&mut self, cx: &mut Context<Self>) {
        if self.delete_busy(cx) {
            return;
        }
        let count = self
            .grid_state
            .as_ref()
            .map(|s| {
                s.engine
                    .query_system_album_count(SystemAlbum::RecentlyDeleted)
            })
            .unwrap_or(0);
        if count == 0 {
            return;
        }
        self.delete_confirm_state = Some(DeleteConfirmState {
            intent: DeleteIntent::EmptyTrash,
            target: DeletionTarget::SystemTrash,
            item_ids: Vec::new(),
            item_count: count,
            permanent_acknowledged: false,
            photos: 0,
            videos: 0,
            total_bytes: 0,
            preview_ids: Vec::new(),
            show_more_options: false,
        });
        cx.notify();
    }

    /// Every delete (⌫, menu, dock, inspector) asks first (v3). Move to
    /// Trash is preselected, so ⌫ then ↵ stays a two-key, undoable delete.
    pub fn prompt_delete_selected(&mut self, cx: &mut Context<Self>) {
        if self.delete_busy(cx) {
            return;
        }
        let items = self.get_selected_items();
        if items.is_empty() {
            return;
        }
        let ids: Vec<MediaId> = items.iter().map(|i| i.id).collect();
        let videos = items
            .iter()
            .filter(|i| i.media_type == MediaType::Video)
            .count();
        self.delete_confirm_state = Some(DeleteConfirmState {
            intent: if self.selection == AlbumSelection::Trash {
                DeleteIntent::DeleteSelected
            } else {
                DeleteIntent::LibrarySelection
            },
            target: DeletionTarget::SystemTrash,
            item_count: ids.len(),
            preview_ids: ids.iter().take(3).copied().collect(),
            item_ids: ids,
            permanent_acknowledged: false,
            photos: items.len() - videos,
            videos,
            total_bytes: items.iter().map(|i| i.file_size).sum(),
            show_more_options: false,
        });
        cx.notify();
    }

    /// ↑/↓ in the dialog: previous/next option.
    pub fn step_delete_target(&mut self, delta: isize, cx: &mut Context<Self>) {
        const ORDER: [DeletionTarget; 3] = [
            DeletionTarget::SystemTrash,
            DeletionTarget::CatalogOnly,
            DeletionTarget::PermanentDisk,
        ];
        let Some(current) = self.delete_confirm_state.as_ref().map(|st| st.target) else {
            return;
        };
        let index = ORDER.iter().position(|t| *t == current).unwrap_or(0) as isize;
        let next = ORDER[(index + delta).clamp(0, ORDER.len() as isize - 1) as usize];
        self.set_delete_target(next, cx);
    }

    pub fn close_delete_modal(&mut self, cx: &mut Context<Self>) {
        self.delete_confirm_state = None;
        cx.notify();
    }

    pub fn toggle_delete_more_options(&mut self, cx: &mut Context<Self>) {
        if let Some(ref mut st) = self.delete_confirm_state {
            st.show_more_options = !st.show_more_options;
            cx.notify();
        }
    }

    pub fn set_delete_target(&mut self, target: DeletionTarget, cx: &mut Context<Self>) {
        if let Some(ref mut st) = self.delete_confirm_state {
            if target != DeletionTarget::SystemTrash {
                st.show_more_options = true;
            }
            st.target = target;
            st.permanent_acknowledged = false;
            cx.notify();
        }
    }

    pub fn toggle_delete_permanent_acknowledged(&mut self, cx: &mut Context<Self>) {
        if let Some(ref mut st) = self.delete_confirm_state {
            st.permanent_acknowledged = !st.permanent_acknowledged;
            cx.notify();
        }
    }

    pub fn execute_confirmed_deletion(&mut self, cx: &mut Context<Self>) {
        // Permanent deletion needs the acknowledgement; until then Enter does
        // nothing and the dialog stays open.
        if self.delete_confirm_state.as_ref().is_some_and(|st| {
            st.target == DeletionTarget::PermanentDisk && !st.permanent_acknowledged
        }) {
            return;
        }
        // From the library, Move to Trash is the soft, undoable trash.
        // One item keeps the grid index so ⌫↵ walks forward through the grid.
        if let Some(st) = self.delete_confirm_state.as_ref().filter(|st| {
            st.intent == DeleteIntent::LibrarySelection && st.target == DeletionTarget::SystemTrash
        }) {
            let ids = st.item_ids.clone();
            self.delete_confirm_state = None;
            // The dialog named these items. The selection is positions, which
            // a scan or watcher batch may have moved or cleared since, so
            // only the still-shown single item takes the selection path.
            let shown = self.selected_item.as_ref().map(|item| item.id);
            if ids.len() == 1 && shown == ids.first().copied() {
                self.trash_or_restore_selected(cx);
            } else if !self.delete_busy(cx) {
                // Read the before-state for undo: a search can list items
                // that are already trashed.
                let rows = match self.grid_state.as_ref() {
                    Some(state) => state.engine.catalog().get_items_by_ids(&ids),
                    None => return,
                };
                match rows {
                    Ok(rows) => {
                        let changes = rows
                            .iter()
                            .map(|item| (item.id, item.is_trashed, true))
                            .collect();
                        self.apply_trash(ids, changes, true, cx);
                    }
                    Err(err) => self.set_error(format!("Could not update Trash: {err:#}"), cx),
                }
            }
            return;
        }
        // Delete Rejected… trashes its ids (never trashed: the lookup leaves
        // trashed items out), not whatever the grid has selected.
        if let Some(st) = self.delete_confirm_state.as_ref().filter(|st| {
            st.intent == DeleteIntent::Rejected && st.target == DeletionTarget::SystemTrash
        }) {
            let ids = st.item_ids.clone();
            let changes = ids.iter().map(|id| (*id, false, true)).collect();
            self.delete_confirm_state = None;
            self.apply_trash(ids, changes, true, cx);
            return;
        }
        if let Some(st) = self.delete_confirm_state.take() {
            // Emptying the Trash removes a trashed video playing in PiP.
            let removed_pip: Vec<MediaId> = match st.intent {
                DeleteIntent::DeleteSelected
                | DeleteIntent::LibrarySelection
                | DeleteIntent::Rejected => st.item_ids.clone(),
                DeleteIntent::EmptyTrash => self
                    .video
                    .item
                    .as_ref()
                    .filter(|_| self.video.in_pip)
                    .and_then(|item| {
                        let state = self.grid_state.as_ref()?;
                        state.engine.get_item_by_id(item.id)
                    })
                    .filter(|item| item.is_trashed)
                    .map(|item| vec![item.id])
                    .unwrap_or_default(),
            };
            let Some(engine) = self.grid_state.as_ref().map(|state| state.engine.clone()) else {
                return;
            };
            // Off the UI thread: each file goes through the disk (or the
            // Finder for the Trash), which takes minutes for a big Trash.
            let library = self.library_generation;
            self.delete_in_flight = true;
            let (intent, target, ids) = (st.intent, st.target, st.item_ids.clone());
            let task = cx.background_executor().spawn(async move {
                match intent {
                    DeleteIntent::EmptyTrash => engine.empty_trash(target).map(|_| ()),
                    DeleteIntent::DeleteSelected
                    | DeleteIntent::LibrarySelection
                    | DeleteIntent::Rejected => {
                        engine.permanently_delete_items(&ids, target).map(|_| ())
                    }
                }
            });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                let _ = this.update(cx, |app, cx| {
                    app.delete_in_flight = false;
                    // Another library opened meanwhile: its state is not ours.
                    if app.library_generation != library {
                        if let Err(err) = &result {
                            log::warn!("delete in a closed library failed: {err:#}");
                        }
                        return;
                    }
                    app.finish_confirmed_deletion(st, removed_pip, result, cx);
                });
            })
            .detach();
        }
    }

    /// Reports a finished permanent delete or Empty Trash. The engine already
    /// sent the removed ids, so the grid drops them through its events.
    fn finish_confirmed_deletion(
        &mut self,
        st: DeleteConfirmState,
        removed_pip: Vec<MediaId>,
        result: anyhow::Result<()>,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = result {
            self.set_error(format!("Could not delete: {err:#}"), cx);
            self.refresh_album_counts_soon(cx);
            return;
        }
        let closed_pip = self.close_pip_for_removed(&removed_pip, cx);
        let mut message = match st.intent {
            DeleteIntent::EmptyTrash => "Trash emptied".to_string(),
            _ if st.target == DeletionTarget::CatalogOnly => {
                format!(
                    "Removed {} from Lumina",
                    crate::i18n::plural("header.items", st.item_ids.len())
                )
            }
            DeleteIntent::DeleteSelected
            | DeleteIntent::LibrarySelection
            | DeleteIntent::Rejected => {
                format!(
                    "Permanently deleted {}",
                    crate::i18n::plural("header.items", st.item_ids.len())
                )
            }
        };
        if closed_pip {
            message.push_str(" · Picture-in-Picture closed");
            self.show_toast(message.clone(), cx);
        }
        self.set_last_action(message);
        self.refresh_album_counts_soon(cx);
        if self.is_fullscreen_viewer {
            self.close_viewer(cx);
        }
        self.clear_selection(cx);
    }

    pub fn restore_all_trash(&mut self, cx: &mut Context<Self>) {
        if self.delete_busy(cx) {
            return;
        }
        let Some(result) = self
            .grid_state
            .as_ref()
            .map(|state| state.engine.restore_all_trash())
        else {
            return;
        };
        match result {
            Ok(n) => self.show_toast(
                format!("Restored {}", crate::i18n::plural("header.items", n)),
                cx,
            ),
            // Restoring everything is idempotent, so Retry is safe here.
            Err(err) => self.set_error_with_retry(
                format!("Could not restore items: {err:#}"),
                Self::restore_all_trash,
                cx,
            ),
        }
        self.refresh_album_counts();
        self.clear_selection(cx);
    }

    pub fn restore_selected_trash(&mut self, cx: &mut Context<Self>) {
        if self.delete_busy(cx) {
            return;
        }
        let items = self.get_selected_items();
        if items.is_empty() {
            return;
        }
        let ids: Vec<MediaId> = items.iter().map(|i| i.id).collect();
        let changes: Vec<(MediaId, bool, bool)> =
            items.iter().map(|item| (item.id, true, false)).collect();
        let result = if let Some(ref state) = self.grid_state {
            state.engine.restore_trashed_items(&ids).map(|_| ())
        } else {
            Ok(())
        };
        if let Err(err) = result {
            // No Retry: it would act on whatever is selected by then.
            self.set_error(format!("Could not restore items: {err:#}"), cx);
            return;
        }
        self.push_undo(UndoAction::Trashed { changes });
        let message = format!(
            "Restored {}",
            crate::i18n::plural("header.items", ids.len())
        );
        self.set_last_action(message.clone());
        self.refresh_album_counts();
        self.show_undo_toast(message, cx);
        self.clear_selection(cx);
    }
}

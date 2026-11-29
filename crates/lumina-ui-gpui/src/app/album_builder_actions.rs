use gpui::*;
use lumina_core::text::{clean_text, MAX_NAME_CHARS};
use lumina_core::{
    DraftPreviewRequest, MatchMode, RuleField, RuleOperator, RuleValue, SmartAlbum,
    SmartAlbumGroup, SmartAlbumRule,
};

use crate::app::smart_draft::{
    normalize_smart_album_icon, preset_rows, rules_from_rows, smart_album_presets, DraftFocus,
    DraftGroup, DraftRow,
};
use crate::app::undo::UndoAction;
use crate::app::LuminaApp;
use crate::views::sidebar::AlbumSelection;

/// Thumbnails in the builder's preview strip.
const PREVIEW_LIMIT: usize = 8;

/// What the builder opens with: a saved album, a saved search or tag, or
/// a blank sheet.
struct DraftSeed<'a> {
    title: String,
    icon_name: &'a str,
    match_mode: MatchMode,
    rules: &'a [SmartAlbumRule],
    sub_group: Option<&'a SmartAlbumGroup>,
}

impl<'a> DraftSeed<'a> {
    /// A new album matching one rule (Save Search, Save Tag as Smart Album).
    fn one_rule(title: String, icon_name: &'a str, rule: &'a SmartAlbumRule) -> Self {
        Self {
            title,
            icon_name,
            match_mode: MatchMode::All,
            rules: std::slice::from_ref(rule),
            sub_group: None,
        }
    }
}

impl LuminaApp {
    /// New Smart Album… (⌥⌘N): an empty sheet with one "Favorite is Yes" row.
    pub fn open_album_builder(&mut self, cx: &mut Context<Self>) {
        let seed = DraftSeed {
            title: String::new(),
            icon_name: "sparkles",
            match_mode: MatchMode::All,
            rules: &[],
            sub_group: None,
        };
        self.open_draft(None, seed, cx);
    }

    /// Edit Smart Album…: the sheet prefilled with a saved album.
    pub fn open_album_builder_for_edit(&mut self, album: SmartAlbum, cx: &mut Context<Self>) {
        let pinned = album.pinned;
        let seed = DraftSeed {
            title: album.title,
            icon_name: &album.icon_name,
            match_mode: album.match_mode,
            rules: &album.rules,
            sub_group: album.sub_group.as_ref(),
        };
        self.open_draft(Some(album.id), seed, cx);
        self.album_draft.pin = pinned;
        self.album_draft.pinned_before = pinned;
    }

    /// Edits the smart album shown in the grid, or the focused card on the
    /// Albums overview; a toast elsewhere.
    pub fn edit_selected_smart_album(&mut self, cx: &mut Context<Self>) {
        let album = self
            .palette_smart_album()
            .and_then(|id| self.smart_album(id).cloned());
        match album {
            Some(album) => self.open_album_builder_for_edit(album, cx),
            None => self.show_warning_toast("Open a smart album to edit it", cx),
        }
    }

    /// The keyboard path to the sidebar ×: asks before deleting the open
    /// smart album, or the focused card on the Albums overview.
    pub fn delete_selected_smart_album(&mut self, cx: &mut Context<Self>) {
        match self.palette_smart_album() {
            Some(id) => self.prompt_delete_smart_album(id, cx),
            None => self.show_warning_toast("Open a smart album to delete it", cx),
        }
    }

    /// Save Search as Smart Album…: the builder prefilled with one rule that
    /// holds the search text as typed, titled with the query. The sheet's OK
    /// saves it; compile errors show in its footer.
    pub fn save_current_search_as_album(&mut self, cx: &mut Context<Self>) {
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            self.show_warning_toast("Type a search to save it", cx);
            return;
        }
        let rule = SmartAlbumRule {
            field: RuleField::Query,
            operator: RuleOperator::Equals,
            value: RuleValue::Text(query.clone()),
        };
        let title = saved_search_title(&query);
        self.open_draft(None, DraftSeed::one_rule(title, "search", &rule), cx);
    }

    /// Save as Smart Album (Tags page ORGANISE row, row `…` menu, ⌘K "Save
    /// Tag as Smart Album"): the builder prefilled with one Tag-is-`<path>`
    /// rule (which covers the keywords below it), titled with the last
    /// segment. The sheet takes the keys, so the page's prompts and menus
    /// close first.
    pub fn save_command_keyword_as_album(&mut self, cx: &mut Context<Self>) {
        let Some(tag) = self.command_keyword() else {
            return;
        };
        self.cancel_tag_manager_prompts();
        self.tag_manager.close_popovers();
        let title = tag.rsplit('/').next().unwrap_or(&tag).to_string();
        let rule = SmartAlbumRule {
            field: RuleField::Tag,
            operator: RuleOperator::Equals,
            value: RuleValue::Text(tag),
        };
        self.open_draft(None, DraftSeed::one_rule(title, "tag", &rule), cx);
    }

    /// Opens the builder on `seed`; `editing` is the saved album it edits.
    fn open_draft(&mut self, editing: Option<i64>, seed: DraftSeed, cx: &mut Context<Self>) {
        let DraftSeed {
            title,
            icon_name,
            match_mode,
            rules,
            sub_group,
        } = seed;
        // Settings covers the window: the sheet would open unseen under it.
        if self.preferences_open {
            return;
        }
        let rows: Vec<DraftRow> = rules.iter().map(DraftRow::from_rule).collect();
        let cameras = self.grid_state.as_ref().map_or_else(Vec::new, |state| {
            state.engine.distinct_cameras().unwrap_or_else(|err| {
                log::warn!("the library's cameras could not be listed: {err:#}");
                Vec::new()
            })
        });
        let cameras = crate::app::smart_draft::camera_groups(&cameras);
        let expand_rows = |rows: Vec<DraftRow>| -> Vec<DraftRow> {
            rows.into_iter()
                .map(|mut row| {
                    row.expand_camera(&cameras);
                    row
                })
                .collect()
        };
        let rows = expand_rows(rows);
        let sub_group = sub_group.map(|g| {
            let mut draft_g = DraftGroup::from_group(g);
            draft_g.rows = expand_rows(draft_g.rows);
            draft_g
        });
        let draft = &mut self.album_draft;
        draft.cameras = cameras;
        draft.modal_open = true;
        draft.editing_album_id = editing;
        draft.icon_name = normalize_smart_album_icon(icon_name);
        draft.album_title = title;
        draft.match_mode = match_mode;
        draft.active_preset = None;
        // Only a new album starts with a row; a saved zero-rule album must
        // reopen empty, or OK would narrow "every item" to favourites.
        draft.rows = if rows.is_empty() && sub_group.is_none() && editing.is_none() {
            vec![DraftRow::new(RuleField::IsFavorite)]
        } else {
            rows
        };
        draft.sub_group = sub_group;
        draft.focus_on(DraftFocus::Title);
        draft.popup = None;
        draft.pin = false;
        draft.pinned_before = false;
        // A reopened builder starts at the first condition.
        draft.scroll = gpui::ScrollHandle::new();
        // Another album's matches must not show while this one's load.
        draft.match_count = None;
        draft.rule_counts.clear();
        draft.sub_group_count = None;
        draft.sub_group_rule_counts.clear();
        draft.preview.clear();
        self.refresh_draft_preview(cx);
        cx.notify();
    }

    pub fn close_album_builder(&mut self, cx: &mut Context<Self>) {
        self.album_draft.modal_open = false;
        self.album_draft.editing_album_id = None;
        self.album_draft.popup = None;
        self.album_draft.preview.clear();
        cx.notify();
    }

    /// Asks before deleting a smart album; see [`Self::confirm_delete_smart_album`].
    pub fn prompt_delete_smart_album(&mut self, album_id: i64, cx: &mut Context<Self>) {
        self.album_draft.confirm_delete = Some(album_id);
        cx.notify();
    }

    pub fn cancel_delete_smart_album(&mut self, cx: &mut Context<Self>) {
        self.album_draft.confirm_delete = None;
        cx.notify();
    }

    /// Deletes the album the open confirmation asks about.
    pub fn confirm_delete_smart_album(&mut self, cx: &mut Context<Self>) {
        if let Some(album_id) = self.album_draft.confirm_delete.take() {
            self.delete_smart_album(album_id, cx);
        }
    }

    /// Deletes a user smart album (metadata only; no media is touched). The
    /// toast offers Undo (⌘Z restores it).
    pub fn delete_smart_album(&mut self, album_id: i64, cx: &mut Context<Self>) {
        let deleted = self
            .user_smart_albums
            .iter()
            .find(|a| a.id == album_id)
            .cloned();
        let result = if let Some(ref state) = self.grid_state {
            state.engine.delete_smart_album(album_id)
        } else {
            Ok(false)
        };
        match result {
            Ok(true) => {
                if self.selection == AlbumSelection::User(album_id) {
                    self.selection = AlbumSelection::AllLibrary;
                    self.clear_selection(cx);
                }
                self.refresh_album_counts();
                self.set_last_action("Deleted smart album");
                if let Some(album) = deleted {
                    self.push_undo(UndoAction::SmartAlbumDeleted { album });
                    self.show_undo_toast("Deleted smart album", cx);
                } else {
                    self.show_toast("Deleted smart album", cx);
                }
                cx.notify();
            }
            Ok(false) => self.set_error("Smart album not found", cx),
            Err(err) => self.set_error(format!("Could not delete smart album: {err:#}"), cx),
        }
    }

    /// Every top-level row as a core rule, or `None` while any row is invalid.
    pub fn draft_rules(&self) -> Option<Vec<SmartAlbumRule>> {
        rules_from_rows(&self.album_draft.rows)
    }

    /// The nested sub-group as a core group, or `None` if invalid. Outer `None`
    /// means no sub-group is present; inner `None` means invalid sub-group.
    pub fn draft_sub_group(&self) -> Option<Option<SmartAlbumGroup>> {
        match &self.album_draft.sub_group {
            None => Some(None),
            Some(group) => group.to_group().map(Some),
        }
    }

    /// Applies one of the curated preset recipes to the current draft.
    pub fn apply_draft_preset(&mut self, index: usize, cx: &mut Context<Self>) {
        let presets = smart_album_presets();
        let Some(preset) = presets.get(index) else {
            return;
        };
        let draft = &mut self.album_draft;
        let previous_default = draft
            .active_preset
            .and_then(|id| presets.iter().find(|p| p.id == id))
            .map(|p| p.default_title);
        if draft.album_title.trim().is_empty()
            || previous_default.is_some_and(|t| draft.album_title == t)
        {
            draft.album_title = preset.default_title.to_string();
        }
        draft.icon_name = preset.icon_name.to_string();
        draft.match_mode = preset.match_mode;
        draft.rows = preset_rows(preset);
        draft.sub_group = None;
        draft.active_preset = Some(preset.id);
        draft.popup = None;
        draft.focus_on(DraftFocus::Preset(index));
        self.refresh_draft_preview(cx);
        cx.notify();
    }

    /// Re-runs the count, per-rule counts, and preview queries in the
    /// background. Called after a rule changes, never from render.
    pub fn refresh_draft_preview(&mut self, cx: &mut Context<Self>) {
        let draft = &mut self.album_draft;
        draft.preview_epoch += 1;
        let epoch = draft.preview_epoch;
        draft.problem = None;
        let Some(engine) = self.grid_state.as_ref().map(|s| s.engine.clone()) else {
            draft.match_count = None;
            draft.rule_counts.clear();
            draft.sub_group_count = None;
            draft.sub_group_rule_counts.clear();
            draft.preview.clear();
            return;
        };

        let req = DraftPreviewRequest {
            match_mode: draft.match_mode,
            rules: draft.rows.iter().map(DraftRow::to_rule).collect(),
            sub_group: draft
                .sub_group
                .as_ref()
                .map(|g| (g.match_mode, g.rows.iter().map(DraftRow::to_rule).collect())),
            limit: PREVIEW_LIMIT,
        };
        let all_rows_valid = req.rules.iter().all(Option::is_some)
            && req
                .sub_group
                .as_ref()
                .is_none_or(|(_, r)| !r.is_empty() && r.iter().all(Option::is_some));

        if all_rows_valid {
            let valid_rules: Vec<SmartAlbumRule> =
                req.rules.iter().filter_map(Clone::clone).collect();
            let valid_group = req.sub_group.as_ref().map(|(mode, rows)| SmartAlbumGroup {
                match_mode: *mode,
                rules: rows.iter().filter_map(Clone::clone).collect(),
            });
            let album = SmartAlbum::new(String::new(), String::new(), req.match_mode, valid_rules)
                .with_sub_group(valid_group);
            if let Err(err) = album.build_sql() {
                draft.match_count = None;
                draft.preview.clear();
                draft.problem = Some(err.to_string());
                return;
            }
        }

        let library = self.library_generation;
        let task = cx
            .background_executor()
            .spawn(async move { engine.preview_smart_album_draft(&req) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                let draft = &mut app.album_draft;
                if draft.preview_epoch == epoch && app.library_generation == library {
                    draft.rule_counts = result.rule_counts;
                    draft.sub_group_count = result.sub_group_count;
                    draft.sub_group_rule_counts = result.sub_group_rule_counts;
                    match result.total {
                        Ok(count) => {
                            draft.match_count = Some(count);
                            draft.preview = result.items;
                            draft.problem = None;
                        }
                        Err(err) => {
                            draft.match_count = None;
                            draft.preview.clear();
                            if all_rows_valid {
                                draft.problem = Some(err.to_string());
                            }
                        }
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// OK: saves when every row (and optional sub-group) is valid, then shows
    /// the album.
    pub fn save_draft_smart_album(&mut self, cx: &mut Context<Self>) {
        let Some(rules) = self.draft_rules() else {
            return;
        };
        let Some(sub_group) = self.draft_sub_group() else {
            return;
        };
        if self.album_draft.problem.is_some() {
            return;
        }
        let title = match clean_text(&self.album_draft.album_title, MAX_NAME_CHARS).as_str() {
            "" => "Untitled Smart Album".to_string(),
            title => title.to_string(),
        };
        let editing_id = self.album_draft.editing_album_id;
        let mode = self.album_draft.match_mode;
        let icon = self.album_draft.icon_name.clone();
        let Some(state) = self.grid_state.as_ref() else {
            return;
        };
        let result = match editing_id {
            Some(id) => state
                .engine
                .update_smart_album_with_group(id, &title, &icon, mode, &rules, sub_group.as_ref())
                .map(|_| id),
            None => state
                .engine
                .create_smart_album_with_group(&title, &icon, mode, &rules, sub_group.as_ref())
                .map(|album| album.id),
        };

        match result {
            Ok(album_id) => {
                let pin = self.album_draft.pin;
                let pin_changed = pin != self.album_draft.pinned_before;
                self.close_album_builder(cx);
                // Pinned after the save: a failed pin is in the error banner
                // and the album stays, saved but with its old pin (the
                // sidebar reloads it from the catalog below).
                let pin_ok = !pin_changed || {
                    let action = if pin {
                        "album.pin_failed"
                    } else {
                        "album.unpin_failed"
                    };
                    self.album_write(action, |e| e.set_smart_album_pinned(album_id, pin), cx)
                        .is_some()
                };
                self.refresh_album_counts();
                self.select_album(AlbumSelection::User(album_id), cx);
                let message = if editing_id.is_some() {
                    format!("Updated smart album \"{}\"", title)
                } else {
                    format!("Created smart album \"{}\"", title)
                };
                self.set_last_action(message.clone());
                // A failed pin shows only its error, not a success beside it.
                if pin_ok {
                    self.show_toast(message, cx);
                }
            }
            Err(err) => self.set_error(format!("Could not save smart album: {err:#}"), cx),
        }
    }
}

/// Longest default title for a saved search, in characters.
const SAVED_SEARCH_TITLE_CHARS: usize = 60;

/// The default title for a saved search: the query, trimmed and cut to at
/// most 60 characters (never inside a character).
pub(crate) fn saved_search_title(query: &str) -> String {
    query
        .trim()
        .chars()
        .take(SAVED_SEARCH_TITLE_CHARS)
        .collect()
}

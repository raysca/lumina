//! Smart album builder: keyboard focus, option popups, the rating stars,
//! icon picker, and adding or removing condition rows or the nested sub-group.

use gpui::*;
use lumina_core::{MatchMode, RuleField};

use crate::app::smart_draft::{
    field_label, focus_order_for_draft, operator_label, operators, smart_album_presets, DraftFocus,
    DraftGroup, DraftPopup, DraftRow, ValueKind, FIELDS, SMART_ALBUM_ICONS, UNITS,
};
use crate::app::LuminaApp;

/// Which row list a focus target addresses (top-level or nested sub-group).
#[derive(Clone, Copy)]
enum RowSlot {
    Top(usize),
    Group(usize),
}

impl RowSlot {
    fn from_focus(focus: DraftFocus) -> Option<Self> {
        match focus {
            DraftFocus::Field(i)
            | DraftFocus::Operator(i)
            | DraftFocus::Value(i)
            | DraftFocus::Unit(i) => Some(Self::Top(i)),
            DraftFocus::GroupField(i)
            | DraftFocus::GroupOperator(i)
            | DraftFocus::GroupValue(i)
            | DraftFocus::GroupUnit(i) => Some(Self::Group(i)),
            _ => None,
        }
    }

    fn value_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Value(i),
            Self::Group(i) => DraftFocus::GroupValue(i),
        }
    }
}

impl LuminaApp {
    fn draft_row(&self, slot: RowSlot) -> Option<&DraftRow> {
        match slot {
            RowSlot::Top(i) => self.album_draft.rows.get(i),
            RowSlot::Group(i) => self
                .album_draft
                .sub_group
                .as_ref()
                .and_then(|g| g.rows.get(i)),
        }
    }

    fn draft_row_mut(&mut self, slot: RowSlot) -> Option<&mut DraftRow> {
        match slot {
            RowSlot::Top(i) => self.album_draft.rows.get_mut(i),
            RowSlot::Group(i) => self
                .album_draft
                .sub_group
                .as_mut()
                .and_then(|g| g.rows.get_mut(i)),
        }
    }

    pub fn set_draft_focus(&mut self, focus: DraftFocus, cx: &mut Context<Self>) {
        self.album_draft.focus_on(focus);
        self.album_draft.popup = None;
        self.reveal_draft_focus();
        cx.notify();
    }

    /// Selects a smart album icon from the icon popover and closes it.
    pub fn set_draft_icon(&mut self, icon_name: &str, cx: &mut Context<Self>) {
        self.album_draft.icon_name = icon_name.to_string();
        self.album_draft.active_preset = None;
        self.album_draft.popup = None;
        self.album_draft.focus_on(DraftFocus::Icon);
        cx.notify();
    }

    /// Scrolls the focused control's row into the conditions list's view.
    /// The list's children are the top-level rows in order, then the nested
    /// sub-group as one child.
    fn reveal_draft_focus(&self) {
        let draft = &self.album_draft;
        // A nested row by its own bounds: scrolling to the whole sub-group
        // shows only its top when it is taller than the list.
        if draft
            .focus
            .group_row()
            .is_some_and(|i| self.reveal_group_row(i))
        {
            return;
        }
        if let Some(child) = draft.focus.list_child(draft.rows.len()) {
            draft.scroll.scroll_to_item(child);
        }
    }

    /// Scrolls the least that shows nested row `i` (laid out last frame);
    /// false before it has been laid out.
    fn reveal_group_row(&self, i: usize) -> bool {
        let scroll = &self.album_draft.scroll;
        let Some(row) = self.album_draft.group_row_bounds.borrow().get(i).copied() else {
            return false;
        };
        let view = scroll.bounds();
        let mut offset = scroll.offset();
        if row.top() < view.top() {
            offset.y += view.top() - row.top();
        } else if row.bottom() > view.bottom() {
            offset.y -= row.bottom() - view.bottom();
        }
        offset.y = offset.y.clamp(-scroll.max_offset().y, px(0.0));
        scroll.set_offset(offset);
        true
    }

    /// Labels for the popup that `target` opens; empty when it has none.
    pub fn draft_popup_options(&self, target: DraftFocus) -> Vec<String> {
        let to_strings = |labels: &[&str]| labels.iter().map(|s| s.to_string()).collect();
        match target {
            DraftFocus::Icon => SMART_ALBUM_ICONS
                .iter()
                .map(|(_, label, _)| (*label).to_string())
                .collect(),
            DraftFocus::Match | DraftFocus::GroupMatch => to_strings(&["all", "any"]),
            DraftFocus::Field(_) | DraftFocus::GroupField(_) => {
                FIELDS.iter().map(|f| field_label(f).to_string()).collect()
            }
            DraftFocus::Operator(_) | DraftFocus::GroupOperator(_) => RowSlot::from_focus(target)
                .and_then(|slot| self.draft_row(slot))
                .map_or_else(Vec::new, |row| {
                    operators(&row.field)
                        .iter()
                        .map(|op| operator_label(&row.field, op).to_string())
                        .collect()
                }),
            DraftFocus::Value(_) | DraftFocus::GroupValue(_) => {
                let Some(row) = RowSlot::from_focus(target).and_then(|s| self.draft_row(s)) else {
                    return Vec::new();
                };
                if row.field == RuleField::Rating {
                    return Vec::new();
                }
                match row.kind() {
                    ValueKind::Choice(options) => {
                        options.iter().map(|(_, label)| label.to_string()).collect()
                    }
                    ValueKind::Tags => self
                        .library_tag_counts
                        .iter()
                        .map(|(tag, _)| tag.clone())
                        .collect(),
                    // The tags not chosen yet; picking one adds a chip.
                    ValueKind::TagList => self
                        .library_tag_counts
                        .iter()
                        .map(|(tag, _)| tag.clone())
                        .filter(|tag| !row.list.contains(tag))
                        .collect(),
                    ValueKind::Camera => self
                        .album_draft
                        .cameras
                        .iter()
                        .map(|(name, _)| name.clone())
                        .collect(),
                    _ => Vec::new(),
                }
            }
            DraftFocus::Unit(_) | DraftFocus::GroupUnit(_) => {
                UNITS.iter().map(|(_, l)| l.to_string()).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Index of the current value in `target`'s popup, for the highlight.
    fn draft_popup_current(&self, target: DraftFocus) -> usize {
        let position = match target {
            DraftFocus::Icon => SMART_ALBUM_ICONS
                .iter()
                .position(|(id, _, _)| *id == self.album_draft.icon_name),
            DraftFocus::Match => Some((self.album_draft.match_mode == MatchMode::Any) as usize),
            DraftFocus::GroupMatch => self
                .album_draft
                .sub_group
                .as_ref()
                .map(|g| (g.match_mode == MatchMode::Any) as usize),
            DraftFocus::Field(_) | DraftFocus::GroupField(_) => RowSlot::from_focus(target)
                .and_then(|s| self.draft_row(s))
                .and_then(|row| FIELDS.iter().position(|f| *f == row.field)),
            DraftFocus::Operator(_) | DraftFocus::GroupOperator(_) => RowSlot::from_focus(target)
                .and_then(|s| self.draft_row(s))
                .and_then(|row| {
                    operators(&row.field)
                        .iter()
                        .position(|o| *o == row.operator)
                }),
            DraftFocus::Value(_) | DraftFocus::GroupValue(_) => RowSlot::from_focus(target)
                .and_then(|s| self.draft_row(s))
                .and_then(|row| match row.kind() {
                    ValueKind::Choice(options) => options.iter().position(|(k, _)| *k == row.text),
                    ValueKind::Camera => self.album_draft.cameras.iter().position(|(_, pairs)| {
                        pairs.chunks(2).any(|p| row.list.get(..2) == Some(p))
                    }),
                    _ => self
                        .library_tag_counts
                        .iter()
                        .position(|(tag, _)| *tag == row.text),
                }),
            DraftFocus::Unit(_) | DraftFocus::GroupUnit(_) => RowSlot::from_focus(target)
                .and_then(|s| self.draft_row(s))
                .and_then(|row| UNITS.iter().position(|(u, _)| *u == row.unit)),
            _ => None,
        };
        position.unwrap_or(0)
    }

    /// Opens `target`'s popup, or closes it when it is already open.
    pub fn toggle_draft_popup(&mut self, target: DraftFocus, cx: &mut Context<Self>) {
        self.album_draft.focus_on(target);
        self.album_draft.popup = if self.album_draft.popup.map(|p| p.target) == Some(target) {
            None
        } else {
            Some(DraftPopup {
                target,
                highlight: self.draft_popup_current(target),
            })
        };
        // A popup on the bottom row opens below the fold otherwise.
        self.reveal_draft_focus();
        cx.notify();
    }

    pub fn move_draft_popup_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(popup) = self.album_draft.popup else {
            return;
        };
        let count = self.draft_popup_options(popup.target).len();
        if count > 0 {
            let next = (popup.highlight as isize + delta).rem_euclid(count as isize) as usize;
            self.album_draft.popup = Some(DraftPopup {
                highlight: next,
                ..popup
            });
            cx.notify();
        }
    }

    /// Applies option `index` of the open popup and closes it.
    pub fn pick_draft_option(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(popup) = self.album_draft.popup.take() else {
            return;
        };
        let picked = self.draft_popup_options(popup.target).get(index).cloned();
        let camera = self
            .album_draft
            .cameras
            .get(index)
            .map(|(_, pairs)| pairs.clone());
        let tags = self.library_tag_counts.clone();
        match popup.target {
            DraftFocus::Icon => {
                // As a click does: a new icon is no longer the preset's.
                match SMART_ALBUM_ICONS.get(index) {
                    Some((id, _, _)) => self.set_draft_icon(id, cx),
                    None => cx.notify(),
                }
                return;
            }
            DraftFocus::Match => {
                self.album_draft.match_mode = if index == 1 {
                    MatchMode::Any
                } else {
                    MatchMode::All
                };
            }
            DraftFocus::GroupMatch => {
                if let Some(group) = self.album_draft.sub_group.as_mut() {
                    group.match_mode = if index == 1 {
                        MatchMode::Any
                    } else {
                        MatchMode::All
                    };
                }
            }
            DraftFocus::Field(_) | DraftFocus::GroupField(_) => {
                if let (Some(slot), Some(field)) =
                    (RowSlot::from_focus(popup.target), FIELDS.get(index))
                {
                    if let Some(row) = self.draft_row_mut(slot) {
                        if row.field != *field {
                            *row = DraftRow::new(field.clone());
                        }
                    }
                }
            }
            DraftFocus::Operator(_) | DraftFocus::GroupOperator(_) => {
                if let Some(row) =
                    RowSlot::from_focus(popup.target).and_then(|s| self.draft_row_mut(s))
                {
                    if let Some(op) = operators(&row.field).get(index) {
                        row.set_operator(op.clone());
                    }
                }
            }
            DraftFocus::Value(_) | DraftFocus::GroupValue(_) => {
                if let Some(row) =
                    RowSlot::from_focus(popup.target).and_then(|s| self.draft_row_mut(s))
                {
                    let key = match row.kind() {
                        ValueKind::TagList => {
                            row.list.extend(picked);
                            None
                        }
                        ValueKind::Camera => {
                            if let Some(pairs) = camera {
                                row.list = pairs;
                            }
                            None
                        }
                        ValueKind::Choice(options) => options.get(index).map(|o| o.0.to_string()),
                        _ => tags.get(index).map(|(tag, _)| tag.clone()),
                    };
                    if let Some(key) = key {
                        row.text = key;
                    }
                }
            }
            DraftFocus::Unit(_) | DraftFocus::GroupUnit(_) => {
                if let (Some(slot), Some((unit, _))) =
                    (RowSlot::from_focus(popup.target), UNITS.get(index))
                {
                    if let Some(row) = self.draft_row_mut(slot) {
                        row.unit = *unit;
                    }
                }
            }
            _ => {}
        }
        self.album_draft.active_preset = None;
        self.refresh_draft_preview(cx);
        cx.notify();
    }

    /// The chip's ×: drops `tag` from the row's "include any of" list.
    pub fn remove_draft_token(&mut self, i: usize, tag: &str, cx: &mut Context<Self>) {
        self.remove_draft_token_in(RowSlot::Top(i), tag, cx);
    }

    /// The chip's × inside the nested sub-group.
    pub fn remove_group_draft_token(&mut self, i: usize, tag: &str, cx: &mut Context<Self>) {
        self.remove_draft_token_in(RowSlot::Group(i), tag, cx);
    }

    fn remove_draft_token_in(&mut self, slot: RowSlot, tag: &str, cx: &mut Context<Self>) {
        if let Some(row) = self.draft_row_mut(slot) {
            row.list.retain(|t| t != tag);
        }
        self.album_draft.active_preset = None;
        self.set_draft_focus(slot.value_focus(), cx);
        self.refresh_draft_preview(cx);
    }

    /// The focused keyword list's chips, when the focus is on one.
    fn focused_tokens(&mut self) -> Option<&mut Vec<String>> {
        let slot = match self.album_draft.focus {
            DraftFocus::Value(i) => RowSlot::Top(i),
            DraftFocus::GroupValue(i) => RowSlot::Group(i),
            _ => return None,
        };
        let row = self.draft_row_mut(slot)?;
        (row.kind() == ValueKind::TagList).then_some(&mut row.list)
    }

    /// ←/→ on a focused keyword list: moves the chip highlight (none, then
    /// the chips; → past the last clears it). False elsewhere.
    pub fn step_draft_token(&mut self, delta: i64, cx: &mut Context<Self>) -> bool {
        let token = self.album_draft.token;
        let Some(len) = self.focused_tokens().map(|list| list.len()) else {
            return false;
        };
        self.album_draft.token = match (token, delta < 0) {
            _ if len == 0 => None,
            (None, true) => Some(len - 1),
            (None, false) => None,
            (Some(0), true) => Some(0),
            (Some(t), true) => Some(t - 1),
            (Some(t), false) => (t + 1 < len).then_some(t + 1),
        };
        cx.notify();
        true
    }

    /// ⌫ on a focused keyword list drops the highlighted chip, else the last;
    /// false elsewhere.
    pub fn pop_draft_token(&mut self, cx: &mut Context<Self>) -> bool {
        let token = self.album_draft.token.take();
        let Some(list) = self.focused_tokens() else {
            return false;
        };
        match token.filter(|t| *t < list.len()) {
            Some(t) => {
                list.remove(t);
            }
            None if list.pop().is_none() => return false,
            None => {}
        }
        self.album_draft.active_preset = None;
        self.refresh_draft_preview(cx);
        cx.notify();
        true
    }

    /// Tab / Shift-Tab.
    pub fn move_draft_focus(&mut self, delta: isize, cx: &mut Context<Self>) {
        // The presets strip shows only while creating an album.
        let presets_len = if self.album_draft.editing_album_id.is_none() {
            smart_album_presets().len()
        } else {
            0
        };
        let order = focus_order_for_draft(
            &self.album_draft.rows,
            self.album_draft.sub_group.as_ref(),
            presets_len,
        );
        let current = order
            .iter()
            .position(|f| *f == self.album_draft.focus)
            .unwrap_or(0);
        let next = (current as isize + delta).rem_euclid(order.len() as isize) as usize;
        self.set_draft_focus(order[next], cx);
    }

    /// Whether the focused control takes typed text.
    pub fn draft_focus_is_typed(&self) -> bool {
        match self.album_draft.focus {
            DraftFocus::Title => true,
            DraftFocus::Value(_) | DraftFocus::GroupValue(_) => {
                RowSlot::from_focus(self.album_draft.focus)
                    .and_then(|s| self.draft_row(s))
                    .is_some_and(|row| row.kind().is_typed())
            }
            _ => false,
        }
    }

    /// Enter / Space on a focused control that is not a text field.
    pub fn activate_draft_focus(&mut self, cx: &mut Context<Self>) {
        match self.album_draft.focus {
            DraftFocus::Preset(i) => self.apply_draft_preset(i, cx),
            DraftFocus::AddGroup => self.add_draft_sub_group(cx),
            DraftFocus::Remove(i) => self.remove_draft_row(i, cx),
            DraftFocus::Add(i) => self.add_draft_row_after(i, cx),
            DraftFocus::GroupAdd => self.add_draft_group_row(cx),
            DraftFocus::GroupRemove => self.remove_draft_sub_group(cx),
            DraftFocus::GroupRowRemove(i) => self.remove_draft_group_row(i, cx),
            DraftFocus::Pin => self.toggle_draft_pin(cx),
            DraftFocus::Cancel => self.close_album_builder(cx),
            DraftFocus::Save => self.save_draft_smart_album(cx),
            DraftFocus::Title => {}
            target => {
                if self.draft_focus_has_popup(target) {
                    self.toggle_draft_popup(target, cx);
                }
            }
        }
    }

    /// Whether `target` opens a popup, as a click on it does, even an empty
    /// one that says why ("No cameras in this library yet"). Rating's stars
    /// and typed values have none.
    pub fn draft_focus_has_popup(&self, target: DraftFocus) -> bool {
        match target {
            DraftFocus::Icon
            | DraftFocus::Match
            | DraftFocus::GroupMatch
            | DraftFocus::Field(_)
            | DraftFocus::GroupField(_)
            | DraftFocus::Operator(_)
            | DraftFocus::GroupOperator(_)
            | DraftFocus::Unit(_)
            | DraftFocus::GroupUnit(_) => true,
            DraftFocus::Value(_) | DraftFocus::GroupValue(_) => RowSlot::from_focus(target)
                .and_then(|s| self.draft_row(s))
                .is_some_and(|row| {
                    let kind = row.kind();
                    row.field != RuleField::Rating && kind != ValueKind::None && !kind.is_typed()
                }),
            _ => false,
        }
    }

    /// "Pin to sidebar" on or off; applied after the album is saved.
    pub fn toggle_draft_pin(&mut self, cx: &mut Context<Self>) {
        self.album_draft.pin = !self.album_draft.pin;
        self.set_draft_focus(DraftFocus::Pin, cx);
    }

    /// Sets top-level row `i`'s rating to `n` stars (a star click) and focuses it.
    pub fn set_draft_rating(&mut self, i: usize, n: i64, cx: &mut Context<Self>) {
        self.set_draft_rating_in(RowSlot::Top(i), n, cx);
    }

    /// Sets sub-group row `i`'s rating to `n` stars and focuses it.
    pub fn set_group_draft_rating(&mut self, i: usize, n: i64, cx: &mut Context<Self>) {
        self.set_draft_rating_in(RowSlot::Group(i), n, cx);
    }

    fn set_draft_rating_in(&mut self, slot: RowSlot, n: i64, cx: &mut Context<Self>) {
        if let Some(row) = self.draft_row_mut(slot) {
            row.text = n.clamp(1, 5).to_string();
        }
        self.album_draft.active_preset = None;
        self.set_draft_focus(slot.value_focus(), cx);
        self.refresh_draft_preview(cx);
    }

    /// ←/→ on a focused Rating value; false when the focus is elsewhere.
    pub fn step_draft_rating(&mut self, delta: i64, cx: &mut Context<Self>) -> bool {
        let slot = match self.album_draft.focus {
            DraftFocus::Value(i) => RowSlot::Top(i),
            DraftFocus::GroupValue(i) => RowSlot::Group(i),
            _ => return false,
        };
        let Some(row) = self.draft_row(slot) else {
            return false;
        };
        if row.field != RuleField::Rating {
            return false;
        }
        // An imported rating outside 1..5 is drawn as-is and clamped here, on the first ←/→.
        let n = row.text.parse::<i64>().unwrap_or(1) + delta;
        self.set_draft_rating_in(slot, n, cx);
        true
    }

    /// With no rows, `Add(0)` is the empty state's + and inserts at 0.
    pub fn add_draft_row_after(&mut self, index: usize, cx: &mut Context<Self>) {
        let at = if self.album_draft.rows.is_empty() {
            0
        } else {
            (index + 1).min(self.album_draft.rows.len())
        };
        self.album_draft
            .rows
            .insert(at, DraftRow::new(RuleField::IsFavorite));
        self.album_draft.active_preset = None;
        self.album_draft.focus_on(DraftFocus::Field(at));
        self.album_draft.popup = None;
        self.reveal_draft_focus();
        self.refresh_draft_preview(cx);
        cx.notify();
    }

    /// Removes a top-level row. With none left every item matches; focus moves
    /// to the empty state's Add button.
    pub fn remove_draft_row(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.album_draft.rows.len() {
            self.album_draft.rows.remove(index);
            let focus = match self.album_draft.rows.len() {
                0 => DraftFocus::Add(0),
                n => DraftFocus::Field(index.min(n - 1)),
            };
            self.album_draft.active_preset = None;
            self.album_draft.focus_on(focus);
            self.album_draft.popup = None;
            self.refresh_draft_preview(cx);
            cx.notify();
        }
    }

    /// Adds the single nested sub-group (defaulting to the opposite match mode
    /// from the parent so OR-inside-AND / AND-inside-OR works out of the box).
    pub fn add_draft_sub_group(&mut self, cx: &mut Context<Self>) {
        if self.album_draft.sub_group.is_some() {
            return;
        }
        let mode = match self.album_draft.match_mode {
            MatchMode::All => MatchMode::Any,
            MatchMode::Any => MatchMode::All,
        };
        self.album_draft.sub_group = Some(DraftGroup {
            match_mode: mode,
            rows: vec![DraftRow::new(RuleField::IsFavorite)],
        });
        self.album_draft.active_preset = None;
        self.album_draft.focus_on(DraftFocus::GroupField(0));
        self.album_draft.popup = None;
        self.refresh_draft_preview(cx);
        cx.notify();
    }

    /// Removes the nested sub-group.
    pub fn remove_draft_sub_group(&mut self, cx: &mut Context<Self>) {
        self.album_draft.sub_group = None;
        self.album_draft.active_preset = None;
        self.album_draft.focus_on(DraftFocus::AddGroup);
        self.album_draft.popup = None;
        self.refresh_draft_preview(cx);
        cx.notify();
    }

    /// Appends a condition row inside the nested sub-group.
    pub fn add_draft_group_row(&mut self, cx: &mut Context<Self>) {
        let Some(group) = self.album_draft.sub_group.as_mut() else {
            return;
        };
        let at = group.rows.len();
        group.rows.push(DraftRow::new(RuleField::IsFavorite));
        self.album_draft.active_preset = None;
        self.album_draft.focus_on(DraftFocus::GroupField(at));
        self.album_draft.popup = None;
        self.refresh_draft_preview(cx);
        cx.notify();
    }

    /// Removes a condition row from the nested sub-group (removing the group
    /// itself if its last row is deleted).
    pub fn remove_draft_group_row(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(group) = self.album_draft.sub_group.as_mut() else {
            return;
        };
        if index >= group.rows.len() {
            return;
        }
        group.rows.remove(index);
        if group.rows.is_empty() {
            self.remove_draft_sub_group(cx);
            return;
        }
        let next = index.min(group.rows.len() - 1);
        self.album_draft.active_preset = None;
        self.album_draft.focus_on(DraftFocus::GroupField(next));
        self.album_draft.popup = None;
        self.refresh_draft_preview(cx);
        cx.notify();
    }
}

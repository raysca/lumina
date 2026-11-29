//! Keyboard focus in the builder: the focusable controls and the Tab order.

use super::{DraftGroup, DraftRow, ValueKind};

/// A keyboard-focusable control in the builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftFocus {
    Icon,
    Title,
    Pin,
    Preset(usize),
    Match,
    AddGroup,
    Field(usize),
    Operator(usize),
    Value(usize),
    Unit(usize),
    Remove(usize),
    Add(usize),
    GroupMatch,
    GroupAdd,
    GroupRemove,
    GroupField(usize),
    GroupOperator(usize),
    GroupValue(usize),
    GroupUnit(usize),
    GroupRowRemove(usize),
    Cancel,
    Save,
}

impl DraftFocus {
    /// The top-level condition row this control belongs to, if any.
    pub fn row(self) -> Option<usize> {
        match self {
            Self::Field(i)
            | Self::Operator(i)
            | Self::Value(i)
            | Self::Unit(i)
            | Self::Remove(i)
            | Self::Add(i) => Some(i),
            _ => None,
        }
    }

    /// The nested sub-group row this control belongs to, if any.
    pub fn group_row(self) -> Option<usize> {
        match self {
            Self::GroupField(i)
            | Self::GroupOperator(i)
            | Self::GroupValue(i)
            | Self::GroupUnit(i)
            | Self::GroupRowRemove(i) => Some(i),
            _ => None,
        }
    }

    /// The conditions list's child holding this control: its top-level row,
    /// or the nested sub-group, which follows the `top_rows` rows.
    pub fn list_child(self, top_rows: usize) -> Option<usize> {
        match self {
            Self::GroupMatch
            | Self::GroupAdd
            | Self::GroupRemove
            | Self::GroupField(_)
            | Self::GroupOperator(_)
            | Self::GroupValue(_)
            | Self::GroupUnit(_)
            | Self::GroupRowRemove(_) => Some(top_rows),
            _ => self.row(),
        }
    }
}

/// An open option popup and its highlighted option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftPopup {
    pub target: DraftFocus,
    pub highlight: usize,
}

/// Tab order for flat top-level rows (without presets or sub-group).
#[cfg_attr(not(test), allow(dead_code))]
pub fn focus_order(rows: &[DraftRow]) -> Vec<DraftFocus> {
    focus_order_for_draft(rows, None, 0)
}

/// Tab order across the full builder: header, presets, match bar, top-level
/// rows, optional nested sub-group, and footer buttons.
pub fn focus_order_for_draft(
    rows: &[DraftRow],
    sub_group: Option<&DraftGroup>,
    preset_count: usize,
) -> Vec<DraftFocus> {
    let mut order = vec![DraftFocus::Icon, DraftFocus::Title, DraftFocus::Pin];
    for i in 0..preset_count {
        order.push(DraftFocus::Preset(i));
    }
    order.push(DraftFocus::Match);
    if sub_group.is_none() {
        order.push(DraftFocus::AddGroup);
    }
    for (i, row) in rows.iter().enumerate() {
        order.push(DraftFocus::Field(i));
        order.push(DraftFocus::Operator(i));
        if row.kind() != ValueKind::None {
            order.push(DraftFocus::Value(i));
        }
        if row.kind() == ValueKind::Period {
            order.push(DraftFocus::Unit(i));
        }
        order.push(DraftFocus::Remove(i));
        order.push(DraftFocus::Add(i));
    }
    if rows.is_empty() {
        order.push(DraftFocus::Add(0));
    }
    if let Some(group) = sub_group {
        order.push(DraftFocus::GroupMatch);
        order.push(DraftFocus::GroupAdd);
        order.push(DraftFocus::GroupRemove);
        for (i, row) in group.rows.iter().enumerate() {
            order.push(DraftFocus::GroupField(i));
            order.push(DraftFocus::GroupOperator(i));
            if row.kind() != ValueKind::None {
                order.push(DraftFocus::GroupValue(i));
            }
            if row.kind() == ValueKind::Period {
                order.push(DraftFocus::GroupUnit(i));
            }
            order.push(DraftFocus::GroupRowRemove(i));
        }
    }
    order.extend([DraftFocus::Cancel, DraftFocus::Save]);
    order
}

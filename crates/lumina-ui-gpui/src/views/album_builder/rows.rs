//! Condition rows, nested sub-group container, per-rule hit badges, and
//! shared picker / text field / popup controls.

use crate::app::text_input::{FieldEditor, TextTarget};
use gpui::prelude::FluentBuilder;
use gpui::*;
use lumina_core::RuleField;

use crate::app::smart_draft::{
    field_icon, field_label, match_label, operator_label, DraftFocus, DraftGroup, DraftRow,
    ValueKind,
};
use crate::i18n::t;
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::page_header::text_marker;
use crate::LuminaApp;

/// Whether a rendered row belongs to the top-level list or the nested sub-group.
#[derive(Clone, Copy)]
pub(super) enum RowScope {
    Top(usize),
    Group(usize),
}

impl RowScope {
    pub(super) fn field_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Field(i),
            Self::Group(i) => DraftFocus::GroupField(i),
        }
    }

    pub(super) fn op_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Operator(i),
            Self::Group(i) => DraftFocus::GroupOperator(i),
        }
    }

    pub(super) fn value_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Value(i),
            Self::Group(i) => DraftFocus::GroupValue(i),
        }
    }

    pub(super) fn unit_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Unit(i),
            Self::Group(i) => DraftFocus::GroupUnit(i),
        }
    }

    pub(super) fn remove_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Remove(i),
            Self::Group(i) => DraftFocus::GroupRowRemove(i),
        }
    }

    pub(super) fn prefix(self) -> &'static str {
        match self {
            Self::Top(_) => "album-rule",
            Self::Group(_) => "album-group-rule",
        }
    }

    pub(super) fn index(self) -> usize {
        match self {
            Self::Top(i) | Self::Group(i) => i,
        }
    }
}

/// Border for a control: the neutral focus ring when focused.
pub(super) fn ring(focused: bool) -> Rgba {
    if focused {
        theme::focus_ring()
    } else {
        theme::line()
    }
}

fn fill_and_truncate(text: Div) -> Div {
    text.flex_1().min_w_0().truncate()
}

/// A popup button showing its current value, after an optional icon.
pub(super) fn picker(
    selector: String,
    icon: Option<Icon>,
    label: impl Into<SharedString>,
    focused: bool,
    expanded: bool,
    target: DraftFocus,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    let sel = selector.clone();
    let label: SharedString = label.into();
    theme::control(ElementId::Name(selector.into()))
        .group("builder-picker")
        .debug_selector(move || sel.clone())
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_expanded(expanded)
        .justify_between()
        .gap_2()
        .border_color(ring(focused))
        .children(icon.map(|icon| {
            render_icon(icon, theme::ICON_SM, theme::t2())
                .group_hover("builder-picker", |s| s.text_color(theme::t1()))
        }))
        .child(fill_and_truncate(div()).child(label))
        .child(
            render_icon(Icon::ChevronDown, theme::ICON_SM, theme::t2())
                .group_hover("builder-picker", |s| s.text_color(theme::t1())),
        )
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            this.toggle_draft_popup(target, cx);
        }))
}

/// A text field drawn from app state; while focused it draws `input`.
pub(super) fn text_field(
    selector: String,
    text: &str,
    placeholder: &str,
    focused: bool,
    input: Option<FieldEditor>,
    target: DraftFocus,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    let sel = selector.clone();
    let text_sel = format!("{selector}-text");
    let content = match (input, text.is_empty()) {
        (Some(input), _) => div().child(input),
        (None, true) => div().text_color(theme::t2()).child(placeholder.to_string()),
        (None, false) => div().child(text.to_string()),
    };
    theme::field(ElementId::Name(selector.into()))
        .debug_selector(move || sel.clone())
        .border_color(ring(focused))
        .hover(move |s| {
            if focused {
                s
            } else {
                s.border_color(theme::line_2())
            }
        })
        .child(fill_and_truncate(content).debug_selector(move || text_sel.clone()))
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            this.set_draft_focus(target, cx);
        }))
}

/// A condition row's control: 36 tall, bg-0, Inter 13.
pub(super) fn row_control(control: Stateful<Div>) -> Stateful<Div> {
    control
        .h(px(36.0))
        .px(px(11.0))
        .rounded(theme::RADIUS_LG)
        .bg(theme::bg_0())
        .text_size(theme::TEXT_BODY)
}

pub(super) fn square_button(
    selector: String,
    icon: Icon,
    tooltip: String,
    focused: bool,
    on_click: impl Fn(&mut LuminaApp, &mut Context<LuminaApp>) + 'static,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    let sel = selector.clone();
    theme::control(ElementId::Name(selector.into()))
        .group("builder-square-btn")
        .debug_selector(move || sel.clone())
        .role(Role::Button)
        .aria_label(tooltip.clone())
        .flex_none()
        .size(px(32.0))
        .rounded(theme::RADIUS_LG)
        .bg(theme::bg_1())
        .justify_center()
        .border_color(ring(focused))
        .tooltip(theme::tooltip_label(tooltip))
        .child(
            render_icon(icon, theme::ICON_SM, theme::t2())
                .group_hover("builder-square-btn", |s| s.text_color(theme::t1())),
        )
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| on_click(this, cx)))
}

use super::popup::render_popup;
use super::values::{keyword_tokens, rating_stars};

pub(super) fn render_row(
    app: &LuminaApp,
    i: usize,
    row: &DraftRow,
    cx: &mut Context<LuminaApp>,
) -> impl IntoElement {
    render_scoped_row(app, RowScope::Top(i), row, cx)
}

fn render_scoped_row(
    app: &LuminaApp,
    scope: RowScope,
    row: &DraftRow,
    cx: &mut Context<LuminaApp>,
) -> impl IntoElement {
    let focus = app.album_draft.focus;
    let invalid = row.to_rule().is_none();
    let kind = row.kind();
    let prefix = scope.prefix();
    let i = scope.index();
    let field_focus = scope.field_focus();
    let op_focus = scope.op_focus();
    let value_focus = scope.value_focus();
    let unit_focus = scope.unit_focus();
    let remove_focus = scope.remove_focus();

    let popup_target = app.album_draft.popup.map(|p| p.target);
    let popup_here = popup_target.is_some_and(|target| {
        target == field_focus || target == op_focus || target == value_focus || target == unit_focus
    });

    let value: AnyElement = match kind {
        ValueKind::None => div().flex_1().into_any_element(),
        ValueKind::Choice(_) if row.field == RuleField::Rating => {
            rating_stars(scope, row, focus == value_focus, cx).into_any_element()
        }
        ValueKind::TagList => keyword_tokens(
            scope,
            row,
            focus == value_focus,
            popup_target == Some(value_focus),
            app.album_draft.token,
            cx,
        )
        .into_any_element(),
        ValueKind::Choice(_) | ValueKind::Tags | ValueKind::Camera => {
            let label = match row.display_value() {
                value if value.is_empty() => kind.placeholder().to_string(),
                value => value,
            };
            let icon = (row.field == RuleField::MediaType).then(|| {
                if row.text == "video" {
                    Icon::Video
                } else {
                    Icon::Image
                }
            });
            let marker_name = match scope {
                RowScope::Top(_) => "album-rule-value",
                RowScope::Group(_) => "album-group-rule-value",
            };
            let marker = text_marker(marker_name, &label.clone().into());
            row_control(picker(
                format!("{prefix}-value-{i}"),
                icon,
                label,
                focus == value_focus,
                popup_target == Some(value_focus),
                value_focus,
                cx,
            ))
            .children(marker)
            .flex_1()
            .into_any_element()
        }
        ValueKind::Period => row_control(text_field(
            format!("{prefix}-value-{i}"),
            &row.text,
            kind.placeholder(),
            focus == value_focus,
            app.field_input_for(TextTarget::AlbumDraft)
                .filter(|_| focus == value_focus),
            value_focus,
            cx,
        ))
        .flex_none()
        .w(px(66.0))
        .justify_center()
        .text_center()
        .font_family(theme::FONT_SANS)
        .font_features(theme::tabular_figures())
        .into_any_element(),
        _ => row_control(text_field(
            format!("{prefix}-value-{i}"),
            &row.text,
            kind.placeholder(),
            focus == value_focus,
            app.field_input_for(TextTarget::AlbumDraft)
                .filter(|_| focus == value_focus),
            value_focus,
            cx,
        ))
        .flex_1()
        .into_any_element(),
    };

    let field_w = match scope {
        RowScope::Top(_) => px(190.0),
        RowScope::Group(_) => px(176.0),
    };
    let op_w = match scope {
        RowScope::Top(_) => px(136.0),
        RowScope::Group(_) => px(130.0),
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .debug_selector(move || format!("{prefix}-row-{i}"))
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .m(px(-4.0))
                .p(px(3.0))
                .rounded(theme::RADIUS_LG)
                .border_1()
                .border_color(if invalid {
                    theme::danger()
                } else {
                    theme::card_surface()
                })
                .child(
                    row_control(picker(
                        format!("{prefix}-field-{i}"),
                        Some(field_icon(&row.field)),
                        field_label(&row.field),
                        focus == field_focus,
                        popup_target == Some(field_focus),
                        field_focus,
                        cx,
                    ))
                    .flex_none()
                    .w(field_w)
                    .font_weight(FontWeight::MEDIUM),
                )
                .child(
                    row_control(picker(
                        format!("{prefix}-op-{i}"),
                        None,
                        operator_label(&row.field, &row.operator),
                        focus == op_focus,
                        popup_target == Some(op_focus),
                        op_focus,
                        cx,
                    ))
                    .flex_none()
                    .w(op_w)
                    .text_color(theme::t2()),
                )
                .child(value)
                .when(kind == ValueKind::Period, |el| {
                    el.child(
                        row_control(picker(
                            format!("{prefix}-unit-{i}"),
                            None,
                            row.unit.label(),
                            focus == unit_focus,
                            popup_target == Some(unit_focus),
                            unit_focus,
                            cx,
                        ))
                        .flex_1(),
                    )
                })
                .child(square_button(
                    format!("{prefix}-remove-{i}"),
                    Icon::Minus,
                    t("smart_album.remove_condition"),
                    focus == remove_focus,
                    move |this, cx| match scope {
                        RowScope::Top(idx) => this.remove_draft_row(idx, cx),
                        RowScope::Group(idx) => this.remove_draft_group_row(idx, cx),
                    },
                    cx,
                ))
                .when(matches!(scope, RowScope::Top(_)), |el| {
                    el.child(square_button(
                        format!("album-rule-add-{i}"),
                        Icon::Plus,
                        t("smart_album.add_condition"),
                        focus == DraftFocus::Add(i),
                        move |this, cx| this.add_draft_row_after(i, cx),
                        cx,
                    ))
                }),
        )
        .when(popup_here, |el| el.child(render_popup(app, cx)))
}

/// Indented nested sub-group container (limited to 1 sub-group).
pub(super) fn render_sub_group(
    app: &LuminaApp,
    group: &DraftGroup,
    cx: &mut Context<LuminaApp>,
) -> impl IntoElement {
    let draft = &app.album_draft;
    let focus = draft.focus;
    let popup_on_group_match = draft.popup.map(|p| p.target) == Some(DraftFocus::GroupMatch);
    let row_bounds = draft.group_row_bounds.clone();
    let row_count = group.rows.len();

    div()
        .debug_selector(|| "album-builder-sub-group".to_string())
        // The rows are the last children; keyboard focus scrolls to them.
        .on_children_prepainted(move |children, _, _| {
            let first = children.len().saturating_sub(row_count);
            *row_bounds.borrow_mut() = children[first..].to_vec();
        })
        .ml(px(16.0))
        .p(px(12.0))
        .rounded(theme::RADIUS_LG)
        .bg(theme::bg_0())
        .border_1()
        .border_color(theme::line())
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::t2())
                        .child(t("smart_album.group_match_prefix"))
                        .child(
                            picker(
                                "album-group-match".to_string(),
                                None,
                                match_label(group.match_mode),
                                focus == DraftFocus::GroupMatch,
                                popup_on_group_match,
                                DraftFocus::GroupMatch,
                                cx,
                            )
                            .w(px(74.0))
                            .h(px(26.0))
                            .px(px(8.0))
                            .rounded(theme::RADIUS_SM)
                            .bg(theme::bg_0())
                            .text_size(theme::TEXT_SMALL)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::accent()),
                        )
                        .child(t("smart_album.group_match_suffix")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            square_button(
                                "album-group-add".to_string(),
                                Icon::Plus,
                                t("smart_album.add_group_condition"),
                                focus == DraftFocus::GroupAdd,
                                |this, cx| this.add_draft_group_row(cx),
                                cx,
                            )
                            .size(px(26.0)),
                        )
                        .child(
                            square_button(
                                "album-group-remove".to_string(),
                                Icon::X,
                                t("smart_album.remove_group"),
                                focus == DraftFocus::GroupRemove,
                                |this, cx| this.remove_draft_sub_group(cx),
                                cx,
                            )
                            .size(px(26.0)),
                        ),
                ),
        )
        .when(popup_on_group_match, |el| el.child(render_popup(app, cx)))
        .children(
            group
                .rows
                .iter()
                .enumerate()
                .map(|(i, row)| render_scoped_row(app, RowScope::Group(i), row, cx)),
        )
}

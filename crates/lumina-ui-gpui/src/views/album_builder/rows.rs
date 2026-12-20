//! Condition rows, nested sub-group container, per-rule hit badges, and
//! shared picker / text field / popup controls.

use crate::app::text_input::{FieldEditor, TextTarget};
use gpui::prelude::FluentBuilder;
use gpui::*;
use lumina_core::RuleField;

use crate::app::smart_draft::{
    field_icon, field_label, match_label, operator_label, rating_value_label, DraftFocus,
    DraftGroup, DraftRow, ValueKind,
};
use crate::i18n::{plural, t, t_with};
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::page_header::text_marker;
use crate::LuminaApp;

/// Whether a rendered row belongs to the top-level list or the nested sub-group.
#[derive(Clone, Copy)]
enum RowScope {
    Top(usize),
    Group(usize),
}

impl RowScope {
    fn field_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Field(i),
            Self::Group(i) => DraftFocus::GroupField(i),
        }
    }

    fn op_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Operator(i),
            Self::Group(i) => DraftFocus::GroupOperator(i),
        }
    }

    fn value_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Value(i),
            Self::Group(i) => DraftFocus::GroupValue(i),
        }
    }

    fn unit_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Unit(i),
            Self::Group(i) => DraftFocus::GroupUnit(i),
        }
    }

    fn remove_focus(self) -> DraftFocus {
        match self {
            Self::Top(i) => DraftFocus::Remove(i),
            Self::Group(i) => DraftFocus::GroupRowRemove(i),
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Top(_) => "album-rule",
            Self::Group(_) => "album-group-rule",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Top(i) | Self::Group(i) => i,
        }
    }
}

/// Border for a control: the neutral focus ring when focused.
fn ring(focused: bool) -> Rgba {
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

/// The open popup's options, in flow under the control that opened it.
pub(super) fn render_popup(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> AnyElement {
    let Some(popup) = app.album_draft.popup else {
        return Empty.into_any_element();
    };
    let options = app.draft_popup_options(popup.target);
    let is_camera = match popup.target {
        DraftFocus::Value(i) => {
            app.album_draft.rows.get(i).map(DraftRow::kind) == Some(ValueKind::Camera)
        }
        DraftFocus::GroupValue(i) => {
            app.album_draft
                .sub_group
                .as_ref()
                .and_then(|g| g.rows.get(i))
                .map(DraftRow::kind)
                == Some(ValueKind::Camera)
        }
        _ => false,
    };
    let empty_line: SharedString = if is_camera {
        t("smart_album.no_cameras").into()
    } else {
        t("smart_album.no_tags").into()
    };
    let empty = options.is_empty();
    theme::menu("album-builder-popup")
        .debug_selector(|| "album-builder-popup".to_string())
        .role(Role::Menu)
        .max_h(px(200.0))
        .overflow_y_scroll()
        .children(options.into_iter().enumerate().map(|(i, label)| {
            theme::menu_item(
                ElementId::NamedInteger("album-builder-option".into(), i as u64),
                i == popup.highlight,
            )
            .debug_selector(move || format!("album-builder-option-{i}"))
            .role(Role::MenuItem)
            .aria_label(label.clone())
            .child(label)
            .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                this.pick_draft_option(i, cx);
            }))
        }))
        .when(empty, |menu| {
            menu.child(
                div()
                    .px_2()
                    .py_1()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::t2())
                    .children(text_marker("album-builder-popup", &empty_line))
                    .child(empty_line),
            )
        })
        .into_any_element()
}

/// A condition row's control: 36 tall, bg-0, Inter 13.
fn row_control(control: Stateful<Div>) -> Stateful<Div> {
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
    tooltip: &'static str,
    focused: bool,
    on_click: impl Fn(&mut LuminaApp, &mut Context<LuminaApp>) + 'static,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    let sel = selector.clone();
    theme::control(ElementId::Name(selector.into()))
        .group("builder-square-btn")
        .debug_selector(move || sel.clone())
        .role(Role::Button)
        .aria_label(tooltip)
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

/// Compact pill showing how many library items match this single condition/group.
fn hits_badge(selector: String, count: Option<usize>) -> AnyElement {
    let Some(n) = count else {
        return Empty.into_any_element();
    };
    let label = plural("smart_album.hits", n);
    let zero = n == 0;
    div()
        .debug_selector(move || selector.clone())
        .flex_none()
        .h(px(24.0))
        .px(px(8.0))
        .rounded_full()
        .border_1()
        .border_color(if zero {
            theme::danger_border()
        } else {
            theme::line()
        })
        .bg(if zero {
            theme::danger_surface()
        } else {
            theme::bg_1()
        })
        .flex()
        .items_center()
        .font_family(theme::FONT_SANS)
        .font_features(theme::tabular_figures())
        .text_size(theme::TEXT_CAPTION)
        .text_color(if zero {
            theme::on_danger()
        } else {
            theme::t2()
        })
        .child(label)
        .into_any_element()
}

/// Five stars, filled up to the value, then "4 stars & up".
fn rating_stars(
    scope: RowScope,
    row: &DraftRow,
    focused: bool,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    let prefix = scope.prefix();
    let i = scope.index();
    let value: i64 = row.text.parse().unwrap_or(0);
    let buttons = (1..=5i64).map(|n| {
        let filled = n <= value;
        let (icon, color) = if filled {
            (Icon::StarFilled, theme::rating())
        } else {
            (Icon::Star, theme::rating_unset())
        };
        let star_id = format!("{prefix}-star-{i}-{n}");
        let star_sel = star_id.clone();
        div()
            .id(ElementId::Name(star_id.into()))
            .group("builder-star")
            .debug_selector(move || star_sel.clone())
            .role(Role::Button)
            .aria_label(plural("smart_album.stars", n as usize))
            .aria_toggled(if filled {
                Toggled::True
            } else {
                Toggled::False
            })
            .size(px(20.0))
            .rounded(theme::RADIUS_SM)
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(theme::bg_2()))
            .cursor_pointer()
            .child(
                render_icon(icon, theme::ICON_SM, color).when(!filled, |svg| {
                    svg.group_hover("builder-star", |s| s.text_color(theme::rating()))
                }),
            )
            .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                cx.stop_propagation();
                match scope {
                    RowScope::Top(idx) => this.set_draft_rating(idx, n, cx),
                    RowScope::Group(idx) => this.set_group_draft_rating(idx, n, cx),
                }
            }))
    });
    let sel = format!("{prefix}-value-{i}");
    let value_focus = scope.value_focus();
    row_control(div().id(ElementId::Name(sel.clone().into())))
        .debug_selector(move || sel.clone())
        .flex_1()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .border_1()
        .border_color(ring(focused))
        .child(div().flex().flex_row().gap(px(4.0)).children(buttons))
        .child(
            div()
                .debug_selector(move || format!("{prefix}-stars-label-{i}"))
                .text_size(theme::TEXT_SMALL)
                .text_color(theme::t2())
                .child(rating_value_label(&row.operator, &row.text)),
        )
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            this.set_draft_focus(value_focus, cx);
        }))
}

/// "include any of": chosen keywords as chips, then "add keyword…".
fn keyword_tokens(
    scope: RowScope,
    row: &DraftRow,
    focused: bool,
    expanded: bool,
    highlight: Option<usize>,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    let prefix = scope.prefix();
    let i = scope.index();
    let chips = row.list.iter().enumerate().map(|(n, tag)| {
        let remove_tag = tag.clone();
        let chip_sel = format!("{prefix}-token-{i}-{tag}");
        let remove_sel = format!("{prefix}-token-remove-{i}-{tag}");
        div()
            .debug_selector(move || chip_sel.clone())
            .h(px(24.0))
            .px(px(7.0))
            .rounded(theme::RADIUS_MD)
            .bg(theme::accent_soft())
            .border_1()
            .border_color(if focused && highlight == Some(n) {
                theme::accent()
            } else {
                theme::card_surface()
            })
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .text_size(theme::TEXT_SMALL)
            .text_color(theme::accent())
            .child(tag.clone())
            .child(
                div()
                    .id(ElementId::Name(remove_sel.clone().into()))
                    .debug_selector(move || remove_sel.clone())
                    .role(Role::Button)
                    .aria_label(t_with("smart_album.remove_keyword", &[tag]))
                    .size(px(16.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(theme::accent_soft()))
                    .cursor_pointer()
                    .child(render_icon(Icon::X, theme::ICON_XS, theme::accent()))
                    .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                        cx.stop_propagation();
                        match scope {
                            RowScope::Top(idx) => this.remove_draft_token(idx, &remove_tag, cx),
                            RowScope::Group(idx) => {
                                this.remove_group_draft_token(idx, &remove_tag, cx)
                            }
                        }
                    })),
            )
    });
    let sel = format!("{prefix}-value-{i}");
    let value_focus = scope.value_focus();
    div()
        .id(ElementId::Name(sel.clone().into()))
        .debug_selector(move || sel.clone())
        .role(Role::Button)
        .aria_label(t("smart_album.add_keyword"))
        .aria_expanded(expanded)
        .flex_1()
        .min_h(px(36.0))
        .py(px(5.0))
        .px(px(8.0))
        .rounded(theme::RADIUS_LG)
        .bg(theme::bg_0())
        .border_1()
        .border_color(ring(focused))
        .hover(move |s| {
            if focused {
                s
            } else {
                s.border_color(theme::line_2())
            }
        })
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .cursor_pointer()
        .children(chips)
        .child(
            div()
                .text_size(theme::TEXT_SMALL)
                .text_color(theme::t3())
                .child(t("smart_album.add_keyword")),
        )
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            this.toggle_draft_popup(value_focus, cx);
        }))
}

pub(super) fn render_row(
    app: &LuminaApp,
    i: usize,
    row: &DraftRow,
    cx: &mut Context<LuminaApp>,
) -> impl IntoElement {
    let hit = app.album_draft.rule_counts.get(i).copied().flatten();
    render_scoped_row(app, RowScope::Top(i), row, hit, cx)
}

fn render_scoped_row(
    app: &LuminaApp,
    scope: RowScope,
    row: &DraftRow,
    hit_count: Option<usize>,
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
                .child(hits_badge(
                    format!("{prefix}-count-{i}"),
                    if invalid { None } else { hit_count },
                ))
                .child(square_button(
                    format!("{prefix}-remove-{i}"),
                    Icon::Minus,
                    "Remove condition",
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
                        "Add condition",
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
                        .child(hits_badge(
                            "album-group-count".to_string(),
                            draft.sub_group_count,
                        ))
                        .child(
                            square_button(
                                "album-group-add".to_string(),
                                Icon::Plus,
                                "Add condition to group",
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
                                "Remove sub-group",
                                focus == DraftFocus::GroupRemove,
                                |this, cx| this.remove_draft_sub_group(cx),
                                cx,
                            )
                            .size(px(26.0)),
                        ),
                ),
        )
        .when(popup_on_group_match, |el| el.child(render_popup(app, cx)))
        .children(group.rows.iter().enumerate().map(|(i, row)| {
            let hit = draft.sub_group_rule_counts.get(i).copied().flatten();
            render_scoped_row(app, RowScope::Group(i), row, hit, cx)
        }))
}

//! Value controls for rule rows that are not plain text: rating stars and
//! keyword chips.

use crate::app::smart_draft::{rating_value_label, DraftRow};
use crate::i18n::{plural, t, t_with};
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::LuminaApp;
use gpui::prelude::FluentBuilder;
use gpui::*;

use super::rows::{ring, row_control, RowScope};

/// Five stars, filled up to the value, then "4 stars & up".
pub(super) fn rating_stars(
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
pub(super) fn keyword_tokens(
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

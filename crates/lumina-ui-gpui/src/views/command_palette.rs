//! Cmd+K command palette overlay.

use crate::app::text_input::TextTarget;
use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::app::command_palette::PaletteRow;
use crate::app::LuminaApp;
use crate::icons::{render_icon, Icon};
use crate::theme;

pub fn render_command_palette(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> AnyElement {
    if !app.command_palette_open {
        return Empty.into_any_element();
    }
    let rows = app.palette_rows();
    let selected = app.command_selected.min(rows.len().saturating_sub(1));
    let result_count = rows.len();
    // Each group opens with its heading (the scroll math in
    // move_command_selection counts these).
    let mut list: Vec<AnyElement> = Vec::new();
    let mut group = None;
    for (index, row) in rows.into_iter().enumerate() {
        let heading = row.group();
        if group != Some(heading) {
            group = Some(heading);
            list.push(
                theme::section_label(heading)
                    .px(px(12.0))
                    .pt(px(6.0))
                    .pb(px(4.0))
                    .into_any_element(),
            );
        }
        list.push(render_row(index, index == selected, row, cx));
    }
    let query = app.command_query.clone();

    div()
        .id("command-palette-overlay")
        .debug_selector(|| "command-palette-overlay".to_string())
        .absolute()
        .inset_0()
        .occlude()
        .bg(theme::modal_dim())
        .flex()
        .justify_center()
        .items_start()
        .pt(px(110.0))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.close_command_palette(cx);
            }),
        )
        .child(
            div()
                .id("command-palette")
                .debug_selector(|| "command-palette".to_string())
                .role(Role::Dialog)
                .aria_label(crate::i18n::t("command.command_palette"))
                .occlude()
                .w(px(640.0))
                .max_h(px(480.0))
                .bg(theme::bg_float())
                .border_1()
                .border_color(theme::line_rim())
                .rounded(theme::RADIUS_XL)
                .overflow_hidden()
                .shadow_2xl()
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_e, _w, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .id("command-input")
                        .debug_selector(|| "command-input".to_string())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .h(px(52.0))
                        .flex_shrink_0()
                        .px(px(18.0))
                        .border_b_1()
                        .border_color(theme::line())
                        .child(render_icon(Icon::Search, theme::ICON_MD, theme::t2()).flex_none())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_size(theme::TEXT_LARGE)
                                .text_color(if query.is_empty() {
                                    theme::t2()
                                } else {
                                    theme::t1()
                                })
                                .children(app.field_input_for(TextTarget::Palette)),
                        )
                        .when(!query.is_empty(), |row| {
                            row.child(
                                div()
                                    .id("command-input-clear")
                                    .group("palette-clear-btn")
                                    .debug_selector(|| "command-input-clear".to_string())
                                    .role(Role::Button)
                                    .aria_label("Clear search")
                                    .tooltip(theme::tooltip_label("Clear search"))
                                    .flex_none()
                                    .size(px(22.0))
                                    .rounded_full()
                                    .bg(theme::bg_2())
                                    .hover(|s| s.bg(theme::bg_3()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(
                                        render_icon(Icon::X, theme::ICON_XS, theme::t2())
                                            .group_hover("palette-clear-btn", |s| {
                                                s.text_color(theme::t1())
                                            }),
                                    )
                                    .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                                        this.clear_command_query(cx);
                                    })),
                            )
                        })
                        .child(theme::kbd("Esc")),
                )
                .child(
                    div()
                        .id("command-list")
                        .debug_selector(|| "command-list".to_string())
                        .role(Role::ListBox)
                        .aria_label(crate::i18n::t("command.command_palette"))
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .track_scroll(&app.command_scroll)
                        .p(px(6.0))
                        .flex()
                        .flex_col()
                        .children(list.is_empty().then(|| {
                            div()
                                .debug_selector(|| "command-palette-empty".to_string())
                                .py_8()
                                .px_4()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_1p5()
                                .child(render_icon(Icon::Search, theme::ICON_MD, theme::t3()))
                                .child(
                                    div()
                                        .text_size(theme::TEXT_BODY)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::t1())
                                        .child("No matching commands"),
                                )
                                .child(
                                    div()
                                        .text_size(theme::TEXT_SMALL)
                                        .text_color(theme::t3())
                                        .child("Try another keyword or press Esc to close"),
                                )
                        }))
                        .children(list),
                )
                .child(
                    div()
                        .id("command-footer")
                        .debug_selector(|| "command-footer".to_string())
                        .h(px(32.0))
                        .flex_shrink_0()
                        .px(px(18.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .border_t_1()
                        .border_color(theme::line())
                        .bg(theme::bg_1())
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::t2())
                        .child(theme::kbd("↑"))
                        .child(theme::kbd("↓"))
                        .child("move")
                        .child(theme::kbd("↵").ml_2())
                        .child("run")
                        .child(div().flex_1())
                        .child(
                            div()
                                .id("command-result-count")
                                .debug_selector(|| "command-result-count".to_string())
                                .font_family(theme::FONT_SANS)
                                .font_features(theme::tabular_figures())
                                .child(
                                    crate::i18n::t(&crate::i18n::plural_key(
                                        "search.results",
                                        result_count,
                                    ))
                                    .replace("{n}", &crate::i18n::count(result_count)),
                                ),
                        ),
                ),
        )
        .into_any_element()
}

/// 34px row: 16px icon, title, shortcut; the active row is the ↵ target.
fn render_row(
    index: usize,
    is_selected: bool,
    row: PaletteRow,
    cx: &mut Context<LuminaApp>,
) -> AnyElement {
    let fg = if is_selected {
        theme::on_accent()
    } else {
        theme::t1()
    };
    let selector = row.selector;
    let target = row.target;
    let aria_title = row.title.clone();
    div()
        .id(("command-row", index as u64))
        .group("palette-row")
        .debug_selector(move || selector.clone())
        .role(Role::ListItem)
        .aria_label(aria_title)
        .aria_selected(is_selected)
        .h(px(34.0))
        .flex_shrink_0()
        .px(px(12.0))
        .rounded(theme::RADIUS_MD)
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .map(|r| {
            if is_selected {
                r.bg(theme::accent())
            } else {
                r.hover(|s| s.bg(theme::bg_3()))
            }
        })
        .child(
            render_icon(
                row.icon,
                theme::ICON_MD,
                if is_selected {
                    theme::on_accent()
                } else {
                    theme::t2()
                },
            )
            .when(!is_selected, |icon| {
                icon.group_hover("palette-row", |s| s.text_color(theme::t1()))
            }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(theme::TEXT_BODY)
                .text_color(fg)
                .child(row.title),
        )
        .child(
            div()
                .flex_none()
                .text_size(theme::TEXT_SMALL)
                .font_family(theme::FONT_SANS)
                .font_features(theme::tabular_figures())
                .text_color(if is_selected {
                    theme::on_accent()
                } else {
                    theme::t2()
                })
                .child(crate::i18n::keys(row.shortcut)),
        )
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            this.run_palette_target(target.clone(), cx);
        }))
        .into_any_element()
}

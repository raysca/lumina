//! Smart album builder dialog (Variant A — Refined Rule Sheet):
//! selectable icon badge, title, inline Pin pill, starter presets,
//! top-level conditions + optional 1-level nested sub-group with per-rule
//! hit counts, and a non-clipping 8-slot live preview strip.

use crate::app::text_input::TextTarget;
pub(crate) mod footer;
mod popup;
mod rows;
mod values;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::app::smart_draft::{
    match_label, smart_album_icon, smart_album_presets, DraftFocus, SMART_ALBUM_ICONS,
};
use crate::i18n::t;
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::page_header::text_marker;
use crate::LuminaApp;

pub struct AlbumBuilderModal;

impl AlbumBuilderModal {
    pub fn render(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
        if !app.album_draft.modal_open {
            return Empty.into_any_element();
        }
        let draft = &app.album_draft;
        let popup_on_match = draft.popup.map(|p| p.target) == Some(DraftFocus::Match);
        let popup_on_icon = draft.popup.map(|p| p.target) == Some(DraftFocus::Icon);

        div()
            .id("album-builder-backdrop")
            .debug_selector(|| "album-builder-backdrop".to_string())
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme::scrim())
            // Centred; the 40px margins cap the dialog at the window height − 80.
            .flex()
            .justify_center()
            .items_center()
            .py(px(40.0))
            .px(px(28.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                    this.close_album_builder(cx);
                }),
            )
            .child(
                div()
                    .id("album-builder-modal-card")
                    .debug_selector(|| "album-builder-card".to_string())
                    .role(Role::Dialog)
                    .aria_label(t("smart_album.title"))
                    .w(px(920.0))
                    .max_w_full()
                    .max_h_full()
                    .bg(theme::bg_1())
                    .border_1()
                    .border_color(theme::line_rim())
                    .rounded(theme::RADIUS_XL)
                    .shadow_2xl()
                    .overflow_hidden()
                    .relative()
                    .flex()
                    .flex_col()
                    .text_color(theme::t1())
                    .on_mouse_down(MouseButton::Left, |_e, _w, cx| {
                        cx.stop_propagation();
                    })
                    .child(render_header(app, cx))
                    // Deferred: painted (and hit-tested) above the presets
                    // and body it overlaps, which come later in the card.
                    .when(popup_on_icon, |el| {
                        el.child(deferred(render_icon_popover(app, cx)).with_priority(1))
                    })
                    // Starters for a new album; an album being edited has its rules.
                    .when(app.album_draft.editing_album_id.is_none(), |el| {
                        el.child(render_presets_bar(app, cx))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .pt(px(16.0))
                            .px(px(24.0))
                            .pb(px(18.0))
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(render_match_bar(app, cx))
                            .when(popup_on_match, |el| el.child(popup::render_popup(app, cx)))
                            .child(render_conditions_box(app, cx))
                            .child(footer::render_preview(app)),
                    )
                    .child(footer::render_footer(app, cx)),
            )
            .into_any_element()
    }
}

/// Icon badge, album title, inline Pin pill, and × close button.
fn render_header(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let draft = &app.album_draft;
    let title_focused = draft.focus == DraftFocus::Title;
    let icon_focused = draft.focus == DraftFocus::Icon;
    let icon_open = draft.popup.map(|p| p.target) == Some(DraftFocus::Icon);
    let pin_on = draft.pin;
    let close_label = t("smart_album.close");
    let pin_label = t(if pin_on {
        "smart_album.pinned"
    } else {
        "smart_album.pin"
    });

    div()
        .flex_none()
        .pt(px(18.0))
        .pb(px(14.0))
        .px(px(24.0))
        .border_b_1()
        .border_color(theme::line())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .id("album-builder-badge")
                .debug_selector(|| "album-builder-badge".to_string())
                .role(Role::Button)
                .aria_label(t("smart_album.choose_icon"))
                .aria_expanded(icon_open)
                .tooltip(theme::tooltip_label(t("smart_album.choose_icon")))
                .flex_none()
                .size(px(40.0))
                .rounded(theme::RADIUS_XL)
                .bg(theme::accent_soft())
                .border_1()
                .border_color(if icon_focused {
                    theme::focus_ring()
                } else {
                    theme::accent_outline()
                })
                .hover(move |s| {
                    if icon_focused {
                        s
                    } else {
                        s.border_color(theme::accent())
                    }
                })
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .child(render_icon(
                    smart_album_icon(&draft.icon_name),
                    theme::ICON_LG,
                    theme::accent(),
                ))
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.toggle_draft_popup(DraftFocus::Icon, cx);
                })),
        )
        .child(
            rows::text_field(
                "album-builder-title".to_string(),
                &draft.album_title,
                &t("smart_album.untitled"),
                title_focused,
                app.field_input_for(TextTarget::AlbumDraft)
                    .filter(|_| title_focused),
                DraftFocus::Title,
                cx,
            )
            .w(px(360.0))
            .h(px(40.0))
            .px(px(13.0))
            .rounded(theme::RADIUS_LG)
            .bg(theme::bg_0())
            .border_color(if title_focused {
                theme::focus_ring()
            } else {
                theme::line()
            })
            .font_family(theme::FONT_DISPLAY)
            .text_size(theme::TEXT_TITLE)
            .font_weight(FontWeight::SEMIBOLD),
        )
        .child({
            let pin_focused = draft.focus == DraftFocus::Pin;
            div()
                .id("album-builder-pin")
                .group("builder-pin")
                .debug_selector(|| "album-builder-pin".to_string())
                .role(Role::CheckBox)
                .aria_toggled(if pin_on {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .aria_label(pin_label.clone())
                .flex_none()
                .h(px(30.0))
                .px(px(11.0))
                .rounded_full()
                .border_1()
                .border_color(if pin_focused {
                    theme::focus_ring()
                } else if pin_on {
                    theme::accent_outline()
                } else {
                    theme::line()
                })
                .bg(if pin_on {
                    theme::accent_soft()
                } else {
                    theme::bg_2()
                })
                .text_color(if pin_on { theme::accent() } else { theme::t2() })
                .hover(move |s| {
                    if pin_on {
                        if pin_focused {
                            s
                        } else {
                            s.border_color(theme::accent())
                        }
                    } else {
                        let s = s.bg(theme::bg_3()).text_color(theme::t1());
                        if pin_focused {
                            s
                        } else {
                            s.border_color(theme::line_2())
                        }
                    }
                })
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .children(text_marker(
                    "album-builder-pin",
                    &(if pin_on { "on" } else { "off" }).into(),
                ))
                .child(
                    render_icon(
                        Icon::Check,
                        theme::ICON_XS,
                        if pin_on { theme::accent() } else { theme::t3() },
                    )
                    .when(!pin_on, |icon| {
                        icon.group_hover("builder-pin", |s| s.text_color(theme::t1()))
                    }),
                )
                .child(
                    div()
                        .text_size(theme::TEXT_SMALL)
                        .font_weight(FontWeight::MEDIUM)
                        .child(pin_label),
                )
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.toggle_draft_pin(cx);
                }))
        })
        .child(div().flex_1())
        .child(
            div()
                .id("album-builder-close")
                .group("builder-close")
                .debug_selector(|| "album-builder-close".to_string())
                .role(Role::Button)
                .aria_label(close_label.clone())
                .flex_none()
                .size(px(30.0))
                .rounded(theme::RADIUS_LG)
                .hover(|s| s.bg(theme::bg_2()))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .tooltip(theme::tooltip_label(close_label))
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.close_album_builder(cx);
                }))
                .child(
                    render_icon(Icon::X, theme::ICON_SM, theme::t2())
                        .group_hover("builder-close", |s| s.text_color(theme::t1())),
                ),
        )
}

/// 5-column floating icon grid anchored beneath the header's icon badge.
fn render_icon_popover(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let current = &app.album_draft.icon_name;
    let highlight = app.album_draft.popup.map(|p| p.highlight);
    div()
        .id("album-builder-icon-popover")
        .debug_selector(|| "album-builder-icon-popover".to_string())
        .role(Role::Group)
        .aria_label(t("smart_album.choose_icon"))
        .absolute()
        .top(px(64.0))
        .left(px(24.0))
        .w(px(214.0))
        .p(px(8.0))
        .rounded(theme::RADIUS_LG)
        .bg(theme::bg_float())
        .border_1()
        .border_color(theme::line_rim())
        .shadow_lg()
        .occlude()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(4.0))
        .on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation())
        .children(
            SMART_ALBUM_ICONS
                .iter()
                .enumerate()
                .map(|(idx, (id, label, icon))| {
                    let selected = current == id;
                    let focused = highlight == Some(idx);
                    let icon_id = (*id).to_string();
                    div()
                        .id(ElementId::Name(format!("album-builder-icon-{id}").into()))
                        .group("builder-icon-opt")
                        .debug_selector(move || format!("album-builder-icon-{id}"))
                        .role(Role::Button)
                        .aria_label(*label)
                        .aria_toggled(if selected {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .tooltip(theme::tooltip_label(*label))
                        .size(px(36.0))
                        .rounded(theme::RADIUS_MD)
                        .border_1()
                        .border_color(if focused {
                            theme::focus_ring()
                        } else if selected {
                            theme::accent_outline()
                        } else {
                            theme::card_surface()
                        })
                        .bg(if selected {
                            theme::accent_soft()
                        } else {
                            theme::card_surface()
                        })
                        .hover(|s| if selected { s } else { s.bg(theme::bg_3()) })
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            render_icon(
                                *icon,
                                theme::ICON_MD,
                                if selected {
                                    theme::accent()
                                } else {
                                    theme::t2()
                                },
                            )
                            .when(!selected, |svg| {
                                svg.group_hover("builder-icon-opt", |s| s.text_color(theme::t1()))
                            }),
                        )
                        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                            this.set_draft_icon(&icon_id, cx);
                        }))
                }),
        )
}

/// Starter presets strip under the header, while creating an album.
fn render_presets_bar(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let draft = &app.album_draft;
    let presets = smart_album_presets();
    div()
        .debug_selector(|| "album-builder-presets".to_string())
        .flex_none()
        .px(px(24.0))
        .py(px(10.0))
        .border_b_1()
        .border_color(theme::line())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(theme::section_label(t("smart_album.presets")).mr(px(4.0)))
        .children(presets.into_iter().enumerate().map(|(i, preset)| {
            let active = draft.active_preset == Some(preset.id);
            let focused = draft.focus == DraftFocus::Preset(i);
            let icon = smart_album_icon(preset.icon_name);
            div()
                .id(ElementId::Name(format!("album-builder-preset-{i}").into()))
                .group("builder-preset")
                .debug_selector(move || format!("album-builder-preset-{i}"))
                .role(Role::Button)
                .aria_label(preset.label)
                .aria_toggled(if active {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .h(px(26.0))
                .px(px(10.0))
                .rounded_full()
                .border_1()
                .border_color(if focused {
                    theme::focus_ring()
                } else if active {
                    theme::accent_outline()
                } else {
                    theme::card_surface()
                })
                .bg(if active {
                    theme::bg_selected()
                } else {
                    theme::bg_2()
                })
                .hover(move |s| {
                    if active {
                        s
                    } else {
                        s.bg(theme::bg_3()).text_color(theme::t1())
                    }
                })
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .text_size(theme::TEXT_SMALL)
                .text_color(if active { theme::accent() } else { theme::t2() })
                .child(
                    render_icon(
                        icon,
                        theme::ICON_XS,
                        if active { theme::accent() } else { theme::t2() },
                    )
                    .when(!active, |svg| {
                        svg.group_hover("builder-preset", |s| s.text_color(theme::t1()))
                    }),
                )
                .child(preset.label)
                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                    this.apply_draft_preset(i, cx);
                }))
        }))
}

/// Top match sentence on the left; "+ Add Sub-group" on the right when no
/// sub-group exists yet (each condition row already carries its own + / −).
fn render_match_bar(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let draft = &app.album_draft;
    let focus = draft.focus;
    let has_group = draft.sub_group.is_some();

    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .text_size(theme::TEXT_BODY)
                .text_color(theme::t2())
                .child("Match")
                .child(
                    rows::picker(
                        "album-builder-match".to_string(),
                        None,
                        match_label(draft.match_mode),
                        focus == DraftFocus::Match,
                        draft.popup.map(|p| p.target) == Some(DraftFocus::Match),
                        DraftFocus::Match,
                        cx,
                    )
                    .w(px(92.0))
                    .h(px(32.0))
                    .px(px(12.0))
                    .rounded(theme::RADIUS_LG)
                    .bg(theme::bg_0())
                    .text_size(theme::TEXT_BODY)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::t1()),
                )
                .child("of the following conditions:"),
        )
        .when(!has_group, |el| {
            el.child(
                theme::control("album-builder-add-group")
                    .group("builder-match-action")
                    .debug_selector(|| "album-builder-add-group".to_string())
                    .role(Role::Button)
                    .aria_label(t("smart_album.add_group"))
                    .h(px(30.0))
                    .px(px(11.0))
                    .rounded(theme::RADIUS_MD)
                    .border_color(if focus == DraftFocus::AddGroup {
                        theme::focus_ring()
                    } else {
                        theme::line()
                    })
                    .child(
                        render_icon(Icon::Layers, theme::ICON_SM, theme::t2())
                            .group_hover("builder-match-action", |s| s.text_color(theme::t1())),
                    )
                    .child(t("smart_album.add_group"))
                    .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                        this.add_draft_sub_group(cx);
                    })),
            )
        })
}

/// Scrollable condition list sitting directly on the dialog surface (no nested
/// card wrapper), containing top-level rows and the optional sub-group.
fn render_conditions_box(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let draft = &app.album_draft;
    // No top-level rows: the row "+" buttons are gone with them, so the
    // empty state keeps a way to add one, even beside a sub-group.
    let no_rows = draft.rows.is_empty();
    let has_group = draft.sub_group.is_some();

    div()
        .id("album-builder-scroll-content")
        .debug_selector(|| "album-builder-conditions".to_string())
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .track_scroll(&draft.scroll)
        .p(px(4.0))
        .gap(px(10.0))
        .flex()
        .flex_col()
        .when(no_rows, |el| {
            el.child(render_empty_conditions(draft.focus, has_group, cx))
        })
        .children(
            draft
                .rows
                .iter()
                .enumerate()
                .map(|(i, row)| rows::render_row(app, i, row, cx)),
        )
        .children(
            draft
                .sub_group
                .as_ref()
                .map(|group| rows::render_sub_group(app, group, cx)),
        )
}

/// Says what matches with no top-level conditions, plus the way back to one.
fn render_empty_conditions(
    focus: DraftFocus,
    has_group: bool,
    cx: &mut Context<LuminaApp>,
) -> impl IntoElement {
    div()
        .debug_selector(|| "album-builder-empty".to_string())
        .px(px(12.0))
        .py(px(10.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .text_size(theme::TEXT_BODY)
        .text_color(theme::t2())
        .child(t(if has_group {
            "smart_album.only_group"
        } else {
            "smart_album.no_conditions"
        }))
        .child(rows::square_button(
            "album-rule-add-empty".to_string(),
            Icon::Plus,
            t("smart_album.add_condition"),
            focus == DraftFocus::Add(0),
            |this, cx| this.add_draft_row_after(0, cx),
            cx,
        ))
}

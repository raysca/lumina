//! The builder's lower half: the non-clipping 8-slot live preview strip and
//! the footer band with match count, Cancel and Save/Create.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::app::smart_draft::DraftFocus;
use crate::app::state::AlbumDraftState;
use crate::i18n::{count, t, t_with};
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::page_header::text_marker;
use crate::LuminaApp;

const TILE_H: f32 = 90.0;
const PREVIEW_SLOTS: usize = 8;

/// The footer's status and its colour: the count, or why OK is disabled.
pub(crate) fn footer_status(draft: &AlbumDraftState) -> (String, Rgba) {
    match draft.match_count {
        None if draft.problem.is_some() => (
            t_with(
                "smart_album.cant_run",
                &[draft.problem.as_deref().unwrap_or_default()],
            ),
            theme::danger(),
        ),
        None => (t("smart_album.fix_conditions"), theme::danger()),
        Some(0) => (t("smart_album.no_matches"), theme::t1()),
        Some(1) => (t("smart_album.matches_one"), theme::t1()),
        Some(n) => (
            t("smart_album.matches_other").replace("{n}", &count(n)),
            theme::t1(),
        ),
    }
}

/// "+N" for the matches beyond the shown tiles; `None` when all fit in 8 slots.
pub(crate) fn more_label(matches: Option<usize>, shown: usize) -> Option<String> {
    let rest = matches?.checked_sub(shown).filter(|n| *n > 0)?;
    Some(format!("+{}", count(rest)))
}

/// The primary button: "Create Smart Album", or "Save Smart Album" when editing.
pub(crate) fn save_label(editing: bool) -> String {
    t(if editing {
        "smart_album.save"
    } else {
        "smart_album.create"
    })
}

/// Up to 8 equal-width preview slots: when > 8 items match, renders 7 tiles +
/// the "+N more" slot so the "+N" card never clips on the right edge.
pub(super) fn render_preview(app: &LuminaApp) -> impl IntoElement {
    let draft = &app.album_draft;
    let textures = app.grid_state.as_ref().map(|state| &state.texture_cache);
    let has_more = draft.match_count.is_some_and(|n| n > PREVIEW_SLOTS);
    let tile_limit = if has_more {
        PREVIEW_SLOTS - 1
    } else {
        PREVIEW_SLOTS
    };
    let shown_items = &draft.preview[..draft.preview.len().min(tile_limit)];

    let mut slots: Vec<AnyElement> = shown_items
        .iter()
        .map(|item| {
            let id = item.id;
            let texture = textures.and_then(|cache| cache.lock().get(&id).map(|t| t.image.clone()));
            if texture.is_none() {
                app.queue_thumbnail_request(id);
            }
            div()
                .debug_selector(move || format!("album-builder-preview-{}", id.0))
                .flex_1()
                .min_w_0()
                .h(px(TILE_H))
                .rounded(theme::RADIUS_MD)
                .overflow_hidden()
                .bg(theme::bg_2())
                .border_1()
                .border_color(theme::line())
                .children(texture.map(|t| img(t).size_full().object_fit(ObjectFit::Cover)))
                .into_any_element()
        })
        .collect();

    if has_more {
        if let Some(more) = more_label(draft.match_count, shown_items.len()) {
            let marker = text_marker("album-builder-more", &more.clone().into());
            slots.push(
                div()
                    .debug_selector(|| "album-builder-more".to_string())
                    .flex_1()
                    .min_w_0()
                    .h(px(TILE_H))
                    .rounded(theme::RADIUS_MD)
                    .bg(theme::bg_2())
                    .border_1()
                    .border_color(theme::line_2())
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .children(marker)
                    .child(
                        div()
                            .font_family(theme::FONT_SANS)
                            .font_features(theme::tabular_figures())
                            .text_size(theme::TEXT_BODY)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::t1())
                            .child(more),
                    )
                    .child(
                        div()
                            .text_size(theme::TEXT_CAPTION)
                            .text_color(theme::t3())
                            .child(t("smart_album.more")),
                    )
                    .into_any_element(),
            );
        }
    }

    // Pad remaining slots with invisible spacers so tiles keep consistent size.
    while slots.len() < PREVIEW_SLOTS {
        slots.push(div().flex_1().min_w_0().h(px(TILE_H)).into_any_element());
    }

    let strip = if draft.match_count == Some(0) {
        div()
            .debug_selector(|| "album-builder-preview-empty".to_string())
            .h(px(TILE_H))
            .rounded(theme::RADIUS_MD)
            .bg(theme::bg_2())
            .border_1()
            .border_color(theme::line())
            .flex()
            .items_center()
            .justify_center()
            .text_size(theme::TEXT_SMALL)
            .text_color(theme::t3())
            .child(t("smart_album.preview_empty"))
    } else {
        div()
            .w_full()
            .flex()
            .flex_row()
            .gap(px(8.0))
            .children(slots)
    };

    let ratio = draft.match_count.map(|total| {
        t("smart_album.showing_matches")
            .replace("{shown}", &count(shown_items.len()))
            .replace("{total}", &count(total))
    });

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .gap_2()
                        .child(theme::section_label(t("smart_album.live_preview")))
                        .child(
                            div()
                                .debug_selector(|| "album-builder-preview-help".to_string())
                                .text_size(theme::TEXT_SMALL)
                                .text_color(theme::t2())
                                .child(t("smart_album.preview_help")),
                        ),
                )
                .children(ratio.map(|label| {
                    div()
                        .debug_selector(|| "album-builder-preview-ratio".to_string())
                        .font_family(theme::FONT_SANS)
                        .font_features(theme::tabular_figures())
                        .text_size(theme::TEXT_CAPTION)
                        .text_color(theme::t3())
                        .child(label)
                })),
        )
        .child(strip)
}

/// A footer key hint: 20 tall, r5, sans tabular 11.
fn key_hint(label: String, bg: Rgba, color: Rgba) -> Div {
    div()
        .h(px(20.0))
        .px(px(6.0))
        .rounded(theme::RADIUS_SM)
        .bg(bg)
        .flex()
        .items_center()
        .font_family(theme::FONT_SANS)
        .font_features(theme::tabular_figures())
        .text_size(theme::TEXT_CAPTION)
        .text_color(color)
        .child(label)
}

/// The band under the dialog: count, then Cancel (Esc) and Create/Save (⏎).
pub(super) fn render_footer(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let draft = &app.album_draft;
    let valid = draft.match_count.is_some() && draft.problem.is_none();
    let (status, color) = footer_status(draft);
    let ring = |focused: bool| {
        if focused {
            theme::focus_ring()
        } else {
            theme::card_surface()
        }
    };
    let button = |id: &'static str, aria: SharedString| {
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .role(Role::Button)
            .aria_label(aria)
            .h(px(34.0))
            .px(px(14.0))
            .rounded(theme::RADIUS_MD)
            .border_1()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .text_size(theme::TEXT_BODY)
            .cursor_pointer()
    };
    let save_text: SharedString = save_label(draft.editing_album_id.is_some()).into();
    let save = button("album-builder-save", save_text.clone())
        .children(text_marker("album-builder-save", &save_text))
        .border_color(ring(draft.focus == DraftFocus::Save))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|b| {
            if valid {
                b.bg(theme::accent())
                    .text_color(theme::on_accent())
                    .hover(|s| s.bg(theme::accent_hover()))
                    .child(save_text.clone())
                    .child(key_hint(
                        "↵".into(),
                        theme::on_accent_kbd(),
                        theme::on_accent(),
                    ))
            } else {
                b.bg(theme::bg_3())
                    .text_color(theme::t3())
                    .cursor_default()
                    .child(save_text.clone())
            }
        })
        .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
            this.save_draft_smart_album(cx);
        }));
    let cancel_text: SharedString = t("smart_album.cancel").into();
    let cancel = button("album-builder-cancel", cancel_text.clone())
        .border_color(ring(draft.focus == DraftFocus::Cancel))
        .bg(theme::bg_3())
        .hover(|s| s.bg(theme::plate()))
        .text_color(theme::t1())
        .font_weight(FontWeight::MEDIUM)
        .child(cancel_text)
        .child(key_hint(
            t("smart_album.key_cancel"),
            theme::bg_0(),
            theme::t3(),
        ))
        .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
            this.close_album_builder(cx);
        }));

    div()
        .flex_none()
        .w_full()
        .h(px(64.0))
        .px(px(24.0))
        .bg(theme::bg_2())
        .border_t_1()
        .border_color(theme::line())
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .when(valid, |el| {
                    el.child(render_icon(Icon::Sparkles, theme::ICON_SM, theme::accent()))
                })
                .child(
                    div()
                        .debug_selector(|| "album-builder-count".to_string())
                        .text_size(theme::TEXT_BODY)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color)
                        .truncate()
                        .child(status),
                )
                .when(valid, |el| {
                    el.child(
                        div()
                            .text_size(theme::TEXT_SMALL)
                            .text_color(theme::t3())
                            .child(t("smart_album.stays_current")),
                    )
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .gap_2()
                .child(cancel)
                .child(save),
        )
}

//! Bookmarks on the video transport: scrub-bar markers and the popover that
//! lists, renames and deletes them. State and actions live in
//! `app/video_bookmarks.rs`; selectors are 0-based, in time order.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::app::text_input::TextTarget;
use crate::app::video_bookmarks::{bookmark_label, bookmark_time};
use crate::app::LuminaApp;
use crate::i18n::t;
use crate::theme;

/// Width of a marker's click target (20px desktop minimum); the drawn bar is narrower.
const MARKER_HIT: f32 = 20.0;

/// One marker per bookmark, absolute inside the scrub track. A bookmark past
/// the clip's end is drawn at the end of the track. Pressing one seeks and
/// does not start a scrub.
pub(super) fn render_markers(
    this: &LuminaApp,
    duration: f64,
    cx: &mut Context<LuminaApp>,
) -> Vec<Stateful<Div>> {
    if duration <= 0.0 {
        return Vec::new();
    }
    this.video
        .bookmarks
        .list
        .iter()
        .enumerate()
        .map(|(n, bookmark)| {
            let id = bookmark.id;
            let pct = (bookmark.position_ms as f64 / 1000.0 / duration).clamp(0.0, 1.0) as f32;
            let label = t("video.bookmark_marker").replace("{label}", &bookmark_label(bookmark));
            div()
                .id(ElementId::NamedInteger("bookmark-marker".into(), id as u64))
                .debug_selector(move || format!("video-bookmark-marker-{n}"))
                .role(Role::Button)
                .aria_label(label.clone())
                .tooltip(theme::tooltip_label(bookmark_label(bookmark)))
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(pct))
                .ml(px(-MARKER_HIT / 2.0))
                .w(px(MARKER_HIT))
                .flex()
                .justify_center()
                .cursor_pointer()
                .child(
                    div()
                        .w(px(4.0))
                        .h_full()
                        .rounded_full()
                        .bg(theme::accent_on_media())
                        .border_1()
                        .border_color(theme::bg_media()),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _e: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        this.seek_to_bookmark(id, cx);
                    }),
                )
        })
        .collect()
}

/// A small text action on a row.
fn row_action(id: ElementId, selector: String, label: String, danger: bool) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label.clone())
        .min_h(px(20.0))
        .px_2()
        .py_0p5()
        .flex()
        .items_center()
        .rounded(theme::RADIUS_SM)
        .text_size(theme::TEXT_CAPTION)
        .text_color(if danger { theme::danger() } else { theme::t2() })
        .hover(move |s| {
            if danger {
                s.bg(theme::danger_surface()).text_color(theme::on_danger())
            } else {
                s.bg(theme::bg_3()).text_color(theme::t1())
            }
        })
        .cursor_pointer()
        .child(label)
}

/// The bookmarks list, hanging above its transport button. The occluding
/// card keeps clicks from reaching the dismiss backdrop under it.
pub(super) fn render_popover(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let state = &this.video.bookmarks;
    let label = t("video.bookmarks");
    div()
        .id("video-bookmarks-popover")
        .debug_selector(|| "video-bookmarks-popover".to_string())
        .role(Role::Menu)
        .aria_label(label)
        .occlude()
        .absolute()
        .bottom(px(34.0))
        .right_0()
        .w(px(300.0))
        .max_h(px(260.0))
        .overflow_y_scroll()
        .bg(theme::bg_float())
        .border_1()
        .border_color(theme::line_rim())
        .rounded(theme::RADIUS_LG)
        .shadow_2xl()
        .p(px(4.0))
        .flex()
        .flex_col()
        .gap(px(1.0))
        .when(state.list.is_empty(), |card| {
            let text: SharedString = t("video.bookmarks_empty").into();
            card.child(
                div()
                    .px_3()
                    .py_2()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::t2())
                    .children(crate::views::page_header::text_marker(
                        "video-bookmarks-empty",
                        &text,
                    ))
                    .child(text),
            )
        })
        .children(state.list.iter().enumerate().map(|(n, bookmark)| {
            let id = bookmark.id;
            let key = id as u64;
            let renaming = state
                .renaming
                .is_some_and(|r| !r.in_panel && r.bookmark == id);
            let media = bookmark.media_id;
            let focused = state.focused == Some(n);
            let named = bookmark
                .name
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty());
            let text = bookmark_label(bookmark);
            div()
                .id(ElementId::NamedInteger("bookmark-row".into(), key))
                .debug_selector(move || format!("video-bookmark-row-{n}"))
                .role(Role::ListItem)
                .aria_label(format!("{text} {}", bookmark_time(bookmark.position_ms)))
                .px_2()
                .py_1()
                .rounded(theme::RADIUS_SM)
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .when(focused, |row| row.bg(theme::bg_3()))
                .hover(move |s| if focused { s } else { s.bg(theme::bg_2()) })
                .when(renaming, |row| {
                    row.child(
                        div()
                            .debug_selector(move || format!("video-bookmark-rename-{n}"))
                            .flex_1()
                            .min_w_0()
                            .text_size(theme::TEXT_SMALL)
                            .text_color(theme::t1())
                            .children(this.field_input_for(TextTarget::BookmarkRename)),
                    )
                })
                .when(!renaming, |row| {
                    row.child(
                        div()
                            .id(ElementId::NamedInteger("bookmark-seek".into(), key))
                            .debug_selector(move || format!("video-bookmark-seek-{n}"))
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .text_size(theme::TEXT_SMALL)
                            .text_color(theme::t1())
                            .cursor_pointer()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .when(!named, |d| d.font_features(theme::tabular_figures()))
                                    .child(text.clone()),
                            )
                            .when(named, |seek| {
                                seek.child(
                                    div()
                                        .flex_none()
                                        .font_features(theme::tabular_figures())
                                        .text_color(theme::t3())
                                        .child(bookmark_time(bookmark.position_ms)),
                                )
                            })
                            .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                                this.seek_to_bookmark(id, cx);
                            })),
                    )
                    .child(
                        row_action(
                            ElementId::NamedInteger("bookmark-rename".into(), key),
                            format!("video-bookmark-rename-btn-{n}"),
                            t("video.bookmark_rename"),
                            false,
                        )
                        .on_click(cx.listener(
                            move |this, _e: &ClickEvent, _w, cx| {
                                this.begin_bookmark_rename(media, id, false, cx);
                            },
                        )),
                    )
                    .child(
                        row_action(
                            ElementId::NamedInteger("bookmark-delete".into(), key),
                            format!("video-bookmark-delete-{n}"),
                            t("video.bookmark_delete"),
                            true,
                        )
                        .on_click(cx.listener(
                            move |this, _e: &ClickEvent, _w, cx| {
                                this.delete_bookmark(media, id, cx);
                            },
                        )),
                    )
                })
        }))
}

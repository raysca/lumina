//! The info panel's Bookmarks section: one row per bookmark of the selected
//! video, the last one the playhead passed highlighted; click jumps to it.

use gpui::prelude::FluentBuilder;
use gpui::*;
use lumina_core::MediaItem;
use std::sync::Arc;

use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::LuminaApp;

/// One bookmark row: its catalog id, 0-based index in time order, display
/// label, "m:ss" time, the scrub frame nearest it (if any) and whether it is
/// the one the playhead last passed.
pub(crate) struct BookmarkRow {
    pub(crate) index: usize,
    pub(crate) id: i64,
    pub(crate) label: String,
    pub(crate) time: String,
    pub(crate) thumb: Option<Arc<RenderImage>>,
    pub(crate) current: bool,
}

/// A bookmark row, shaped like a chapter row: 44px, thumb 50x28, label and
/// time; the current one is outlined in accent with a mark.
fn bookmark_row(
    weak_app: WeakEntity<LuminaApp>,
    item: MediaItem,
    row: BookmarkRow,
) -> Stateful<Div> {
    let n = row.index + 1;
    let bookmark_id = row.id;
    let selector = format!("inspector-bookmark-{n}");
    div()
        .id(ElementId::NamedInteger(
            "inspector-bookmark".into(),
            bookmark_id as u64,
        ))
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(format!("{}, {}", row.label, row.time))
        .tooltip(theme::tooltip_label(row.label.clone()))
        .h(px(44.0))
        .px(px(8.0))
        .rounded(theme::RADIUS_MD)
        .border_1()
        .border_color(if row.current {
            theme::accent()
        } else {
            theme::line()
        })
        .bg(if row.current {
            theme::bg_3()
        } else {
            theme::bg_0()
        })
        .hover(|s| s.bg(theme::bg_3()))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(match row.thumb {
            Some(image) => img(image)
                .flex_none()
                .w(px(50.0))
                .h(px(28.0))
                .rounded(theme::RADIUS_XS)
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            // No preview frame (yet): a neutral box.
            None => div()
                .flex_none()
                .w(px(50.0))
                .h(px(28.0))
                .rounded(theme::RADIUS_XS)
                .bg(theme::bg_2())
                .into_any_element(),
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .truncate()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(if row.current {
                            theme::accent()
                        } else {
                            theme::t1()
                        })
                        .when(row.current, |name| name.font_weight(FontWeight::MEDIUM))
                        .child(row.label),
                )
                .child(
                    div()
                        .font_family(theme::FONT_SANS)
                        .font_features(theme::tabular_figures())
                        .text_size(theme::TEXT_CAPTION)
                        .text_color(theme::t3())
                        .child(row.time),
                ),
        )
        .when(row.current, |r| {
            r.child(
                div()
                    .debug_selector(|| "inspector-bookmark-current".to_string())
                    .flex_none()
                    .child(render_icon(
                        Icon::AudioLines,
                        theme::ICON_SM,
                        theme::accent(),
                    )),
            )
        })
        .on_click(move |_e, _w, cx| {
            if let Some(app) = weak_app.upgrade() {
                app.update(cx, |this, cx| {
                    this.jump_to_panel_bookmark(&item, bookmark_id, cx)
                });
            }
        })
}

/// The Bookmarks section for `rows` (the caller skips it when empty).
pub(super) fn bookmarks_section(
    weak_app: WeakEntity<LuminaApp>,
    item: &MediaItem,
    rows: Vec<BookmarkRow>,
) -> Div {
    super::summary::section(
        "inspector.bookmarks",
        div().flex().flex_col().gap(px(6.0)).children(
            rows.into_iter()
                .map(|row| bookmark_row(weak_app.clone(), item.clone(), row)),
        ),
    )
    .debug_selector(|| "inspector-bookmarks".to_string())
}

//! The info panel's Bookmarks section: one row per bookmark of the selected
//! video, the last one the playhead passed highlighted; click jumps to it.

use gpui::prelude::FluentBuilder;
use gpui::*;
use lumina_core::MediaItem;
use std::sync::Arc;

use crate::app::text_input::FieldEditor;
use crate::i18n::t;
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
    /// This row's rename is open in the panel.
    pub(crate) renaming: bool,
    /// The rename field, drawn only while `renaming`.
    pub(crate) editor: Option<FieldEditor>,
}

/// A Rename or Delete action: a small text button that does not also jump.
fn row_action(
    id: ElementId,
    selector: String,
    verb: String,
    name: &str,
    danger: bool,
) -> Stateful<Div> {
    let label = format!("{verb}: {name}");
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label.clone())
        .tooltip(theme::tooltip_label(label))
        .flex_none()
        .px(px(6.0))
        .py(px(2.0))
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
        .child(verb)
}

/// A bookmark row, shaped like a chapter row: 44px, thumb 50x28, label and
/// time; the current one is outlined in accent with a mark.
fn bookmark_row(
    weak_app: WeakEntity<LuminaApp>,
    item: MediaItem,
    row: BookmarkRow,
    editable: bool,
) -> Stateful<Div> {
    let n = row.index + 1;
    let bookmark_id = row.id;
    let selector = format!("inspector-bookmark-{n}");
    let (media, name) = (item.id, row.label.clone());
    let (weak_rename, weak_delete) = (weak_app.clone(), weak_app.clone());
    let renaming = row.renaming;
    let editor = row.editor;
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
        .hover(move |s| {
            if row.current {
                s
            } else {
                s.bg(theme::bg_2()).border_color(theme::line_2())
            }
        })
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
                .child(match editor.filter(|_| renaming) {
                    Some(field) => div()
                        .debug_selector(move || format!("inspector-bookmark-rename-{n}"))
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::t1())
                        .child(field)
                        .into_any_element(),
                    None => div()
                        .truncate()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(if row.current {
                            theme::accent()
                        } else {
                            theme::t1()
                        })
                        .when(row.current, |name| name.font_weight(FontWeight::MEDIUM))
                        .child(row.label)
                        .into_any_element(),
                })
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
        .when(editable && !renaming, |r| {
            r.child(
                row_action(
                    ElementId::NamedInteger(
                        "inspector-bookmark-rename-btn".into(),
                        bookmark_id as u64,
                    ),
                    format!("inspector-bookmark-rename-btn-{n}"),
                    t("video.bookmark_rename"),
                    &name,
                    false,
                )
                .on_click(move |_e, _w, cx| {
                    cx.stop_propagation();
                    if let Some(app) = weak_rename.upgrade() {
                        app.update(cx, |this, cx| {
                            this.begin_bookmark_rename(media, bookmark_id, true, cx)
                        });
                    }
                }),
            )
            .child(
                row_action(
                    ElementId::NamedInteger("inspector-bookmark-delete".into(), bookmark_id as u64),
                    format!("inspector-bookmark-delete-{n}"),
                    t("video.bookmark_delete"),
                    &name,
                    true,
                )
                .on_click(move |_e, _w, cx| {
                    cx.stop_propagation();
                    if let Some(app) = weak_delete.upgrade() {
                        app.update(cx, |this, cx| this.delete_bookmark(media, bookmark_id, cx));
                    }
                }),
            )
        })
        .on_click(move |_e, _w, cx| {
            if renaming {
                return;
            }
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
    editable: bool,
) -> Div {
    super::summary::section(
        "inspector.bookmarks",
        div().flex().flex_col().gap(px(6.0)).children(
            rows.into_iter()
                .map(|row| bookmark_row(weak_app.clone(), item.clone(), row, editable)),
        ),
    )
    .debug_selector(|| "inspector-bookmarks".to_string())
}

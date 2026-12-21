//! The viewer's filmstrip: a bottom band of the items
//! around the current one. It reads only the cached view rows and the grid's
//! texture cache, so a frame never queries SQLite, and it renders a bounded
//! window however large the view is.

use std::ops::Range;

use gpui::prelude::FluentBuilder;
use gpui::*;
use lumina_core::{Flag, MediaId, MediaItem, MediaType};

use crate::app::LuminaApp;
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::marks::REJECTED_OPACITY;

/// Most thumbs the strip renders: 7 either side of the current one.
pub(crate) const FILMSTRIP_MAX: usize = 15;
/// Strip height, its top border included.
pub(crate) const FILMSTRIP_HEIGHT: f32 = 95.5;
const THUMB: f32 = 58.0;
const CURRENT: f32 = 74.0;
const GAP: f32 = 6.0;
const PAD_X: f32 = 20.0;
const THUMB_RADIUS: Pixels = theme::RADIUS_XS;

/// Whether the viewer shows the strip: an item at a view position, and not
/// immersive, in a slideshow or in edit mode.
pub(crate) fn filmstrip_shown(this: &LuminaApp) -> bool {
    this.selected_index.is_some()
        && this.grid_state.is_some()
        && !this.is_immersive_fullscreen
        && this.slideshow.is_none()
        && this.edits.session.is_none()
}

/// How many thumbs fit a stage `width` wide (odd, so the current thumb can
/// sit in the middle), at most [`FILMSTRIP_MAX`]. `None` (bounds not known
/// yet) gives the maximum.
pub(crate) fn filmstrip_slots(width: Option<f32>) -> usize {
    let Some(width) = width else {
        return FILMSTRIP_MAX;
    };
    let room = (width - PAD_X * 2.0 - CURRENT).max(0.0);
    let per_side = ((room / (THUMB + GAP)) as usize) / 2;
    (1 + per_side * 2).min(FILMSTRIP_MAX)
}

/// The indices to show: `slots` around `current`, shifted inward at the
/// ends of the view so no slot is empty and nothing wraps.
pub(crate) fn filmstrip_window(current: usize, count: usize, slots: usize) -> Range<usize> {
    let len = slots.min(count);
    let start = current
        .saturating_sub(len / 2)
        .min(count.saturating_sub(len));
    start..start + len
}

/// The strip, or nothing when it is hidden or the view has no position.
pub(crate) fn render(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> Option<AnyElement> {
    if !filmstrip_shown(this) {
        return None;
    }
    let (Some(current), Some(state)) = (this.selected_index, this.grid_state.as_ref()) else {
        return None;
    };
    let window = filmstrip_window(
        current,
        this.displayed_count(),
        filmstrip_slots(super::stage_width(this)),
    );
    // Cached rows only; until the view's fetch covers the window the strip
    // shows what it has.
    // The current thumb is matched by id: for one fetch after a trash or an
    // edit the rows can be stale while `selected_index` is already remapped.
    let selected = this.selected_item.as_ref().map(|item| item.id);
    let rows = this.displayed_rows(window.clone());
    let thumbs: Vec<_> = rows
        .iter()
        .zip(window.start..)
        .map(|(item, index)| {
            let texture = state
                .texture_cache
                .lock()
                .get(&item.id)
                .map(|t| t.image.clone());
            if texture.is_none() {
                // Skips ids already in flight or failed, so stepping queues
                // only the thumb entering the strip.
                this.queue_thumbnail_request_item(item);
            }
            let failed = this.missing_items.contains(&item.id) || state.is_failed(item.id);
            let flag = this.item_flag(item.id);
            thumb(
                item,
                index,
                selected == Some(item.id),
                flag,
                texture,
                failed,
                cx,
            )
        })
        .collect();
    // The strip is part of the viewer, not a hover overlay: it stays visible
    // while a video plays too.
    Some(
        div()
            .id("viewer-filmstrip")
            .debug_selector(|| "viewer-filmstrip".to_string())
            .flex_none()
            .w_full()
            .h(px(FILMSTRIP_HEIGHT))
            .border_t_1()
            .border_color(theme::line())
            .px(px(PAD_X))
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(GAP))
            .overflow_hidden()
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _w, cx| {
                // One wheel line steps one item; trackpad pixel deltas
                // accumulate so momentum feels controlled. Negative delta
                // moves the strip left (advancing forward).
                let (dx, dy) = match e.delta {
                    ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y)),
                    ScrollDelta::Lines(p) => (p.x * 36.0, p.y * 36.0),
                };
                let delta = if dx.abs() >= dy.abs() { -dx } else { -dy };
                let steps = this.viewer_state.step_from_filmstrip_scroll(delta);
                if steps != 0 {
                    let accum = this.viewer_state.filmstrip_scroll_accum;
                    this.navigate_selection(steps, cx);
                    this.viewer_state.filmstrip_scroll_accum = accum;
                }
                cx.stop_propagation();
            }))
            .children(thumbs)
            .into_any_element(),
    )
}

/// Compact 16×16 on-media corner pip for a contact-sheet filmstrip thumb.
fn strip_pip(selector: String, icon: Icon, color: Rgba) -> Div {
    div()
        .debug_selector(move || selector.clone())
        .size(px(16.0))
        .rounded(theme::RADIUS_XS)
        .bg(theme::media_scrim())
        .flex()
        .items_center()
        .justify_center()
        .child(render_icon(icon, theme::ICON_XS, color))
}

fn thumb(
    item: &MediaItem,
    index: usize,
    is_current: bool,
    flag: Flag,
    texture: Option<std::sync::Arc<RenderImage>>,
    failed: bool,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    let selector = if is_current {
        "viewer-filmstrip-current".to_string()
    } else {
        format!("viewer-filmstrip-thumb-{}", item.id.0)
    };
    let side = if is_current { CURRENT } else { THUMB };
    let id = item.id.0;
    let item_id = item.id;
    let is_video = item.media_type == MediaType::Video;
    let flag_pip = match flag {
        Flag::Pick => Some(strip_pip(
            format!("viewer-filmstrip-flag-{id}"),
            Icon::Check,
            theme::accent_on_media(),
        )),
        Flag::Reject => Some(strip_pip(
            format!("viewer-filmstrip-flag-{id}"),
            Icon::X,
            theme::danger_on_media(),
        )),
        Flag::Unflagged => None,
    };
    let fav_pip = item.is_favorite.then(|| {
        strip_pip(
            format!("viewer-filmstrip-fav-{id}"),
            Icon::HeartFilled,
            theme::on_media(),
        )
    });
    let has_top_marks = flag_pip.is_some() || fav_pip.is_some();
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(item.file_name.clone())
        .tooltip(theme::tooltip_label(item.file_name.clone()))
        .flex_none()
        .relative()
        .size(px(side))
        .rounded(THUMB_RADIUS)
        .overflow_hidden()
        .bg(theme::bg_2())
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .map(|thumb| match texture {
            Some(texture) => thumb.child(
                img(texture)
                    .debug_selector(move || format!("viewer-filmstrip-img-{id}"))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            ),
            // Missing on disk or undecodable: a glyph instead of a picture.
            None if failed => thumb.child(
                div()
                    .debug_selector(move || format!("viewer-filmstrip-failed-{id}"))
                    .child(render_icon(Icon::Image, theme::ICON_MD, theme::t3())),
            ),
            // Still decoding: the plain well.
            None => thumb,
        })
        // Whisper-quiet darkroom contact-sheet indicators: only marked frames
        // or video clips show a badge, read strictly from in-memory caches.
        .when(has_top_marks, |thumb| {
            thumb.child(
                div()
                    .absolute()
                    .top(px(3.0))
                    .right(px(3.0))
                    .flex()
                    .flex_row()
                    .gap(px(2.0))
                    .children(flag_pip)
                    .children(fav_pip),
            )
        })
        .when(is_video, |thumb| {
            thumb.child(
                div()
                    .absolute()
                    .bottom(px(3.0))
                    .left(px(3.0))
                    .child(strip_pip(
                        format!("viewer-filmstrip-video-{id}"),
                        Icon::Play,
                        theme::on_media(),
                    )),
            )
        })
        .map(|thumb| {
            if is_current {
                thumb.border_2().border_color(theme::accent()).shadow_md()
            } else if flag == Flag::Reject {
                // Rejected frames recede further in the contact sheet so a cull
                // reads at a glance, lifting on hover when hovered directly.
                thumb.opacity(REJECTED_OPACITY).hover(|s| s.opacity(0.75))
            } else {
                // Frame: the other thumbs show their picture at 55% and lift
                // on hover so scrubbing the strip gives immediate feedback.
                thumb.opacity(0.55).hover(|s| s.opacity(0.9))
            }
        })
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            if !is_current {
                this.open_filmstrip_item(item_id, index, cx);
            }
        }))
}

impl LuminaApp {
    /// A thumb click: opens exactly that item. `near` is where the strip
    /// drew it, which can be one fetch stale, so its position is looked up
    /// again in fresh navigation rows (one bounded read); an item that left
    /// the view meanwhile opens nothing.
    fn open_filmstrip_item(&mut self, id: MediaId, near: usize, cx: &mut Context<Self>) {
        let lo = near.saturating_sub(FILMSTRIP_MAX);
        let Some(&index) = self.positions_in(&[id], lo, near + FILMSTRIP_MAX).get(&id) else {
            return;
        };
        self.viewer_state.reset();
        self.stage_cue.clear();
        self.select_index(index, cx);
    }
}

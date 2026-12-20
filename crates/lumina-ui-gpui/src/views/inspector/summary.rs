//! Docked inspector body for a single item (Detail design): file header,
//! Capture, Rating & Label, Location and Tags. Full editing (caption, title,
//! date, location) stays in the tabbed Get Info window (⌘I, or Get Info in
//! the item's context menu).

use crate::app::text_input::FieldEditor;
use gpui::prelude::FluentBuilder;
use gpui::*;
use lumina_core::{MediaItem, MediaType};

use crate::i18n::{t, t_with};
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::inspector::body::format_bytes;
use crate::views::inspector::capture::{capture_rows, render_capture_row};
use crate::views::inspector::location_card::render_location_section;
use crate::views::inspector::summary_video::{render_video_sections, VideoPanel};
use crate::views::inspector::tabs::tags::{render_suggestions, Suggestion};
use crate::views::inspector::tabs::trash::render_trash_lifecycle;
use crate::LuminaApp;

use super::summary_tags::render_tags;

/// `focal_35mm` comes from `InfoDetails`, read off the UI thread; `None`
/// until it lands or when the file does not record it.
#[allow(clippy::too_many_arguments)]
pub fn render_summary_body(
    weak_app: WeakEntity<LuminaApp>,
    item: &MediaItem,
    tags: &[String],
    tag_input_active: bool,
    field_input: Option<FieldEditor>,
    (suggestions, suggestion_focus): (&[Suggestion], Option<usize>),
    is_trash: bool,
    rating: u8,
    star_pop: Option<(u8, ElementId)>,
    color_label: Option<u8>,
    flag: lumina_core::Flag,
    focal_35mm: Option<u32>,
    video: Option<VideoPanel>,
) -> AnyElement {
    let rows = capture_rows(item, focal_35mm);

    let body = div()
        .id("inspector-summary-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(render_file_header(item))
        .children(
            video
                .map(|panel| render_video_sections(weak_app.clone(), item, panel))
                .into_iter()
                .flatten(),
        )
        // Rows are omitted one by one and the section with them: no "—" rows.
        .when(!rows.is_empty(), |body| {
            body.child(
                section(
                    "inspector.capture",
                    div()
                        .flex()
                        .flex_col()
                        .children(rows.into_iter().map(render_capture_row)),
                )
                .debug_selector(|| "inspector-capture".to_string()),
            )
        })
        .child(section(
            "inspector.rating",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(render_stars(weak_app.clone(), rating, star_pop))
                        .child(render_flag_pills(weak_app.clone(), flag)),
                )
                .child(render_label_dots(weak_app.clone(), color_label)),
        ))
        .children(render_location_section(weak_app.clone(), item))
        .child(section(
            "inspector.tags",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(render_tags(
                    weak_app.clone(),
                    tags,
                    tag_input_active,
                    field_input,
                ))
                // Only while typing: the docked summary stays compact.
                .children(
                    tag_input_active
                        .then(|| {
                            render_suggestions(weak_app.clone(), suggestions, suggestion_focus)
                        })
                        .flatten(),
                ),
        ))
        .children(is_trash.then(|| render_trash_lifecycle(weak_app.clone())));

    div()
        .id("inspector-summary")
        .debug_selector(|| "inspector-summary".to_string())
        .size_full()
        .bg(theme::bg_1())
        .text_color(theme::t1())
        .flex()
        .flex_col()
        .child(body)
        .into_any_element()
}

/// Filename with its format badge, then the When line. A long name wraps
/// beside the badge, so the badge stays visible.
fn render_file_header(item: &MediaItem) -> Div {
    let dims =
        (item.width > 0 && item.height > 0).then(|| format!("{} × {}", item.width, item.height));
    let badge = format_badge(item);
    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(8.0))
                .child(
                    div()
                        .id("inspector-filename")
                        .debug_selector(|| "inspector-filename".to_string())
                        .flex_1()
                        // Lets a long name wrap instead of widening the panel.
                        .min_w(px(0.0))
                        .text_size(theme::TEXT_BODY)
                        .font_family(theme::FONT_SANS)
                        .font_features(theme::tabular_figures())
                        .text_color(theme::t1())
                        .child(item.file_name.clone()),
                )
                // No badge for a file without an extension.
                .when(!badge.is_empty(), |row| {
                    let label = match &dims {
                        Some(dims) => t_with("inspector.format_label_dims", &[&badge, dims]),
                        None => t_with("inspector.format_label", &[&badge]),
                    };
                    row.child(
                        div()
                            .id("inspector-format-badge")
                            .debug_selector(|| "inspector-format-badge".to_string())
                            .role(Role::Label)
                            .aria_label(label)
                            .flex_none()
                            .h(px(18.0))
                            .px(px(6.0))
                            .rounded(theme::RADIUS_SM)
                            .bg(theme::accent_soft())
                            .flex()
                            .items_center()
                            .text_size(theme::TEXT_CAPTION)
                            .font_family(theme::FONT_SANS)
                            .font_features(theme::tabular_figures())
                            .text_color(theme::accent())
                            .child(badge)
                            // Dimensions moved here from the old footer.
                            .when_some(dims, |badge, dims| {
                                badge.tooltip(theme::tooltip_label(dims))
                            }),
                    )
                }),
        )
        .child(
            div()
                .debug_selector(|| "inspector-when".to_string())
                .text_size(theme::TEXT_CAPTION)
                .font_family(theme::FONT_SANS)
                .font_features(theme::tabular_figures())
                .text_color(theme::t3())
                .child(when_line(item)),
        )
}

/// "RAW" for camera raw files, the resolution label ("4K") for a video of
/// known size, else the uppercased extension ("JPG", "MOV").
pub(crate) fn format_badge(item: &MediaItem) -> String {
    if item.media_type == MediaType::Raw {
        return "RAW".to_string();
    }
    if item.media_type == MediaType::Video && item.width > 0 && item.height > 0 {
        return resolution_label(item.width, item.height);
    }
    std::path::Path::new(&item.file_name)
        .extension()
        .map(|ext| ext.to_string_lossy().to_uppercase())
        .unwrap_or_default()
}

/// "Sat 14 Jun 2025 · 18:42:09 · 48.2 MB" (UTC, like the rest of the app).
pub(crate) fn when_line(item: &MediaItem) -> String {
    format!(
        "{} · {}",
        item.format_timestamp("%a %-d %b %Y · %H:%M:%S"),
        format_bytes(item.file_size)
    )
}

/// Section with the design title: 9.5/600 `t3`, uppercase in the catalog.
// ponytail: no letter spacing (design: 1); GPUI text has no tracking.
pub(super) fn section(title_key: &str, content: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_title(title_key))
        .child(content)
}

/// A section's title text, for sections with an action beside it.
pub(crate) fn section_title(title_key: &str) -> Div {
    div()
        .text_size(theme::TEXT_CAPTION)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::t3())
        .child(t(title_key))
}

/// `pop` is the star just set and its pop id (`motion::MarkPop`).
pub(super) fn render_stars(
    weak_app: WeakEntity<LuminaApp>,
    rating: u8,
    pop: Option<(u8, ElementId)>,
) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .children((1u8..=5).map(move |star| {
            let app = weak_app.clone();
            let filled = rating >= star;
            let color = if filled {
                theme::rating()
            } else {
                theme::rating_unset()
            };
            // 22px targets; clicking the current rating clears it.
            let star_label = if star == 1 {
                t("inspector.star_one")
            } else {
                t_with("inspector.star_other", &[&star.to_string()])
            };
            div()
                .id(ElementId::NamedInteger(
                    "inspector-star".into(),
                    star as u64,
                ))
                .group("inspector-star")
                .debug_selector(move || format!("inspector-star-{star}"))
                .role(Role::Button)
                .aria_label(star_label.clone())
                .aria_toggled(if filled {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .tooltip(theme::tooltip_label(star_label))
                .size(px(22.0))
                .rounded(theme::RADIUS_SM)
                .hover(|s| s.bg(theme::bg_2()))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(crate::motion::pop(
                    render_icon(
                        if filled { Icon::StarFilled } else { Icon::Star },
                        theme::ICON_SM,
                        color,
                    )
                    .when(!filled, |icon| {
                        icon.group_hover("inspector-star", |s| s.text_color(theme::rating()))
                    }),
                    pop.clone().filter(|(s, _)| *s == star).map(|(_, id)| id),
                ))
                .on_click(move |_e, _w, cx| {
                    if let Some(app) = app.upgrade() {
                        app.update(cx, |this, cx| this.set_rating_selected(star, cx));
                    }
                })
        }))
}

fn render_flag_pills(weak_app: WeakEntity<LuminaApp>, flag: lumina_core::Flag) -> Div {
    let pill = |id: &'static str,
                target: lumina_core::Flag,
                icon: Icon,
                label: String,
                active_color: Rgba| {
        let on = flag == target;
        let app = weak_app.clone();
        div()
            .id(id)
            .group("inspector-flag-pill")
            .debug_selector(move || id.to_string())
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .tooltip(theme::tooltip_label(label))
            .size(px(22.0))
            .rounded(theme::RADIUS_SM)
            .hover(|s| s.bg(theme::bg_2()))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(
                render_icon(
                    icon,
                    theme::ICON_SM,
                    if on { active_color } else { theme::t3() },
                )
                .when(!on, |el| {
                    el.group_hover("inspector-flag-pill", |s| s.text_color(theme::t1()))
                }),
            )
            .on_click(move |_e, _w, cx| {
                if let Some(app) = app.upgrade() {
                    app.update(cx, |this, cx| this.set_flag_selected(target, cx));
                }
            })
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(pill(
            "inspector-flag-pick",
            lumina_core::Flag::Pick,
            Icon::Check,
            format!("{} (P)", t("command.flag_pick")),
            theme::positive(),
        ))
        .child(pill(
            "inspector-flag-reject",
            lumina_core::Flag::Reject,
            Icon::X,
            format!("{} (X)", t("command.flag_reject")),
            theme::danger(),
        ))
}

fn render_label_dots(weak_app: WeakEntity<LuminaApp>, color_label: Option<u8>) -> Div {
    let current = color_label.unwrap_or(0);
    div()
        .flex()
        .flex_row()
        .items_center()
        .children(theme::label_options().into_iter().map(move |label| {
            let app = weak_app.clone();
            let idx = label.0;
            // "No label" clears; the active colour toggles off
            // (`set_color_label_selected`).
            theme::label_swatch("inspector-label", label, current == idx).on_click(
                move |_e, _w, cx| {
                    if let Some(app) = app.upgrade() {
                        app.update(cx, |this, cx| this.set_color_label_selected(idx, cx));
                    }
                },
            )
        }))
}

/// "4K", "1080p" or "1920 × 1080" for the video strip.
pub(crate) fn resolution_label(width: u32, height: u32) -> String {
    match width.min(height) {
        2160 => "4K".to_string(),
        1440 | 1080 | 720 => format!("{}p", width.min(height)),
        _ => format!("{width} × {height}"),
    }
}

/// "Lisbon, Lisboa, PT": city, region (when it differs) and country code.
// ponytail: no neighbourhood or country names; the offline geocoder only
// has city, admin1 and ISO code.
pub(crate) fn place_line(item: &MediaItem) -> Option<String> {
    let city = item.city.as_ref()?;
    let mut parts = vec![city.clone()];
    if let Some(region) = item.admin1_region.as_ref().filter(|r| *r != city) {
        parts.push(region.clone());
    }
    parts.extend(item.country_code.clone());
    Some(parts.join(", "))
}

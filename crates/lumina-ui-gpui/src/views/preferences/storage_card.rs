//! Settings › Library's storage card: what the library
//! takes on disk, as a stacked bar of photos, videos, downloads, the
//! thumbnail cache and (with the volume known) the volume's other files, a
//! legend, and Clear cache.

use gpui::*;

use super::rows::focus_border;
use crate::app::library_storage::LibraryStorage;
use crate::app::preferences::SettingsButton;
use crate::app::types::format_bytes;
use crate::app::LuminaApp;
use crate::icons::{render_icon, Icon};
use crate::theme;

/// One part of the bar and the legend.
struct Part {
    name: &'static str,
    label: &'static str,
    color: Rgba,
    bytes: u64,
}

pub(super) fn render_storage_card(
    app: &LuminaApp,
    storage: &LibraryStorage,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    let (summary, cache) = (storage.summary, storage.cache.bytes);
    // ponytail: the design names no chart colours; the label blue and
    // purple stand in for its chart-blue and chart-violet.
    let mut parts = vec![
        Part {
            name: "photos",
            label: "Photos",
            color: theme::accent(),
            bytes: summary.photo_bytes,
        },
        Part {
            name: "videos",
            label: "Videos",
            color: theme::label_blue(),
            bytes: summary.video_bytes,
        },
        Part {
            name: "downloads",
            label: "Downloads",
            color: theme::label_purple(),
            bytes: summary.download_bytes,
        },
        Part {
            name: "cache",
            label: "Cache",
            color: theme::t3(),
            bytes: cache,
        },
    ];
    // "X of Y used" is the volume; without it, the library's own files.
    let used = match storage.capacity {
        Some((total, available)) => format!(
            "{} of {} used",
            format_bytes(total.saturating_sub(available)),
            format_bytes(total)
        ),
        None => format_bytes(storage.library_bytes()),
    };
    // With the volume known, the segments are the library's parts plus
    // Other files, together the "X of Y used"; the free space is the bg-3
    // track. Without it the bar is a breakdown of the library's four parts.
    let sum: u64 = parts.iter().map(|p| p.bytes).sum();
    let whole = match storage.capacity {
        Some((total, _)) => total.max(sum),
        None => sum,
    };
    // Everything else on the volume, so the filled bar is the "X used" the
    // header reads rather than a sliver for the library alone.
    if let Some((total, available)) = storage.capacity {
        let other = total.saturating_sub(available).saturating_sub(sum);
        if other > 0 {
            parts.push(Part {
                name: "other",
                label: "Other files",
                // Half-strength `t3`: it reads on the track yet stays
                // apart from Cache's full `t3`.
                color: Rgba {
                    a: 0.5,
                    ..theme::t3()
                },
                bytes: other,
            });
        }
    }
    let bar = div()
        .debug_selector(|| "settings-storage-bar".to_string())
        .w_full()
        .h(px(10.0))
        .rounded_full()
        .overflow_hidden()
        .bg(theme::bg_3())
        .flex()
        .flex_row()
        .children(parts.iter().filter(|p| p.bytes > 0).map(|p| {
            let name = p.name;
            div()
                .debug_selector(move || format!("settings-storage-seg-{name}"))
                .h_full()
                .flex_shrink_0()
                .w(relative(p.bytes as f32 / whole as f32))
                .bg(p.color)
        }));
    let legend = div()
        .flex()
        .flex_row()
        .flex_wrap()
        // A narrow window wraps the legend; its lines sit close together.
        .gap_x(px(16.0))
        .gap_y(px(6.0))
        .children(parts.iter().map(|p| {
            let marker = format!("{} {}", p.label, format_bytes(p.bytes));
            div()
                .debug_selector(move || format!("settings-storage-legend-text:{marker}"))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(div().size(px(8.0)).rounded_full().bg(p.color))
                .child(
                    div()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::t2())
                        .child(p.label),
                )
                .child(
                    div()
                        .font_family(theme::FONT_SANS)
                        .font_features(theme::tabular_figures())
                        .text_size(theme::TEXT_CAPTION)
                        .text_color(theme::t3())
                        .child(format_bytes(p.bytes)),
                )
        }));
    // A second press while clearing does nothing; say why.
    let clear_label = if app.preferences_cache_job.clearing {
        "Clearing…".to_string()
    } else {
        format!("Clear Cache · {}", format_bytes(cache))
    };
    let clear_marker = clear_label.clone();
    let button = SettingsButton::StorageCardClear;
    let clear = div()
        .id(button.selector())
        .debug_selector(move || button.selector())
        .role(Role::Button)
        .aria_label(SharedString::from(clear_label.clone()))
        .h(px(28.0))
        .px(px(10.0))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .rounded(theme::RADIUS_LG)
        .border_1()
        .border_color(focus_border(app, button, transparent_black()))
        .bg(theme::bg_2())
        .hover(|s| s.bg(theme::bg_3()))
        .cursor_pointer()
        .whitespace_nowrap()
        .text_size(theme::TEXT_SMALL)
        .text_color(theme::t1())
        .child(render_icon(Icon::Eraser, theme::ICON_XS, theme::t2()))
        .child(
            div()
                .debug_selector(move || format!("settings-storage-clear-cache-text:{clear_marker}"))
                .child(clear_label),
        )
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            button.press(this, cx);
        }));

    div()
        .id("settings-storage-card")
        .debug_selector(|| "settings-storage-card".to_string())
        .flex()
        .flex_col()
        .gap(px(13.0))
        .p(px(16.0))
        .rounded(theme::RADIUS_XL)
        .border_1()
        .border_color(theme::line())
        .bg(theme::bg_1())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(render_icon(Icon::HardDrive, theme::ICON_SM, theme::t2()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(theme::TEXT_BODY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::t1())
                        .child("Library storage"),
                )
                .child({
                    let marker = used.clone();
                    div()
                        .debug_selector(move || format!("settings-storage-used-text:{marker}"))
                        // A narrow window cuts it rather than wrapping it.
                        .min_w_0()
                        .truncate()
                        .font_family(theme::FONT_SANS)
                        .font_features(theme::tabular_figures())
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::t2())
                        .child(used)
                })
                // In the header, so the legend below has the full width.
                .child(clear),
        )
        .child(bar)
        .child(legend)
}

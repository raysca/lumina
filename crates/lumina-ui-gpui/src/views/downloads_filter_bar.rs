//! The Downloads screen's filter bar: one chip per [`DownloadFilter`] with
//! its count (an empty one is muted and shows none), the concurrency limit
//! and a settings button. ←/→ move between the chips (see
//! `app/downloads/screen.rs`).

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::app::downloads::DownloadFilter;
use crate::app::preferences::PreferencesTab;
use crate::i18n::{t, t_with};
use crate::icons::{render_icon, Icon};
use crate::theme::{self, ChipKind};
use crate::views::page_header::text_marker;
use crate::LuminaApp;

/// Below this main-area width the limits text hides, before the chips
/// start to scroll.
const LIMITS_MIN_WIDTH: f32 = 900.0;

/// The bar under the top bar: 51.5 high, 28 side padding, bottom border.
/// The chips scroll sideways when the area is narrow.
pub(crate) fn render(app: &LuminaApp, window: &Window, cx: &mut Context<LuminaApp>) -> Div {
    let main_width = crate::views::grid::center_pane_width(
        window.viewport_size().width.into(),
        app.sidebar_width,
        app.sidebar_collapsed,
        false,
        None,
    );
    let selected = app.downloads.filter;
    let chips = DownloadFilter::ALL.into_iter().map(|filter| {
        let key = filter.key();
        let on = filter == selected;
        let label = t(&format!("downloads.filter_{key}"));
        let count = app.download_filter_count(filter);
        // An empty filter stays clickable but recedes: muted, with no "0".
        let empty = count == 0 && !on;
        let ink = if on {
            theme::t1()
        } else if empty {
            theme::t3()
        } else {
            theme::t2()
        };
        theme::chip(
            SharedString::from(format!("downloads-filter-{key}")),
            ChipKind::Normal,
        )
        .debug_selector(move || format!("downloads-filter-{key}"))
        .role(Role::Tab)
        .aria_label(SharedString::from(label.clone()))
        .aria_selected(on)
        .flex_shrink_0()
        .cursor_pointer()
        .text_color(ink)
        .when(on, |chip| {
            chip.bg(theme::accent_soft()).border_color(theme::accent())
        })
        .when(!on, |chip| chip.hover(|s| s.bg(theme::bg_3())))
        .children(text_marker(
            "downloads-filter-count",
            &format!("{key} {count}").into(),
        ))
        .child(render_icon(
            filter.icon(),
            theme::ICON_SM,
            if on { theme::accent() } else { ink },
        ))
        .child(label)
        .when(!empty, |chip| {
            chip.child(
                div()
                    .debug_selector(move || format!("downloads-filter-{key}-count"))
                    .font_family(theme::FONT_SANS)
                    .font_features(theme::tabular_figures())
                    .text_size(theme::TEXT_CAPTION)
                    .text_color(if on { theme::accent() } else { theme::t3() })
                    .child(crate::i18n::count(count)),
            )
        })
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            this.set_download_filter(filter, cx);
        }))
    });
    // ponytail: no speed cap yet.
    let limits: SharedString = t_with(
        "downloads.limits",
        &[&app.config.download_concurrency.to_string()],
    )
    .into();
    let settings_label = t("downloads.settings");
    div()
        .debug_selector(|| "downloads-filter-bar".to_string())
        .w_full()
        .h(px(51.5))
        .flex_shrink_0()
        .px(px(28.0))
        .border_b_1()
        .border_color(theme::line())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .id("downloads-filters")
                .role(Role::TabList)
                .aria_label(SharedString::from(t("downloads.filters")))
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_x_scroll()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .children(chips),
        )
        .when(main_width >= LIMITS_MIN_WIDTH, |bar| {
            bar.child(
                div()
                    .debug_selector(|| "downloads-limits".to_string())
                    .flex_shrink_0()
                    .font_family(theme::FONT_SANS)
                    .font_features(theme::tabular_figures())
                    .text_size(theme::TEXT_CAPTION)
                    .text_color(theme::t3())
                    .children(text_marker("downloads-limits", &limits))
                    .child(limits.clone()),
            )
        })
        .child(
            div()
                .id("downloads-settings")
                .debug_selector(|| "downloads-settings".to_string())
                .role(Role::Button)
                .aria_label(SharedString::from(settings_label.clone()))
                .tooltip(theme::tooltip_label(settings_label))
                .size(px(28.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::RADIUS_LG)
                .border_1()
                .border_color(theme::line())
                .bg(theme::bg_2())
                .hover(|s| s.bg(theme::bg_3()))
                .cursor_pointer()
                .child(render_icon(Icon::Settings2, theme::ICON_SM, theme::t2()))
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.open_preferences_at(PreferencesTab::Downloads, cx);
                })),
        )
}

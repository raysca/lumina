//! The video transport's speed and audio-track menus.

use super::utils::format_playback_speed;
use crate::app::LuminaApp;
use crate::i18n::t;
use crate::icons::{render_icon, Icon};
use crate::theme;
use gpui::prelude::FluentBuilder;
use gpui::*;

/// Speed menu, hanging above the speed pill.
pub(super) fn render_speed_menu(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    div()
        .id("video-speed-popover")
        .debug_selector(|| "video-speed-popover".to_string())
        .role(Role::Menu)
        .aria_label(t("video.speed"))
        .occlude()
        .absolute()
        .bottom(px(34.0))
        .left_0()
        .w(px(106.0))
        .bg(theme::bg_float())
        .border_1()
        .border_color(theme::line_rim())
        .rounded(theme::RADIUS_LG)
        .shadow_2xl()
        .p(px(4.0))
        .flex()
        .flex_col()
        .gap(px(1.0))
        .children(crate::config::VIDEO_SPEEDS.into_iter().map(|rate| {
            let is_cur = (this.video.playback_speed - rate).abs() < 0.05;
            let label = format_playback_speed(rate);
            div()
                .id(ElementId::NamedInteger(
                    "speed-opt".into(),
                    (rate * 100.0) as u64,
                ))
                .role(Role::MenuItemRadio)
                .aria_toggled(if is_cur {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .aria_label(label.clone())
                .px_2()
                .py_1()
                .rounded(theme::RADIUS_SM)
                .hover(|s| s.bg(theme::bg_3()))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .text_size(theme::TEXT_SMALL)
                .font_family(theme::FONT_SANS)
                .font_features(theme::tabular_figures())
                .text_color(if is_cur { theme::accent() } else { theme::t1() })
                .child(if is_cur {
                    div().flex().items_center().child(render_icon(
                        Icon::Check,
                        theme::ICON_XS,
                        theme::accent(),
                    ))
                } else {
                    div().w(px(12.0))
                })
                .child(label)
                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                    this.set_video_speed(rate, cx);
                }))
        }))
}

/// The Audio menu button; shown only when the file offers a choice. Its
/// keyboard path is the palette's "Audio Track: {name}" rows.
/// The HUD's 28px pill: speed and audio share this shape.
pub(super) fn hud_pill(
    id: &'static str,
    selector: &'static str,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        .debug_selector(move || selector.to_string())
        .role(Role::Button)
        .aria_label(label.clone())
        .tooltip(theme::tooltip_label(label))
        .h(px(28.0))
        .px(px(10.0))
        .rounded(theme::RADIUS_MD)
        .flex()
        .items_center()
        .hover(|s| s.bg(theme::bg_3()).text_color(theme::t1()))
        .cursor_pointer()
}

pub(super) fn render_audio_button(
    this: &LuminaApp,
    cx: &mut Context<LuminaApp>,
) -> impl IntoElement {
    let open = this.video.tracks.audio_menu_open;
    hud_pill(
        "video-audio-btn",
        "video-audio",
        t("video.audio_menu_tooltip"),
    )
    .aria_expanded(open)
    .when(open, |b| b.bg(theme::bg_3()))
    .text_size(theme::TEXT_SMALL)
    .text_color(if open { theme::t1() } else { theme::t2() })
    .child(t("video.audio_menu"))
    .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
        this.toggle_audio_menu(cx);
    }))
}

/// Audio track menu, hanging above the Audio button like the speed menu.
pub(super) fn render_audio_menu(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let tracks = &this.video.tracks;
    // Asked while the menu is open, not cached at load (see current_audio_track).
    let playing = this.current_audio_track();
    div()
        .id("video-audio-popover")
        .debug_selector(|| "video-audio-popover".to_string())
        .role(Role::Menu)
        .aria_label(t("video.audio_menu_tooltip"))
        .occlude()
        .absolute()
        .bottom(px(34.0))
        .right_0()
        .min_w(px(160.0))
        .max_w(px(280.0))
        .bg(theme::bg_float())
        .border_1()
        .border_color(theme::line_rim())
        .rounded(theme::RADIUS_LG)
        .shadow_2xl()
        .p(px(4.0))
        .flex()
        .flex_col()
        .gap(px(1.0))
        .children((0..tracks.audio.len()).map(|index| {
            let is_cur = playing == Some(index);
            let name = tracks.audio_name(index);
            div()
                .id(ElementId::NamedInteger("audio-opt".into(), index as u64))
                .debug_selector(move || format!("video-audio-track-{index}"))
                .role(Role::MenuItemRadio)
                .aria_toggled(if is_cur {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .aria_label(name.clone())
                .px_2()
                .py_1()
                .rounded(theme::RADIUS_SM)
                .hover(|s| s.bg(theme::bg_3()))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .text_size(theme::TEXT_SMALL)
                .text_color(if is_cur { theme::accent() } else { theme::t1() })
                .child(if is_cur {
                    div()
                        .debug_selector(|| "video-audio-check".to_string())
                        .flex()
                        .items_center()
                        .child(render_icon(Icon::Check, theme::ICON_XS, theme::accent()))
                } else {
                    div().w(px(12.0))
                })
                .child(div().truncate().child(name))
                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                    this.select_audio_track(index, cx);
                }))
        }))
}

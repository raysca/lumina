//! The docked transport's controls row: Play, ±5 s and the time
//! on the left; speed, mute, audio, loop and full screen on the right. The
//! frame-step buttons are gone; `,` and `.` and the palette still step.

use gpui::prelude::FluentBuilder;
use gpui::*;
use std::cell::RefCell;
use std::rc::Rc;

use super::transport::{drag_tracker, scrub_fraction};
use super::utils::format_playback_speed;
use crate::app::types::format_clock;
use crate::app::LuminaApp;
use crate::i18n::t;
use crate::icons::{render_icon, Icon};
use crate::theme;

use super::transport_menus::{hud_pill, render_audio_button, render_audio_menu, render_speed_menu};

/// Height of the controls row.
pub(super) const CONTROLS_HEIGHT: f32 = 40.0;
/// Round transport buttons.
const BUTTON: f32 = 30.0;
/// The accent Play button.
const PLAY: f32 = 38.0;

/// A 30px round transport button with a 16px icon; the tooltip names the key.
/// Inactive icons rest in `t2` and lift to `t1` on hover so Play/Pause and
/// active toggles stay clear visual anchors.
fn round_button(id: &'static str, icon: Icon, label: String, on: bool) -> Stateful<Div> {
    let icon_el = render_icon(
        icon,
        theme::ICON_MD,
        if on { theme::t1() } else { theme::t2() },
    );
    div()
        .id(id)
        .group("video-transport-btn")
        .debug_selector(move || id.to_string())
        .role(Role::Button)
        .aria_label(label.clone())
        .tooltip(theme::tooltip_label(label))
        .flex_none()
        .size(px(BUTTON))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(on, |b| b.bg(theme::bg_3()))
        .hover(|s| s.bg(theme::bg_3()))
        .child(if on {
            icon_el
        } else {
            icon_el.group_hover("video-transport-btn", |s| s.text_color(theme::t1()))
        })
}

/// Add Bookmark and Bookmarks are offered for a playable clip, not one that
/// failed to load or plays in picture-in-picture.
fn bookmarks_offered(this: &LuminaApp) -> bool {
    !this.video.in_pip && !this.video_unplayable()
}

/// The controls row under the scrubber.
pub(super) fn render(
    this: &LuminaApp,
    current_time: f64,
    duration: f64,
    cx: &mut Context<LuminaApp>,
) -> Div {
    let video = &this.video;
    let (elapsed, total) = (
        format_clock(current_time, false),
        format_clock(duration, false),
    );
    let readout: SharedString = format!("{elapsed} / {total}").into();
    let play_label = t(if video.is_playing {
        "video.pause"
    } else {
        "video.play"
    });

    let left = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(14.0))
        .child(
            div()
                .id("video-play-btn")
                .debug_selector(|| "video-play".to_string())
                .role(Role::Button)
                .aria_label(play_label.clone())
                .tooltip(theme::tooltip_label(play_label))
                .flex_none()
                .size(px(PLAY))
                .rounded_full()
                .bg(theme::t1())
                .hover(|s| s.bg(theme::t2()))
                .flex()
                .justify_center()
                .items_center()
                .cursor_pointer()
                // Play and Pause cross-fade: each swap fades the new icon in.
                .child(crate::motion::fade_in(
                    render_icon(
                        if video.is_playing {
                            Icon::Pause
                        } else {
                            Icon::Play
                        },
                        theme::ICON_MD,
                        theme::bg_0(),
                    ),
                    ElementId::NamedInteger("video-play-icon".into(), video.is_playing as u64),
                    crate::motion::MOTION_FAST,
                ))
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.toggle_video_play(cx);
                })),
        )
        .child(
            round_button("video-seek-back", Icon::RotateCcw, t("video.back_5"), false).on_click(
                cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.seek_video_relative(-5.0, cx);
                }),
            ),
        )
        .child(
            round_button(
                "video-seek-fwd",
                Icon::RotateCw,
                t("video.forward_5"),
                false,
            )
            .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                this.seek_video_relative(5.0, cx);
            })),
        )
        .child(
            div()
                .id("video-time")
                .debug_selector(|| "video-time".to_string())
                .flex_none()
                .flex()
                .flex_row()
                .gap(px(4.0))
                .font_family(theme::FONT_SANS)
                .font_features(theme::tabular_figures())
                .text_size(theme::TEXT_SMALL)
                .children(crate::views::page_header::text_marker(
                    "video-time",
                    &readout,
                ))
                .child(div().text_color(theme::t1()).child(elapsed))
                .child(div().text_color(theme::t3()).child(format!("/ {total}"))),
        );

    let speed_active = video.speed_menu_open || (video.playback_speed - 1.0).abs() > 0.05;
    let speed = div()
        .relative()
        .child(
            hud_pill("video-speed-btn", "video-speed", t("video.speed"))
                .aria_expanded(video.speed_menu_open)
                .bg(theme::bg_2())
                .border_1()
                .border_color(theme::line())
                .when(video.speed_menu_open, |b| b.bg(theme::bg_3()))
                .font_family(theme::FONT_SANS)
                .font_features(theme::tabular_figures())
                .text_size(theme::TEXT_CAPTION)
                .text_color(if speed_active {
                    theme::t1()
                } else {
                    theme::t2()
                })
                .child(format_playback_speed(video.playback_speed))
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.toggle_video_speed_menu(cx);
                })),
        )
        .when(video.speed_menu_open, |zone| {
            zone.child(render_speed_menu(this, cx))
        });

    let right = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(speed)
        .child(
            round_button(
                "video-mute",
                if video.is_muted {
                    Icon::VolumeX
                } else {
                    Icon::Volume
                },
                t(if video.is_muted {
                    "video.unmute"
                } else {
                    "video.mute"
                }),
                video.is_muted,
            )
            .aria_toggled(if video.is_muted {
                Toggled::True
            } else {
                Toggled::False
            })
            .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                this.toggle_video_mute(cx);
            })),
        )
        .child(volume_slider(this, cx))
        .when(video.tracks.has_audio_choice(), |zone| {
            zone.child(
                div()
                    .relative()
                    .child(render_audio_button(this, cx))
                    .when(video.tracks.audio_menu_open, |zone| {
                        zone.child(render_audio_menu(this, cx))
                    }),
            )
        })
        .when(bookmarks_offered(this), |zone| {
            zone.child(
                round_button(
                    "video-set-thumbnail",
                    Icon::ImagePlus,
                    t("video.set_thumbnail"),
                    false,
                )
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.set_video_thumbnail_at_playhead(cx);
                })),
            )
            .child(
                round_button(
                    "video-bookmark-add",
                    Icon::BookmarkPlus,
                    t("video.bookmark_add"),
                    false,
                )
                .debug_selector(|| "video-bookmark-add".to_string())
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.add_bookmark_at_playhead(cx);
                })),
            )
            .child(
                div()
                    .relative()
                    .child(
                        round_button(
                            "video-bookmarks-btn",
                            Icon::Bookmark,
                            t("video.bookmarks"),
                            video.bookmarks.menu_open,
                        )
                        .debug_selector(|| "video-bookmarks-button".to_string())
                        .aria_expanded(video.bookmarks.menu_open)
                        .on_click(cx.listener(
                            |this, _e: &ClickEvent, _w, cx| {
                                this.toggle_bookmarks_menu(cx);
                            },
                        )),
                    )
                    .when(video.bookmarks.menu_open, |zone| {
                        zone.child(super::bookmarks::render_popover(this, cx))
                    }),
            )
        })
        .child(
            round_button(
                "video-loop",
                Icon::Repeat,
                t("video.loop"),
                video.is_looping,
            )
            .aria_toggled(if video.is_looping {
                Toggled::True
            } else {
                Toggled::False
            })
            .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                this.toggle_video_loop(cx);
            })),
        )
        .child(
            round_button(
                "video-fullscreen",
                if this.is_immersive_fullscreen {
                    Icon::Minimize
                } else {
                    Icon::Maximize
                },
                t("video.fullscreen"),
                this.is_immersive_fullscreen,
            )
            .aria_toggled(if this.is_immersive_fullscreen {
                Toggled::True
            } else {
                Toggled::False
            })
            .on_click(cx.listener(|this, _e: &ClickEvent, window, cx| {
                this.toggle_immersive_fullscreen(Some(window), cx);
            })),
        );

    div()
        .w_full()
        .h(px(CONTROLS_HEIGHT))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .child(left)
        .child(right)
}

/// The level the slider draws and reports to VoiceOver: 0 while muted, so
/// the fill and the spoken value agree with what is heard.
fn shown_volume(volume: f32, muted: bool) -> f32 {
    if muted {
        0.0
    } else {
        volume.clamp(0.0, 1.0)
    }
}

/// The 62x4 volume slider beside mute: press or drag sets the level; the
/// drag saves on release. Its keyboard path is ↑/↓ and the palette.
fn volume_slider(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    // The track is the first child; its prepaint bounds map pointer X.
    let track: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let label = t("video.volume");
    let level = shown_volume(this.video.volume, this.video.is_muted);
    let fill = if this.video.volume_drag {
        theme::accent()
    } else {
        theme::t1()
    };
    let knob = if this.video.volume_drag {
        theme::accent()
    } else if this.video.is_muted {
        theme::t3()
    } else {
        theme::t1()
    };
    div()
        .on_children_prepainted({
            let track = track.clone();
            move |bounds: Vec<Bounds<Pixels>>, _window, _cx| {
                if let Some(bounds) = bounds.first() {
                    *track.borrow_mut() = Some(*bounds);
                }
            }
        })
        .id("video-volume")
        .debug_selector(|| "video-volume".to_string())
        .role(Role::Slider)
        .aria_label(label.clone())
        .aria_numeric_value(f64::from(level))
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(1.0)
        .aria_numeric_value_step(0.1)
        .tooltip(theme::tooltip_label(label))
        .flex_none()
        .relative()
        .w(px(62.0))
        // 20px minimum desktop hit target over the 4px track.
        .h(px(20.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded_full()
                .bg(theme::volume_track())
                .child(
                    div()
                        .debug_selector(|| "video-volume-fill".to_string())
                        .h_full()
                        .w(relative(level))
                        .rounded_full()
                        .bg(fill),
                ),
        )
        // 10px circular handle centred on the current volume level.
        .child(
            div()
                .absolute()
                .top(px(5.0))
                .left(relative(level))
                .ml(px(-5.0))
                .size(px(10.0))
                .rounded_full()
                .bg(knob),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener({
                let track = track.clone();
                move |this, event: &MouseDownEvent, _w, cx| {
                    if let Some(level) = scrub_fraction(event.position, &track) {
                        this.begin_volume_drag(level as f32, cx);
                    }
                }
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _e: &MouseUpEvent, _w, cx| this.end_volume_drag(cx)),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _e: &MouseUpEvent, _w, cx| this.end_volume_drag(cx)),
        )
        .child(drag_tracker(
            this.video.volume_drag,
            cx.entity(),
            move |this, position, cx| {
                if let Some(level) = scrub_fraction(position, &track) {
                    this.apply_video_volume(level as f32, cx);
                }
            },
        ))
}

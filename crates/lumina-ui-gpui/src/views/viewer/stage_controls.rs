//! Controls that float over the viewer stage (v3): the Fit button and zoom
//! navigator while zoomed, and the previous/next buttons on the sides.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::*;

use super::transport::drag_tracker;
use crate::app::LuminaApp;
use crate::i18n::t;
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::viewer_state::{ViewerZoomPreset, ZOOM_MIN_SCALE};

/// Maps a window-space pointer position to normalized `(fx, fy)` coordinates
/// in `0.0..=1.0` inside the zoom navigator's overview image.
fn navigator_fraction(
    position: Point<Pixels>,
    bounds: &Rc<RefCell<Option<Bounds<Pixels>>>>,
) -> Option<(f32, f32)> {
    let bounds = (*bounds.borrow())?;
    let width: f32 = bounds.size.width.into();
    let height: f32 = bounds.size.height.into();
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let left: f32 = bounds.origin.x.into();
    let top: f32 = bounds.origin.y.into();
    let px_x: f32 = position.x.into();
    let px_y: f32 = position.y.into();
    Some((
        ((px_x - left) / width).clamp(0.0, 1.0),
        ((px_y - top) / height).clamp(0.0, 1.0),
    ))
}

/// While zoomed (v3): a round "Fit to window" button at the bottom and the
/// navigator (with Fit · Fill · 1:1 buttons) at the top right. At Fit the
/// stage shows no zoom chrome; pinch, ⌘-scroll, +/−, ⌘0–⌘4, ⌘K and Z zoom
/// (a plain scroll only pans when zoomed).
pub fn render_zoom_controls(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> Option<AnyElement> {
    let state = this.viewer_state;
    if state.zoom_scale <= ZOOM_MIN_SCALE {
        return None;
    }
    let fit = div()
        .absolute()
        .bottom(px(24.0))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            div()
                .id("viewer-zoom-fit")
                .debug_selector(|| "viewer-zoom-fit".to_string())
                .role(Role::Button)
                .aria_label(t("viewer.fit_to_window"))
                .tooltip(theme::tooltip_label(format!(
                    "{} (⌘0)",
                    t("viewer.fit_to_window")
                )))
                // Clicks on the button must not start a pan.
                .occlude()
                .size(px(40.0))
                .rounded_full()
                .bg(theme::hud_surface())
                .border_1()
                .border_color(theme::line_rim())
                .shadow_lg()
                .hover(|s| s.bg(theme::bg_3()))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .child(render_icon(Icon::Minimize, theme::ICON_MD, theme::t1()))
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.reset_viewer_zoom(cx);
                })),
        );
    Some(
        crate::motion::fade_in(
            div()
                .absolute()
                .inset_0()
                .child(fit)
                .children(render_navigator(this, cx)),
            "viewer-zoom-controls-in",
            crate::motion::MOTION_FAST,
        )
        .into_any_element(),
    )
}

const NAVIGATOR_EDGE: f32 = 180.0;
/// Gap from the navigator to the stage's top-right corner.
const NAVIGATOR_INSET: f32 = 16.0;

/// Overview (long edge 180px) of the picture with an amber rect on the
/// visible region, and the Fit · Fill · 1:1 preset buttons below it.
fn render_navigator(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> Option<AnyElement> {
    let (x, y, w, h) = this.viewer_state.visible_region()?;
    let canvas = this.viewer_state.canvas?;
    let image = this.viewer_image.clone()?;
    let aspect = canvas.fitted.0 / canvas.fitted.1;
    // Long edge 180px; the short edge keeps room for the zoom label.
    let (width, height) = if aspect >= 1.0 {
        (NAVIGATOR_EDGE, (NAVIGATOR_EDGE / aspect).max(24.0))
    } else {
        ((NAVIGATOR_EDGE * aspect).max(24.0), NAVIGATOR_EDGE)
    };
    // Windowed, the info panel is docked beside the stage; immersive, it
    // floats over the stage's right edge, so the navigator moves left of it.
    let right = if this.is_immersive_fullscreen && super::info_panel_shown(this) {
        super::INFO_PANEL_WIDTH + NAVIGATOR_INSET
    } else {
        NAVIGATOR_INSET
    };
    let presets = [
        (ViewerZoomPreset::Fit, "fit", "zoom.preset_fit"),
        (ViewerZoomPreset::Fill, "fill", "zoom.preset_fill"),
        (ViewerZoomPreset::Actual, "actual", "zoom.preset_actual"),
    ];
    let buttons = presets.map(|(preset, slug, key)| {
        let id = format!("viewer-zoom-preset-{slug}");
        let hint = t(&format!("{key}_hint"));
        let active = (this.viewer_state.zoom_scale - preset.scale(Some(canvas))).abs() < 0.005;
        theme::segmented_item(SharedString::from(id.clone()), active)
            .debug_selector(move || id.clone())
            // The viewer keeps its compact presets: 24 high, 8 px sides,
            // regular weight, idle text t2.
            .h(px(24.0))
            .px(px(8.0))
            .rounded(theme::RADIUS_SM)
            .text_size(theme::TEXT_SMALL)
            .font_weight(FontWeight::NORMAL)
            .text_color(if active { theme::t1() } else { theme::t2() })
            .role(Role::Button)
            .aria_label(hint.clone())
            .tooltip(theme::tooltip_label(hint))
            .child(t(key))
            .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                this.apply_viewer_zoom_preset(preset, cx);
            }))
    });
    let overview_bounds: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let dragging_nav = this.viewer_state.is_dragging_navigator;
    let nav_tip = t("viewer.navigator_tooltip");
    let overview = div()
        .on_children_prepainted({
            let overview_bounds = overview_bounds.clone();
            move |child_bounds: Vec<Bounds<Pixels>>, _window, _cx| {
                if let Some(bounds) = child_bounds.first() {
                    *overview_bounds.borrow_mut() = Some(*bounds);
                }
            }
        })
        .id("viewer-navigator")
        .debug_selector(|| "viewer-navigator".to_string())
        .role(Role::Slider)
        .aria_label(nav_tip.clone())
        .tooltip(theme::tooltip_label(nav_tip))
        .w(px(width))
        .h(px(height))
        .rounded(theme::RADIUS_SM)
        .overflow_hidden()
        .border_1()
        .border_color(theme::line_rim())
        .bg(theme::bg_float())
        .shadow_lg()
        .cursor(if dragging_nav {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener({
                let overview_bounds = overview_bounds.clone();
                move |this, event: &MouseDownEvent, _w, cx| {
                    cx.stop_propagation();
                    if let Some((fx, fy)) = navigator_fraction(event.position, &overview_bounds) {
                        this.begin_navigator_drag(fx, fy, cx);
                    }
                }
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _e: &MouseUpEvent, _w, cx| {
                this.end_navigator_drag(cx);
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _e: &MouseUpEvent, _w, cx| {
                this.end_navigator_drag(cx);
            }),
        )
        .child(img(image).size_full().object_fit(ObjectFit::Fill))
        .child(drag_tracker(dragging_nav, cx.entity(), {
            let overview_bounds = overview_bounds.clone();
            move |this, position, cx| {
                if let Some((fx, fy)) = navigator_fraction(position, &overview_bounds) {
                    this.drag_navigator_to(fx, fy, cx);
                }
            }
        }))
        .child(
            div()
                .debug_selector(|| "viewer-navigator-region".to_string())
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .w(relative(w))
                .h(relative(h))
                .border_2()
                .border_color(theme::accent_on_media()),
        )
        .child(
            div()
                .id("viewer-zoom-label")
                .debug_selector(|| "viewer-zoom-label".to_string())
                .absolute()
                .right(px(4.0))
                .bottom(px(4.0))
                .px(px(4.0))
                .rounded(theme::RADIUS_SM)
                .bg(theme::scrim())
                .font_family(theme::FONT_SANS)
                .font_features(theme::tabular_figures())
                .text_size(theme::TEXT_CAPTION)
                .text_color(theme::on_media())
                .child(this.viewer_state.zoom_label()),
        );
    Some(
        div()
            // Clicks on the navigator or its buttons must not start a pan.
            .occlude()
            .absolute()
            .top(px(NAVIGATOR_INSET))
            .right(px(right))
            .flex()
            .flex_col()
            .items_end()
            .gap_2()
            .child(overview)
            .child(
                theme::segmented("viewer-zoom-presets")
                    .h(px(28.0))
                    .p(px(2.0))
                    .rounded(theme::RADIUS_MD)
                    .bg(theme::hud_surface())
                    .border_color(theme::line_rim())
                    .shadow_lg()
                    .children(buttons),
            )
            .into_any_element(),
    )
}

/// Gap from the previous/next buttons to the stage edges.
const NAV_INSET: f32 = 26.0;

/// Round previous/next buttons 26 from the stage's left and right edges,
/// vertically centred on the media frame. They call the same navigation as
/// [ and ] (←/→ seek on video).
pub fn render_nav_buttons(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> [AnyElement; 2] {
    // Immersive, the info panel floats over the stage's right edge.
    let right = if this.is_immersive_fullscreen && super::info_panel_shown(this) {
        super::INFO_PANEL_WIDTH + NAV_INSET
    } else {
        NAV_INSET
    };
    let count = this.displayed_count();
    let can_prev = this.selected_index.is_none_or(|i| i > 0);
    let can_next = this
        .selected_index
        .is_none_or(|i| count == 0 || i + 1 < count);
    [
        nav_button(
            "viewer-prev",
            if can_prev {
                t("viewer.prev_tooltip")
            } else {
                t("viewer.at_first")
            },
            Icon::ChevronLeft,
            -1,
            can_prev,
            cx,
        )
        .left(px(NAV_INSET))
        .into_any_element(),
        nav_button(
            "viewer-next",
            if can_next {
                t("viewer.next_tooltip")
            } else {
                t("viewer.at_last")
            },
            Icon::ChevronRight,
            1,
            can_next,
            cx,
        )
        .right(px(right))
        .into_any_element(),
    ]
}

fn nav_button(
    id: &'static str,
    label: String,
    icon: Icon,
    delta: isize,
    enabled: bool,
    cx: &mut Context<LuminaApp>,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .role(Role::Button)
        .aria_label(label.clone())
        .tooltip(theme::tooltip_label(label))
        .occlude()
        .absolute()
        .top(relative(0.5))
        .mt(px(-20.0))
        .size(px(40.0))
        .rounded_full()
        .bg(theme::hud_surface())
        .border_1()
        .border_color(theme::line_rim())
        .shadow_lg()
        .when(enabled, |btn| {
            btn.hover(|s| s.bg(theme::bg_3()))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                    this.navigate_selection(delta, cx);
                }))
        })
        .when(!enabled, |btn| btn.opacity(0.32))
        .flex()
        .items_center()
        .justify_center()
        .child(render_icon(
            icon,
            theme::ICON_MD,
            if enabled { theme::t1() } else { theme::t3() },
        ))
}

/// Centered, non-blocking optical stage confirmation pulse (video play/pause
/// or ±5 s seek). Never occludes or intercepts clicks, and dissolves over 220 ms.
pub fn render_stage_cue(this: &LuminaApp) -> Option<AnyElement> {
    let (kind, id) = this.stage_cue.current()?;
    let icon = match kind {
        crate::motion::StageCueKind::Play => Icon::Play,
        crate::motion::StageCueKind::Pause => Icon::Pause,
        crate::motion::StageCueKind::SeekBack => Icon::RotateCcw,
        crate::motion::StageCueKind::SeekForward => Icon::RotateCw,
    };
    let bezel = div()
        .debug_selector(|| "viewer-stage-pulse".to_string())
        .rounded_full()
        .bg(theme::hud_surface())
        .border_1()
        .border_color(theme::line_rim())
        .shadow_xl()
        .flex()
        .items_center()
        .justify_center()
        .child(render_icon(icon, theme::ICON_LG, theme::t1()));
    Some(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(crate::motion::stage_pulse(bezel, 56.0, id))
            .into_any_element(),
    )
}

/// Bottom-center pill shown instead of the transport while PiP owns the
/// player: this video can be played in PiP, or, when it is the PiP video,
/// brought back into the viewer.
pub fn render_pip_handoff(
    this: &LuminaApp,
    item: &lumina_core::MediaItem,
    cx: &mut Context<LuminaApp>,
) -> AnyElement {
    let is_pip_video = this.video.item.as_ref().is_some_and(|v| v.id == item.id);
    let (label, action) = if is_pip_video {
        ("Show Here", "Playing in Picture-in-Picture")
    } else {
        (
            "Play in Picture-in-Picture",
            "Picture-in-Picture is playing another video",
        )
    };
    let target = item.clone();
    div()
        .absolute()
        .bottom(px(24.0))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            theme::hud_panel("viewer-pip-handoff")
                .debug_selector(|| "viewer-pip-handoff".to_string())
                .occlude()
                .h(px(40.0))
                .px(px(12.0))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(render_icon(Icon::Pip, theme::ICON_SM, theme::t2()))
                .child(
                    div()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::t2())
                        .child(action),
                )
                .child(
                    theme::control_primary("viewer-pip-handoff-btn")
                        .debug_selector(|| "viewer-pip-handoff-btn".to_string())
                        .tooltip(theme::tooltip_label(if is_pip_video {
                            "Move the video from Picture-in-Picture into the viewer"
                        } else {
                            "Play this video in Picture-in-Picture (Space)"
                        }))
                        .child(label)
                        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                            if is_pip_video {
                                this.expand_pip_to_viewer(cx);
                            } else {
                                this.play_in_pip(target.clone(), cx);
                            }
                        })),
                ),
        )
        .into_any_element()
}

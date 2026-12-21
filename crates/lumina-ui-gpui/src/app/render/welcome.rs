//! The welcome root shown before any library is open.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::actions::*;
use crate::app::LuminaApp;
use crate::theme;
use crate::views::onboarding::OnboardingView;

use super::app_actions;

impl LuminaApp {
    /// The welcome root, before any library is open: the dormant shell
    /// around the welcome, with settings and the toast above it.
    pub(super) fn render_welcome(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let own_controls = crate::app::render::toolbar::draws_own_window_controls(window);
        let preferences = self.preferences_layer(cx);
        let library_delete = self.library_delete_layer(cx);
        let opening = self.welcome.opening();
        // Opening or unreachable, there is no library to browse: no sidebar
        // or All Media header around it.
        let bare = opening || self.welcome.missing.is_some();
        app_actions(div(), cx)
            // Like ⌘,: Settings… while settings is open closes it.
            .on_action(cx.listener(|this, _: &OpenPreferences, _w, cx| {
                if this.preferences_open {
                    this.close_preferences(cx);
                } else {
                    this.open_preferences(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowAbout, _w, cx| {
                this.open_about(cx);
            }))
            .on_action(cx.listener(|this, _: &ImportMedia, _w, cx| {
                this.pick_new_library_for_import(cx);
            }))
            .size_full()
            .font_family(theme::FONT_SANS)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_key_down(event, window, cx);
            }))
            .flex()
            .flex_col()
            .relative()
            .bg(theme::bg_0())
            // The app shell around the welcome: the dormant sidebar and the
            // All Media header, except while a library opens or can't be
            // reached.
            .child(
                div()
                    .flex_1()
                    .size_full()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .when(!bare, |row| {
                        row.child(crate::views::sidebar::dormant::render_dormant(self))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            // Settings draws the banner while it covers this.
                            .when(!self.preferences_open, |col| {
                                col.child(
                                    div()
                                        // With no sidebar the banners start at the
                                        // window edge, under the traffic lights.
                                        .when(bare && cfg!(target_os = "macos"), |d| {
                                            d.pl(px(theme::TRAFFIC_LIGHTS_INSET))
                                        })
                                        .child(self.render_error_banner(cx))
                                        .child(self.render_import_banner(cx)),
                                )
                            })
                            .when(!bare || own_controls, |col| {
                                // A bare screen keeps the header only for its
                                // window controls: it is not "All Media" with
                                // "No media yet".
                                col.child(crate::views::page_header::page_header(
                                    None,
                                    if bare {
                                        String::new()
                                    } else {
                                        crate::i18n::t("view.all_media")
                                    },
                                    (!bare).then(|| crate::i18n::t("header.no_media").into()),
                                    div().when(own_controls, |d| {
                                        d.child(crate::app::render::toolbar::window_controls(
                                            window,
                                        ))
                                    }),
                                    own_controls,
                                ))
                            })
                            .child(
                                div()
                                    .id("welcome-body")
                                    .debug_selector(|| "welcome-body".to_string())
                                    .flex_1()
                                    .min_h_0()
                                    // A small window scrolls the welcome.
                                    .overflow_y_scroll()
                                    .track_scroll(&self.welcome.body_scroll)
                                    // While a library opens, show what folder is opening instead
                                    // of flashing OnboardingView or leaving the body blank.
                                    .child(match self.welcome.opening_path() {
                                        Some(path) => div()
                                            .size_full()
                                            .px_8()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(render_opening(path))
                                            .into_any_element(),
                                        None => OnboardingView::render(self.welcome_props(cx)),
                                    }),
                            ),
                    ),
            )
            .child(preferences)
            // A recent library can be removed before any library is opened.
            .child(library_delete)
            // Above settings, which is opaque.
            .child(self.render_toast_overlay(cx))
            .into_any_element()
    }
}

/// What shows while a library opens: the app mark, the library's name, an
/// activity bar (opening has no count to show) and the folder it lives in.
/// The aperture ticks round with the bar. It rises in, so a quick open does
/// not flash it.
fn render_opening(path: &std::path::Path) -> impl IntoElement {
    let name = crate::app::recents::library_name(path);
    crate::motion::rise_in(
        div()
            .id("welcome-opening")
            .debug_selector(|| "welcome-opening".to_string())
            .role(Role::Status)
            .aria_label(SharedString::from(
                crate::i18n::t("welcome.opening").replace("{name}", &name),
            ))
            .w(px(520.0))
            .max_w_full()
            .flex()
            .flex_col()
            .items_center()
            .child(crate::views::onboarding::logo_mark(crate::motion::turning(
                crate::icons::render_icon(
                    crate::icons::Icon::Aperture,
                    theme::ICON_XL,
                    theme::on_accent(),
                ),
                "welcome-opening-aperture",
            )))
            .child(
                div()
                    .debug_selector(|| "welcome-opening-name".to_string())
                    .mt(px(28.0))
                    .max_w_full()
                    .truncate()
                    .text_size(theme::TEXT_DISPLAY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::t1())
                    .child(name),
            )
            .child(div().mt(px(20.0)).child(crate::motion::activity_bar(
                "welcome-opening-activity",
                200.0,
            )))
            .child(
                div()
                    .mt(px(14.0))
                    .max_w_full()
                    .truncate()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::t3())
                    .child(path.display().to_string()),
            ),
        "welcome-opening-in",
        crate::motion::MOTION_SLOW,
    )
}

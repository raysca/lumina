use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::LuminaApp;
use gpui::*;

pub fn render_trash_lifecycle(weak_app: WeakEntity<LuminaApp>) -> AnyElement {
    let app_restore = weak_app.clone();
    let app_delete = weak_app;

    div()
        .p_3()
        .rounded(theme::RADIUS_LG)
        .bg(theme::danger_soft())
        .border_1()
        .border_color(theme::danger_border())
        .flex()
        .flex_col()
        .gap_2()
        .child(theme::section_label("TRASH LIFECYCLE").text_color(theme::danger()))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(
                    div()
                        .id("inspector-restore-single-btn")
                        .role(Role::Button)
                        .aria_label(crate::i18n::t("trash.put_back"))
                        .flex_1()
                        .py_1p5()
                        .bg(theme::bg_2())
                        .border_1()
                        .border_color(theme::line_2())
                        .hover(|s| s.bg(theme::bg_3()))
                        .rounded(theme::RADIUS_MD)
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .text_size(theme::TEXT_SMALL)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::t1())
                        .child(render_icon(Icon::Undo2, theme::ICON_XS, theme::t1()))
                        .child(crate::i18n::t("trash.put_back"))
                        .on_click(move |_e, _window, cx| {
                            if let Some(app) = app_restore.upgrade() {
                                app.update(cx, |this, cx| {
                                    this.trash_or_restore_selected(cx);
                                });
                            }
                        }),
                )
                .child(
                    div()
                        .id("inspector-delete-single-btn")
                        .role(Role::Button)
                        .aria_label(crate::i18n::t("trash.delete_now"))
                        .flex_1()
                        .py_1p5()
                        .bg(theme::danger_surface())
                        .border_1()
                        .border_color(theme::danger_border())
                        .hover(|s| s.bg(theme::danger_bg_hover()))
                        .rounded(theme::RADIUS_MD)
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .text_size(theme::TEXT_SMALL)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::on_danger())
                        .child(render_icon(Icon::X, theme::ICON_XS, theme::on_danger()))
                        .child(crate::i18n::t("trash.delete_now"))
                        .on_click(move |_e, _window, cx| {
                            if let Some(app) = app_delete.upgrade() {
                                app.update(cx, |this, cx| {
                                    this.prompt_delete_selected(cx);
                                });
                            }
                        }),
                ),
        )
        .into_any_element()
}

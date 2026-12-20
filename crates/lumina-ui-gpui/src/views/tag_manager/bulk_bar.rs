//! The Tags page bulk bar: Merge / Delete / Deselect for two or more
//! checked keywords.

use gpui::*;

use crate::i18n::t;
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::LuminaApp;

pub(super) fn render_bulk_bar(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    let selected: Vec<String> = app.tag_manager.selected.iter().cloned().collect();
    let n = selected.len();
    let target = app.tag_merge_target().unwrap_or_default();
    div()
        .id("tag-selection-bar")
        .debug_selector(|| "tag-selection-bar".to_string())
        .h(px(48.0))
        .flex_shrink_0()
        .px(px(12.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .border_t_1()
        .border_color(theme::line_rim())
        .bg(theme::bg_float())
        .shadow_md()
        .child(
            div()
                .flex_1()
                .font_family(theme::FONT_SANS)
                .font_features(theme::tabular_figures())
                .text_size(theme::TEXT_SMALL)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::t1())
                .child(t("album_bar.selected").replace("{n}", &crate::i18n::count(n))),
        )
        .child(
            theme::control_primary("merge-tags-btn")
                .debug_selector(|| "merge-tags-btn".to_string())
                .role(Role::Button)
                .aria_label(t("tag_manager.merge_into").replace("{target}", &target))
                .tooltip(theme::tooltip_label(format!(
                    "{} (⌘M)",
                    t("tag_manager.merge_into").replace("{target}", &target)
                )))
                .child("Merge")
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.merge_checked_tags(cx);
                })),
        )
        .child(
            div()
                .id("bulk-delete-tags-btn")
                .group("tag-bulk-delete")
                .debug_selector(|| "bulk-delete-tags-btn".to_string())
                .role(Role::Button)
                .aria_label(t("tags.bulk_delete_tooltip").replace("{n}", &n.to_string()))
                .tooltip(theme::tooltip_label(
                    t("tags.bulk_delete_tooltip").replace("{n}", &n.to_string()),
                ))
                .size(px(28.0))
                .rounded(theme::RADIUS_MD)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(theme::danger_surface()))
                .child(
                    render_icon(Icon::Trash, theme::ICON_SM, theme::danger())
                        .group_hover("tag-bulk-delete", |s| s.text_color(theme::on_danger())),
                )
                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                    this.bulk_delete_tags(selected.clone(), cx);
                })),
        )
        .child(
            div()
                .id("clear-tag-selection-btn")
                .group("tag-bulk-clear")
                .debug_selector(|| "clear-tag-selection-btn".to_string())
                .role(Role::Button)
                .aria_label("Deselect all")
                .tooltip(theme::tooltip_label("Deselect all (Esc)"))
                .size(px(28.0))
                .rounded(theme::RADIUS_MD)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(theme::bg_3()))
                .child(
                    render_icon(Icon::X, theme::ICON_SM, theme::t2())
                        .group_hover("tag-bulk-clear", |s| s.text_color(theme::t1())),
                )
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.clear_tag_manager_selection(cx);
                })),
        )
}

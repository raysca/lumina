//! The Info sidebar's tag chips and the field that adds one.

use crate::app::text_input::FieldEditor;
use crate::i18n::{t, t_with};
use crate::icons::{render_icon, Icon};
use crate::theme::{self, ChipKind};
use crate::LuminaApp;
use gpui::*;

/// Design chips ("#" glyph, label, ×) that wrap onto new rows, then an "Add"
/// outline chip that turns into the input. Clicking anywhere in the field
/// starts typing; Enter adds (or takes the highlighted suggestion), Esc stops,
/// ⌫ in the empty field removes the last tag (app/keymap/modals.rs).
pub(super) fn render_tags(
    weak_app: WeakEntity<LuminaApp>,
    tags: &[String],
    input_active: bool,
    field_input: Option<FieldEditor>,
) -> impl IntoElement {
    let app_add = weak_app.clone();
    div()
        .id("inspector-tags")
        .debug_selector(|| "inspector-tags".to_string())
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .cursor_text()
        .children(tags.iter().map(|tag| {
            let selector = format!("tag-chip-{tag}");
            theme::chip(ElementId::Name(selector.clone().into()), ChipKind::Normal)
                .debug_selector(move || selector.clone())
                .role(Role::Group)
                .aria_label(t_with("inspector.tag_label", &[tag]))
                // A long tag truncates inside one panel-wide chip.
                .max_w_full()
                .child(
                    div()
                        .flex_none()
                        .font_family(theme::FONT_SANS)
                        .font_features(theme::tabular_figures())
                        .text_color(theme::accent())
                        .child("#"),
                )
                .child(render_tag_filter(weak_app.clone(), tag))
                .child(render_tag_remove(weak_app.clone(), tag.clone()))
        }))
        .child({
            let add = theme::chip("tag-add", ChipKind::Ghost)
                .debug_selector(|| "tag-add".to_string())
                .role(Role::Button)
                .aria_label(t("inspector.tag_add_label"))
                .border_color(theme::line_2())
                .text_color(theme::t3());
            match field_input.filter(|_| input_active) {
                Some(input) => add
                    .flex_1()
                    .min_w(px(120.0))
                    .border_color(theme::focus_ring())
                    .text_color(theme::t1())
                    .child(div().flex_1().min_w_0().child(input)),
                None => add
                    .group("inspector-tag-add")
                    .hover(|s| {
                        s.bg(theme::bg_2())
                            .border_color(theme::t3())
                            .text_color(theme::t1())
                    })
                    .child(
                        render_icon(Icon::Plus, theme::ICON_XS, theme::t3())
                            .group_hover("inspector-tag-add", |s| s.text_color(theme::t1())),
                    )
                    .child(t("inspector.tag_add")),
            }
        })
        .on_click(move |_e, _w, cx| {
            if let Some(app) = app_add.upgrade() {
                app.update(cx, |this, cx| {
                    if !this.tag_input_active {
                        this.start_tag_input(cx);
                    }
                });
            }
        })
}

/// The chip's label: clicking it searches for the tag.
pub(super) fn render_tag_filter(weak_app: WeakEntity<LuminaApp>, tag: &str) -> Stateful<Div> {
    let query = if tag.contains(' ') {
        format!("tag:\"{tag}\"")
    } else {
        format!("tag:{tag}")
    };
    let selector = format!("tag-filter-{tag}");
    div()
        .id(ElementId::Name(selector.clone().into()))
        .debug_selector(move || selector.clone())
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .role(Role::Button)
        .aria_label(t_with("inspector.filter_tag_label", &[tag]))
        .tooltip(theme::tooltip_label(t("inspector.filter_tag")))
        .cursor_pointer()
        .child(tag.to_string())
        .on_click(move |_e, _w, cx| {
            cx.stop_propagation();
            if let Some(app) = weak_app.upgrade() {
                app.update(cx, |this, cx| this.set_search_query(&query, cx));
            }
        })
}

pub(super) fn render_tag_remove(weak_app: WeakEntity<LuminaApp>, tag: String) -> Stateful<Div> {
    let selector = format!("tag-remove-{tag}");
    div()
        .id(ElementId::Name(selector.clone().into()))
        .group("inspector-tag-remove")
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(t_with("inspector.remove_tag_label", &[&tag]))
        .tooltip(theme::tooltip_label(t("inspector.remove_tag")))
        .flex_none()
        .size(px(20.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|s| s.bg(theme::line_2()))
        .child(
            render_icon(Icon::X, theme::ICON_XS, theme::t2())
                .group_hover("inspector-tag-remove", |s| s.text_color(theme::t1())),
        )
        .on_click(move |_e, _w, cx| {
            cx.stop_propagation();
            if let Some(app) = weak_app.upgrade() {
                app.update(cx, |this, cx| this.batch_remove_tag(tag.clone(), cx));
            }
        })
}

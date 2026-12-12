//! Toolbar sort field/direction popover.

use gpui::*;
use lumina_core::{SortDirection, SortField};

use crate::app::LuminaApp;
use crate::icons::{render_icon, Icon};
use crate::theme;

/// The dismiss backdrop behind the sort card. The card itself hangs from
/// the header's Sort button (`sort_menu_card`), painted above this.
pub fn render_sort_menu_overlay(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> AnyElement {
    if !app.sort_menu_open {
        return Empty.into_any_element();
    }
    div()
        .absolute()
        .inset_0()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.close_sort_menu(cx);
            }),
        )
        .into_any_element()
}

/// The sort field/direction card, 210 wide.
pub fn sort_menu_card(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> Stateful<Div> {
    let current = app.sort;
    let fields: [(SortField, &'static str); 4] = [
        (SortField::DateTaken, "sort-field-date"),
        (SortField::FileName, "sort-field-name"),
        (SortField::FileSize, "sort-field-size"),
        (SortField::Rating, "sort-field-rating"),
    ];
    theme::menu("sort-menu-card")
        .debug_selector(|| "sort-menu".to_string())
        .role(Role::Menu)
        .aria_label("Sort by")
        .w(px(210.0))
        .p(px(6.0))
        .gap_1()
        .occlude()
        .child(theme::section_label("Sort by").px_2().py_1())
        .children(fields.into_iter().map(|(field, selector)| {
            let label = crate::app::sort::sort_field_name(field);
            let selected = current.field == field;
            div()
                .id(selector)
                .debug_selector(move || selector.to_string())
                .role(Role::MenuItemRadio)
                .aria_label(label.clone())
                .aria_toggled(if selected {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .h(px(28.0))
                .px_2()
                .rounded(theme::RADIUS_SM)
                .cursor_pointer()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .text_size(theme::TEXT_SMALL)
                .text_color(if selected {
                    theme::accent()
                } else {
                    theme::t1()
                })
                .hover(|s| s.bg(theme::bg_3()))
                .child(label)
                .children(
                    selected.then(|| render_icon(Icon::Check, theme::ICON_SM, theme::accent())),
                )
                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                    this.set_sort_field(field, cx);
                }))
        }))
        .child(div().h(px(1.0)).bg(theme::line()).my_1())
        .child(
            div()
                .flex()
                .flex_row()
                .gap_1()
                .px_1()
                .child(
                    div()
                        .id("sort-direction-asc")
                        .debug_selector(|| "sort-direction-asc".to_string())
                        .role(Role::MenuItemRadio)
                        .aria_label("Ascending")
                        .aria_toggled(if current.direction == SortDirection::Ascending {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .flex_1()
                        .h(px(26.0))
                        .px_2()
                        .rounded(theme::RADIUS_SM)
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(if current.direction == SortDirection::Ascending {
                            theme::accent()
                        } else {
                            theme::t2()
                        })
                        .bg(if current.direction == SortDirection::Ascending {
                            theme::bg_3()
                        } else {
                            theme::bg_2()
                        })
                        .hover(|s| s.bg(theme::bg_3()))
                        .child("Ascending ↑")
                        .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                            this.set_sort_direction(SortDirection::Ascending, cx);
                        })),
                )
                .child(
                    div()
                        .id("sort-direction-desc")
                        .debug_selector(|| "sort-direction-desc".to_string())
                        .role(Role::MenuItemRadio)
                        .aria_label("Descending")
                        .aria_toggled(if current.direction == SortDirection::Descending {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .flex_1()
                        .h(px(26.0))
                        .px_2()
                        .rounded(theme::RADIUS_SM)
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(if current.direction == SortDirection::Descending {
                            theme::accent()
                        } else {
                            theme::t2()
                        })
                        .bg(if current.direction == SortDirection::Descending {
                            theme::bg_3()
                        } else {
                            theme::bg_2()
                        })
                        .hover(|s| s.bg(theme::bg_3()))
                        .child("Descending ↓")
                        .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                            this.set_sort_direction(SortDirection::Descending, cx);
                        })),
                ),
        )
}

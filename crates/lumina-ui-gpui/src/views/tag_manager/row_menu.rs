//! The tag row's `…` menu.

use gpui::*;

use crate::app::types::TagRowAction;
use crate::i18n::t;
use crate::theme;
use crate::views::page_header::text_marker;
use crate::LuminaApp;

/// Fixed selectors under the row menu contain `//`, which no keyword path
/// has (empty segments are dropped), so a tag-derived selector such as
/// `tag-row-menu-<tag>` can never equal one of them.
const MENU_CARD: &str = "tag-row-menu//card";

/// The row `…` menu: Rename, Move to…, Delete, with their page keys.
pub(super) fn row_menu(tag: &str, highlight: usize, cx: &mut Context<LuminaApp>) -> Stateful<Div> {
    let marker: SharedString = tag.to_string().into();
    theme::menu(MENU_CARD)
        .debug_selector(|| MENU_CARD.to_string())
        .role(Role::Menu)
        .aria_label(t("tags.row_menu").replace("{tag}", tag))
        .w(px(180.0))
        .occlude()
        .children(text_marker(MENU_CARD, &marker))
        .children(TagRowAction::ALL.iter().enumerate().map(|(i, &action)| {
            let selector = format!("tag-row-menu//{}", action.id());
            let active = i == highlight;
            let tag = tag.to_string();
            let is_delete = action == TagRowAction::Delete;
            let row = if is_delete && !active {
                theme::menu_item_danger(ElementId::Name(selector.clone().into()))
            } else {
                theme::menu_item(ElementId::Name(selector.clone().into()), active)
            };
            row.debug_selector(move || selector.clone())
                .role(Role::MenuItem)
                .aria_label(action.label())
                .child(action.label())
                .child(
                    div()
                        .text_color(if active {
                            theme::accent_hint()
                        } else {
                            theme::t3()
                        })
                        .child(crate::i18n::keys(action.shortcut())),
                )
                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                    cx.stop_propagation();
                    this.run_tag_row_action(tag.clone(), action, cx);
                }))
        }))
}

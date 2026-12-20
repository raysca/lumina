//! The open rule popup: the options for the control that opened it.

use crate::app::smart_draft::{DraftFocus, DraftRow, ValueKind};
use crate::i18n::t;
use crate::theme;
use crate::views::page_header::text_marker;
use crate::LuminaApp;
use gpui::prelude::FluentBuilder;
use gpui::*;

/// The open popup's options, in flow under the control that opened it.
pub(super) fn render_popup(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> AnyElement {
    let Some(popup) = app.album_draft.popup else {
        return Empty.into_any_element();
    };
    let options = app.draft_popup_options(popup.target);
    let is_camera = match popup.target {
        DraftFocus::Value(i) => {
            app.album_draft.rows.get(i).map(DraftRow::kind) == Some(ValueKind::Camera)
        }
        DraftFocus::GroupValue(i) => {
            app.album_draft
                .sub_group
                .as_ref()
                .and_then(|g| g.rows.get(i))
                .map(DraftRow::kind)
                == Some(ValueKind::Camera)
        }
        _ => false,
    };
    let empty_line: SharedString = if is_camera {
        t("smart_album.no_cameras").into()
    } else {
        t("smart_album.no_tags").into()
    };
    let empty = options.is_empty();
    theme::menu("album-builder-popup")
        .debug_selector(|| "album-builder-popup".to_string())
        .role(Role::Menu)
        .max_h(px(200.0))
        .overflow_y_scroll()
        .children(options.into_iter().enumerate().map(|(i, label)| {
            theme::menu_item(
                ElementId::NamedInteger("album-builder-option".into(), i as u64),
                i == popup.highlight,
            )
            .debug_selector(move || format!("album-builder-option-{i}"))
            .role(Role::MenuItem)
            .aria_label(label.clone())
            .child(label)
            .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                this.pick_draft_option(i, cx);
            }))
        }))
        .when(empty, |menu| {
            menu.child(
                div()
                    .px_2()
                    .py_1()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme::t2())
                    .children(text_marker("album-builder-popup", &empty_line))
                    .child(empty_line),
            )
        })
        .into_any_element()
}

//! Confirmation before a smart album (or an album) is deleted.

use gpui::*;

use crate::theme;
use crate::views::import_dialog::{dialog_footer_button_with, dialog_footer_danger_button};
use crate::LuminaApp;

/// The dialog for `album_draft.confirm_delete`, or nothing when it is unset.
pub fn render(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> AnyElement {
    let Some(album_id) = app.album_draft.confirm_delete else {
        return Empty.into_any_element();
    };
    let title = app
        .user_smart_albums
        .iter()
        .find(|album| album.id == album_id)
        .map_or_else(
            || "this smart album".to_string(),
            |a| format!("“{}”", a.title),
        );
    confirm_dialog(
        "smart-album-delete",
        format!("Delete {title}?"),
        "Only the album goes. Its photos and videos stay in your library.".into(),
        ("Cancel".into(), "Delete".into()),
        LuminaApp::cancel_delete_smart_album,
        LuminaApp::confirm_delete_smart_album,
        cx,
    )
}

type Handler = fn(&mut LuminaApp, &mut Context<LuminaApp>);

/// A delete confirmation card over a dimmed backdrop. Selectors are
/// `{prefix}-backdrop`, `-dialog`, `-cancel` and `-confirm`; a click on the
/// backdrop cancels. `buttons` are the (cancel, confirm) labels.
pub(crate) fn confirm_dialog(
    prefix: &'static str,
    heading: String,
    body: String,
    buttons: (SharedString, SharedString),
    cancel: Handler,
    confirm: Handler,
    cx: &mut Context<LuminaApp>,
) -> AnyElement {
    confirm_dialog_styled(prefix, heading, body, buttons, true, cancel, confirm, cx)
}

/// Like [`confirm_dialog`], with `destructive` choosing between WCAG AA
/// `danger_surface` + `on_danger` and primary `accent` styling for the confirm
/// button.
#[allow(clippy::too_many_arguments)]
pub(crate) fn confirm_dialog_styled(
    prefix: &'static str,
    heading: String,
    body: String,
    buttons: (SharedString, SharedString),
    destructive: bool,
    cancel: Handler,
    confirm: Handler,
    cx: &mut Context<LuminaApp>,
) -> AnyElement {
    let name = move |part: &str| format!("{prefix}-{part}");
    let (backdrop, dialog, cancel_id, confirm_id) = (
        name("backdrop"),
        name("dialog"),
        name("cancel"),
        name("confirm"),
    );

    let cancel_btn = dialog_footer_button_with(cancel_id, buttons.0, "Esc", false, true)
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| cancel(this, cx)));
    let confirm_btn = if destructive {
        dialog_footer_danger_button(confirm_id, buttons.1, "↵", true)
    } else {
        dialog_footer_button_with(confirm_id, buttons.1, "↵", true, true)
    }
    .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| confirm(this, cx)));

    div()
        .id(ElementId::Name(backdrop.clone().into()))
        .debug_selector(move || backdrop.clone())
        .absolute()
        .inset_0()
        .occlude()
        .bg(theme::modal_dim())
        .flex()
        .justify_center()
        .items_center()
        .p_8()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _e: &MouseDownEvent, _w, cx| cancel(this, cx)),
        )
        .child(
            div()
                .id(ElementId::Name(dialog.clone().into()))
                .debug_selector(move || dialog.clone())
                .role(Role::AlertDialog)
                .aria_label(heading.clone())
                .occlude()
                .on_mouse_down(MouseButton::Left, |_e, _w, cx| {
                    cx.stop_propagation();
                })
                .w(px(420.0))
                .bg(theme::bg_1())
                .border_1()
                .border_color(theme::line_rim())
                .rounded(theme::RADIUS_XL)
                .overflow_hidden()
                .shadow_2xl()
                .flex()
                .flex_col()
                .child(
                    div()
                        .p(px(22.0))
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .font_family(theme::FONT_DISPLAY)
                                .text_size(theme::TEXT_LARGE)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::t1())
                                .truncate()
                                .child(heading),
                        )
                        .child(
                            div()
                                .text_size(theme::TEXT_BODY)
                                .text_color(theme::t2())
                                .child(body),
                        ),
                )
                .child(
                    div()
                        .h(px(61.5))
                        .px(px(22.0))
                        .bg(theme::bg_2())
                        .border_t_1()
                        .border_color(theme::line())
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(cancel_btn)
                        .child(confirm_btn),
                ),
        )
        .into_any_element()
}

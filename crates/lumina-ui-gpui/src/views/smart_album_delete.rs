//! Confirmation before a smart album (or an album) is deleted.

use gpui::*;

use crate::theme;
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

/// Like [`confirm_dialog`], with `destructive` choosing between red `danger`
/// and primary `accent` styling for the confirm button.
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
    let button = |part: &str, label: SharedString| {
        let selector = name(part);
        div()
            .id(ElementId::Name(selector.clone().into()))
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(label.clone())
            .h(px(32.0))
            .px_3()
            .rounded(theme::RADIUS_MD)
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .text_size(theme::TEXT_SMALL)
            .child(label)
    };
    let (backdrop, dialog) = (name("backdrop"), name("dialog"));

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
                .w(px(400.0))
                .p_5()
                .bg(theme::bg_1())
                .border_1()
                .border_color(theme::line_rim())
                .rounded(theme::RADIUS_XL)
                .shadow_2xl()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(theme::TEXT_LARGE)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::t1())
                                .truncate()
                                .child(heading),
                        )
                        .child(
                            div()
                                .text_size(theme::TEXT_SMALL)
                                .text_color(theme::t2())
                                .child(body),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap_2()
                        .child(
                            button("cancel", buttons.0)
                                .border_1()
                                .border_color(theme::line())
                                .bg(theme::bg_2())
                                .hover(|s| s.bg(theme::bg_3()))
                                .text_color(theme::t1())
                                .child(theme::kbd("Esc"))
                                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                                    cancel(this, cx)
                                })),
                        )
                        .child(
                            button("confirm", buttons.1)
                                .bg(if destructive {
                                    theme::danger()
                                } else {
                                    theme::accent()
                                })
                                .hover(|s| {
                                    if destructive {
                                        s.opacity(0.9)
                                    } else {
                                        s.bg(theme::accent_hover())
                                    }
                                })
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if destructive {
                                    theme::bg_0()
                                } else {
                                    theme::on_accent()
                                })
                                .child({
                                    // Opposite-polarity translucent pill so contrast stays >= AA
                                    // against both dark ink (Dark/StudioGrey) and light ink (Light).
                                    let kbd_bg = match theme::appearance() {
                                        theme::Appearance::Light => rgba(0x00000033),
                                        theme::Appearance::Dark | theme::Appearance::StudioGrey => {
                                            rgba(0xFFFFFF33)
                                        }
                                    };
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(theme::RADIUS_SM)
                                        .bg(kbd_bg)
                                        .text_size(theme::TEXT_CAPTION)
                                        .font_family(theme::FONT_MONO)
                                        .text_color(if destructive {
                                            theme::bg_0()
                                        } else {
                                            theme::on_accent()
                                        })
                                        .child("↵")
                                })
                                .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
                                    confirm(this, cx)
                                })),
                        ),
                ),
        )
        .into_any_element()
}

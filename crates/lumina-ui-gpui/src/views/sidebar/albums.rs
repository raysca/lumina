//! The PINNED group and the ALBUMS section: hand-picked albums, above the
//! smart albums. Pinned albums and smart albums leave their own sections
//! for the Pinned group, which comes first. The collapsed rail shows only
//! the default collections, not these.

use gpui::*;
use lumina_core::Album;

use super::sections;
use super::AlbumSelection;
use crate::app::text_input::TextTarget;
use crate::i18n::t;
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::LuminaApp;

pub(super) fn render_albums_section(
    this: &LuminaApp,
    cx: &mut Context<LuminaApp>,
) -> impl IntoElement {
    // Albums live in a library's catalog; the welcome screen has none.
    if this.grid_state.is_none() {
        return Empty.into_any_element();
    }
    div()
        .debug_selector(|| "sidebar-albums-section".to_string())
        .flex()
        .flex_col()
        .gap(px(3.0))
        // The label opens the Albums overview (also ⌘K Show Albums, Go > Albums).
        .child(
            div()
                .id("sidebar-albums-header")
                .group("sidebar-albums-hdr")
                .debug_selector(|| "sidebar-albums-header".to_string())
                .role(Role::Button)
                .aria_label(t("command.show_albums"))
                .tooltip(theme::tooltip_label(t("command.show_albums")))
                .cursor_pointer()
                .rounded(theme::RADIUS_SM)
                .hover(|s| s.bg(theme::bg_2()))
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.show_albums_overview(cx);
                }))
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .px(px(10.0))
                .py(px(2.0))
                .child(theme::section_label(t("sidebar.albums")))
                .child(
                    render_icon(Icon::ChevronRight, theme::ICON_XS, theme::t3())
                        .group_hover("sidebar-albums-hdr", |s| s.text_color(theme::t1())),
                ),
        )
        .children(
            this.albums
                .list
                .iter()
                .filter(|album| !album.pinned)
                .map(|album| render_album_or_rename(this, album, cx)),
        )
        .child(
            theme::nav_item(
                "new-album".to_string(),
                Icon::Plus,
                &t("command.new_album"),
                0,
                false,
                false,
            )
            // An action, not a collection: no "0 items" in its name.
            .aria_label(t("command.new_album"))
            .tooltip(theme::tooltip_label(t("album.new_tooltip")))
            .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                this.new_album(cx);
            })),
        )
        .into_any_element()
}

/// Pinned albums, then pinned smart albums; nothing when none is pinned.
pub(super) fn render_pinned_section(
    this: &LuminaApp,
    cx: &mut Context<LuminaApp>,
) -> impl IntoElement {
    let albums: Vec<&Album> = this.albums.list.iter().filter(|a| a.pinned).collect();
    let smart: Vec<_> = this.user_smart_albums.iter().filter(|a| a.pinned).collect();
    if this.grid_state.is_none() || (albums.is_empty() && smart.is_empty()) {
        return Empty.into_any_element();
    }
    div()
        .debug_selector(|| "sidebar-pinned-section".to_string())
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .debug_selector(|| "sidebar-pinned-header".to_string())
                .px(px(10.0))
                // 5px under the label: this plus the rows gap of 3.
                .pb(px(2.0))
                .child(theme::section_label(t("sidebar.pinned"))),
        )
        .children(
            albums
                .into_iter()
                .map(|album| render_album_or_rename(this, album, cx)),
        )
        .children(smart.into_iter().map(|album| {
            let is_active = this.sidebar_highlights(&AlbumSelection::User(album.id));
            let count = this.user_album_counts.get(&album.id).copied().unwrap_or(0);
            sections::render_user_smart_album_row(this, album, count, is_active, cx)
                .into_any_element()
        }))
        .into_any_element()
}

fn render_album_or_rename(
    this: &LuminaApp,
    album: &Album,
    cx: &mut Context<LuminaApp>,
) -> AnyElement {
    if this.albums.renaming == Some(album.id) {
        render_rename_row(this, cx)
    } else {
        render_album_row(this, album, cx)
    }
}

fn render_album_row(this: &LuminaApp, album: &Album, cx: &mut Context<LuminaApp>) -> AnyElement {
    let id = album.id;
    let pinned = album.pinned;
    let count = this.albums.counts.get(&id).copied().unwrap_or(0);
    let is_active = this.sidebar_highlights(&AlbumSelection::Album(id));
    let action = |name: &'static str, tooltip: &'static str, icon: Icon, color: Rgba| {
        div()
            .id((name, id as u64))
            .debug_selector(move || format!("{name}-{id}"))
            .role(Role::Button)
            .aria_label(t(tooltip))
            // Visible when the row is active (keyboard-accessible) or hovered, like smart albums.
            .opacity(if is_active { 1.0 } else { 0.0 })
            .group_hover("album-row", |s| s.opacity(1.0))
            .size(px(20.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::RADIUS_SM)
            .hover(|s| s.bg(theme::bg_3()))
            .cursor_pointer()
            .tooltip(theme::tooltip_label(t(tooltip)))
            .child(render_icon(icon, theme::ICON_XS, color))
    };

    theme::nav_item(
        format!("album-row-{id}"),
        Icon::Folder,
        &album.title,
        count,
        false,
        is_active,
    )
    .group("album-row")
    .tooltip(theme::tooltip_label(t("album.row_tooltip")))
    .child(
        action(
            "album-pin",
            if pinned {
                "command.unpin_album"
            } else {
                "command.pin_album"
            },
            if pinned { Icon::StarFilled } else { Icon::Star },
            if pinned { theme::accent() } else { theme::t2() },
        )
        .aria_label(format!(
            "{} {}",
            t(if pinned {
                "command.unpin_album"
            } else {
                "command.pin_album"
            }),
            album.title
        ))
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            cx.stop_propagation();
            this.set_album_pinned_by_id(id, !pinned, cx);
        })),
    )
    .child(
        action(
            "album-rename",
            "album.rename_tooltip",
            Icon::Pencil,
            theme::t2(),
        )
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            cx.stop_propagation();
            this.start_album_rename(id, cx);
        })),
    )
    .child(
        action("album-delete", "album.delete_tooltip", Icon::X, theme::t2()).on_click(cx.listener(
            move |this, _e: &ClickEvent, _w, cx| {
                cx.stop_propagation();
                this.prompt_delete_album(id, cx);
            },
        )),
    )
    .on_click(cx.listener(move |this, e: &ClickEvent, _w, cx| {
        if e.click_count() >= 2 {
            this.start_album_rename(id, cx);
        } else {
            this.select_album(AlbumSelection::Album(id), cx);
        }
    }))
    .into_any_element()
}

/// The inline name field, as the tag rename draws it.
fn render_rename_row(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> AnyElement {
    let button = |name: &'static str, icon: Icon, bg: Rgba, fg: Rgba| {
        div()
            .id(name)
            .debug_selector(move || name.to_string())
            .role(Role::Button)
            .flex_none()
            .px_1p5()
            .py_0p5()
            .rounded(theme::RADIUS_SM)
            .bg(bg)
            .cursor_pointer()
            .child(render_icon(icon, theme::ICON_XS, fg))
    };
    div()
        .debug_selector(|| "album-rename-field".to_string())
        // The row's own height, so starting a rename doesn't move the rows below.
        .h(px(32.0))
        .px(px(10.0))
        .rounded(theme::RADIUS_MD)
        .bg(theme::bg_1())
        .border_1()
        .border_color(theme::focus_ring())
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(theme::TEXT_BODY)
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::t1())
                .children(this.field_input_for(TextTarget::AlbumRename)),
        )
        .child(
            button(
                "album-rename-save",
                Icon::Check,
                theme::accent(),
                theme::on_accent(),
            )
            .aria_label(t("album.rename_tooltip"))
            .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                this.commit_album_rename(cx);
            })),
        )
        .child(
            button("album-rename-cancel", Icon::X, theme::bg_2(), theme::t2())
                .aria_label(t("album.rename_cancel"))
                .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                    this.cancel_album_rename(cx);
                })),
        )
        .into_any_element()
}

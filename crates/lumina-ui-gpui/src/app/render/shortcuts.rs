//! The keyboard shortcut sheet.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::app::LuminaApp;
use crate::icons::{render_icon, Icon};
use crate::theme;

/// The shortcut sheet: titled sections of (keys, what they do). Keep in
/// step with `app/keymap`.
const SHORTCUT_SECTIONS: [(&str, &[(&str, &str)]); 12] = [
    (
        "GENERAL",
        &[
            ("⌘K", "Command palette"),
            ("⌘F", "Focus search"),
            ("⌘O", "Open library…"),
            ("⇧⌘I", "Import…"),
            ("⌥⌘U", "Import video from URL…"),
            ("⌘,", "Settings"),
            ("↑ / ↓ in Settings", "Previous / next category"),
            (
                "Tab / ⇧Tab, Return / Space in Settings",
                "Move between / press buttons",
            ),
            (
                "← / → in General and Downloads",
                "Launch view / downloads at a time",
            ),
            ("⌘R", "Rescan library"),
            ("⌘Z / ⇧⌘Z", "Undo / redo"),
            ("⌘[ / ⌘]", "Back / Forward"),
            ("⌘N", "New album"),
            ("⌥⌘N", "New smart album"),
            ("⌥⌘L", "Show or hide downloads"),
            ("⌃⌘S", "Show or hide sidebar"),
            ("I", "Toggle inspector"),
            ("⌘I", "Get Info window"),
            ("F", "Favorite"),
            ("⇧⌘R", crate::i18n::platform::SHOW),
            ("⌥⌘C", "Copy file path"),
            ("⌘E", "Edit in external editor"),
            ("⌥⌘E", "Edit a copy in external editor"),
            ("Esc", "Close / go back"),
            ("⌘/", "Toggle this help"),
        ],
    ),
    (
        "BROWSING",
        &[
            ("← ↑ → ↓", "Move selection"),
            ("⇧ + arrows", "Extend selection"),
            ("⌘A", "Select all"),
            ("⇧⌘A", "Add to album…"),
            ("⌫ in an album", "Remove from album"),
            ("Home / End", "First / last item"),
            ("PageUp / PageDown", "Jump four rows"),
            ("⌘+ / ⌘-", "Grid density"),
            ("Space / Enter", "Open in viewer"),
            ("T", "Tag selection"),
            ("R / ⇧R", "Rotate right / left"),
            ("P / X / U", "Pick / reject / remove flag"),
            ("1–5 / 0", "Rate / clear rating"),
            ("⌫", "Delete…"),
            ("C", "Compare the selection (2–9)"),
        ],
    ),
    (
        "COMPARE",
        &[
            ("← / → / Tab", "Focus another pane"),
            ("P / X / U, 0–5", "Flag / rate the focused pane"),
            ("⌫", "Remove the pane (keeps the file)"),
            ("Enter", "Open in viewer (Esc returns)"),
            ("+ / - / Z / ⌘0–⌘4", "Zoom every pane"),
            ("⌘Z / ⇧⌘Z", "Undo / redo a flag or rating"),
            ("Esc", "Close compare"),
        ],
    ),
    (
        "REVIEW DUPLICATES",
        &[
            ("↑ / ↓", "Previous / next group"),
            ("← / → or 1–9", "Keep another copy"),
            ("S", "Skip group"),
            ("Enter", "Merge group"),
            ("⌘↓", "Open the selected copy or the keeper"),
            ("⌘K Skip All Groups", "Skip every group"),
        ],
    ),
    (
        "SIMILAR SHOTS (DUPLICATES)",
        &[
            ("↑ / ↓", "Previous / next stack"),
            ("Enter on a stack", "Keep picks, reject the rest"),
            ("⇧Enter", "Reject all but the first"),
            (
                "⌘K Show Similar Shots",
                "This tab (⌘K Show Exact Copies: the other)",
            ),
        ],
    ),
    (
        "MAP (PLACES)",
        &[
            (
                "⌘K Show Map / Show Grid",
                "Places on the map / grid (View > Show Map)",
            ),
            ("Tab, → or ↓", "Focus the next place east"),
            ("⇧Tab, ← or ↑", "Focus the previous place west"),
            ("Enter", "Show the focused place's photos"),
            ("⌘+ / ⌘-", "Zoom the map (keeps the focused place centred)"),
            ("Drag", "Pan the map"),
            ("Esc", "Back to the grid"),
        ],
    ),
    (
        "VIEWER",
        &[
            ("[ / ]", "Previous / next photo"),
            ("B", "Add bookmark (video)"),
            ("[ / ]", "Previous / next bookmark (video)"),
            ("⇧[ / ⇧]", "Previous / next item (video)"),
            ("← / →", "Previous / next photo"),
            ("Enter / Esc", "Close viewer"),
            ("⌃⌘F", "Full screen"),
            ("H", "Hide / show controls"),
            ("+ / -", "Zoom in / out"),
            ("Pinch / ⌘ scroll", "Zoom at pointer"),
            ("Scroll / drag", "Pan when zoomed"),
            ("⌘0 / ⌘1 / ⌘2 / ⌘4", "Fit / 100% / 200% / 400%"),
            ("⌘3", "Fill"),
            ("Z", "Toggle 1:1 zoom"),
            ("O", "Open in default app"),
            ("P / X / U", "Pick / reject / remove flag, then next"),
            ("1–5 / 0", "Rate / clear rating, then next"),
            ("R / ⇧R", "Rotate right / left"),
            ("E", "Edit photo"),
        ],
    ),
    (
        "SLIDESHOW",
        &[
            ("⌥⌘S", "Play the view from the selection"),
            ("Space", "Pause / resume"),
            ("← / →", "Previous / next slide"),
            ("Esc", "End the slideshow"),
        ],
    ),
    (
        "EDITING A PHOTO",
        &[
            ("R / ⇧R", "Rotate right / left"),
            ("- / =", "Darker / brighter (⅓ stop)"),
            ("A", "Auto enhance on / off"),
            ("C", "Crop; again: next aspect"),
            ("⇧C", "Crop on / off (keeps the crop)"),
            ("← → ↑ ↓", "Move the crop 1 % (⇧ 10 %)"),
            ("⌥ arrows", "Resize the crop"),
            ("Enter", "Done (⌘Z undoes)"),
            ("Esc", "Cancel (while cropping: leave crop)"),
        ],
    ),
    (
        "VIDEO",
        &[
            ("Space / K", "Play / pause"),
            ("J / ←", "Back 5 s"),
            ("→", "Forward 5 s"),
            (", / .", "Previous / next frame"),
            ("L", "Loop"),
            ("⌥I / ⌥O", "Set loop start / end"),
            ("⌥X", "Clear loop range"),
            ("⌥← / ⌥→", "Previous / next chapter"),
            ("M", "Mute"),
            ("↑ / ↓", "Volume up / down"),
            ("⌥P", "Picture-in-Picture on / off"),
            ("⇧⌘T", "Set the frame as the video's thumbnail"),
        ],
    ),
    (
        "TAGS PAGE",
        &[
            ("Type", "Filter the keywords"),
            ("↑ / ↓", "Previous / next keyword"),
            ("Space", "Check the keyword"),
            ("⌘A", "Check / clear every shown keyword"),
            ("⌘M / ⌘⌫", "Merge / delete the checked keywords"),
            ("Enter", "Rename the keyword"),
            ("⇧⌘A", "Add an alias for the keyword"),
            ("⇧⌘M", "Move the keyword to another parent"),
            ("⇧F10", "Actions for the keyword"),
            ("Esc", "Clear the checks"),
        ],
    ),
    (
        "IN METADATA TEMPLATES",
        &[
            ("Tab / ⇧Tab", "Next / previous field"),
            ("↑ / ↓", "Previous / next template"),
            ("Enter", "Save the template"),
            ("⇧⌘⌫", "Delete the template (⌘Z undoes)"),
            ("Esc", "Close without saving"),
        ],
    ),
];

impl LuminaApp {
    /// Keyboard shortcut cheat sheet (Cmd+/), also serving as keyboard discoverability.
    pub(super) fn render_shortcuts_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.shortcuts_overlay_open {
            return Empty.into_any_element();
        }
        div()
            .id("shortcuts-overlay")
            .debug_selector(|| "shortcuts-overlay".to_string())
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme::modal_dim())
            .flex()
            .justify_center()
            .items_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                    this.close_shortcuts_overlay(cx);
                }),
            )
            .child(
                div()
                    .id("shortcuts-card")
                    .debug_selector(|| "shortcuts-card".to_string())
                    .role(Role::Dialog)
                    .aria_label("Keyboard Shortcuts")
                    .occlude()
                    .w(px(540.0))
                    .max_h(px(580.0))
                    .bg(theme::bg_1())
                    .border_1()
                    .border_color(theme::line_rim())
                    .rounded(theme::RADIUS_XL)
                    .overflow_hidden()
                    .shadow_2xl()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_e, _w, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .debug_selector(|| "shortcuts-header".to_string())
                            .flex_none()
                            .px(px(22.0))
                            .py(px(16.0))
                            .border_b_1()
                            .border_color(theme::line())
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .font_family(theme::FONT_DISPLAY)
                                    .text_size(theme::TEXT_TITLE)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::t1())
                                    .child("Keyboard Shortcuts"),
                            )
                            .child(
                                div()
                                    .id("shortcuts-close")
                                    .group("shortcuts-close-btn")
                                    .debug_selector(|| "shortcuts-close".to_string())
                                    .role(Role::Button)
                                    .aria_label("Close")
                                    .size(px(28.0))
                                    .rounded(theme::RADIUS_MD)
                                    .hover(|s| s.bg(theme::bg_3()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(
                                        render_icon(Icon::X, theme::ICON_SM, theme::t2())
                                            .group_hover("shortcuts-close-btn", |s| {
                                                s.text_color(theme::t1())
                                            }),
                                    )
                                    .tooltip(theme::tooltip_label("Close (Esc)"))
                                    .on_click(cx.listener(|this, _e: &ClickEvent, _w, cx| {
                                        this.close_shortcuts_overlay(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("shortcuts-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.shortcuts_scroll)
                            .px(px(22.0))
                            .py(px(14.0))
                            .flex()
                            .flex_col()
                            .gap_3()
                            .children(SHORTCUT_SECTIONS.into_iter().enumerate().map(
                                |(idx, (title, rows))| {
                                    div()
                                        .when(idx > 0, |sec| {
                                            sec.pt_3().border_t_1().border_color(theme::line())
                                        })
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(theme::section_label(title).pb(px(2.0)))
                                        .children(rows.iter().map(|&(keys, description)| {
                                            div()
                                                .flex()
                                                .flex_row()
                                                .justify_between()
                                                .items_center()
                                                .gap_4()
                                                .py(px(3.0))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_size(theme::TEXT_SMALL)
                                                        .text_color(theme::t1())
                                                        .child(crate::i18n::keys(description)),
                                                )
                                                .child(
                                                    div()
                                                        .flex_none()
                                                        .px(px(6.0))
                                                        .py(px(1.5))
                                                        .rounded(theme::RADIUS_SM)
                                                        .bg(theme::bg_2())
                                                        .border_1()
                                                        .border_color(theme::line())
                                                        .font_family(theme::FONT_MONO)
                                                        .text_size(theme::TEXT_CAPTION)
                                                        .text_color(theme::t2())
                                                        .child(crate::i18n::keys(keys)),
                                                )
                                        }))
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex_none()
                            .h(px(34.0))
                            .px(px(22.0))
                            .bg(theme::bg_2())
                            .border_t_1()
                            .border_color(theme::line())
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .text_size(theme::TEXT_SMALL)
                            .text_color(theme::t2())
                            .child(theme::kbd("↑"))
                            .child(theme::kbd("↓"))
                            .child("scroll")
                            .child(div().flex_1())
                            .child(theme::kbd("Esc"))
                            .child("close"),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::SHORTCUT_SECTIONS;

    fn says(keys: &str) -> Option<&'static str> {
        SHORTCUT_SECTIONS
            .iter()
            .flat_map(|(_, rows)| rows.iter())
            .find(|(k, _)| *k == keys)
            .map(|r| r.1)
    }

    /// Regression: two shortcuts the menus and tooltips name were missing.
    #[core::prelude::v1::test]
    fn the_sheet_lists_url_import_and_video_thumbnail() {
        assert_eq!(says("⌥⌘U"), Some("Import video from URL…"), "⌥⌘U is listed");
        assert_eq!(
            says("⇧⌘T"),
            Some("Set the frame as the video's thumbnail"),
            "⇧⌘T is listed"
        );
    }

    /// Regression: the sheet listed "Z / O" for 1:1 zoom, but O opens the
    /// file in its default app (`app/keymap/viewer.rs`).
    #[core::prelude::v1::test]
    fn the_sheet_says_what_z_and_o_do() {
        assert_eq!(says("Z"), Some("Toggle 1:1 zoom"), "Z toggles 1:1 zoom");
        assert_eq!(
            says("O"),
            Some("Open in default app"),
            "O opens the default app, it does not zoom"
        );
    }

    /// Zoom presets moved to ⌘digits; plain digits are reserved for ratings.
    #[core::prelude::v1::test]
    fn the_sheet_lists_zoom_presets_on_command_digits() {
        assert_eq!(says("⌘3"), Some("Fill"), "⌘3 is Fill");
        assert_eq!(
            says("⌘0 / ⌘1 / ⌘2 / ⌘4"),
            Some("Fit / 100% / 200% / 400%"),
            "the presets are on ⌘digits"
        );
        assert_eq!(says("0 / 1 / 2 / 4"), None, "plain digits no longer zoom");
    }

    /// The sheet described Quick Look (there is none), and ← / → as
    /// previous/next even on videos, where they seek.
    #[core::prelude::v1::test]
    fn the_sheet_describes_space_and_arrows_as_they_work() {
        assert_eq!(says("Space / Enter"), Some("Open in viewer"));
        assert_eq!(
            says("← / →"),
            Some("Previous / next photo"),
            "on a video ← / → seek instead"
        );
        for (_, rows) in SHORTCUT_SECTIONS {
            for (keys, what) in rows {
                assert!(
                    !what.contains("Quick look"),
                    "{keys}: there is no Quick Look"
                );
            }
        }
    }
}

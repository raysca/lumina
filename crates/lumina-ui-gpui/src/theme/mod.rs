//! Lumina theme tokens ("Safelight"): neutral graphite surfaces with a
//! single amber accent, named after the `lumina.pen` design variables.
//!
//! Rules: solid fills + 1px `line` borders, depth from the bg-0..bg-3 steps
//! (GPUI has no backdrop blur, so translucent design surfaces are drawn
//! opaque), shadows only on floating panels. Amber is the single accent and
//! means selection or the primary action; keyboard focus is the neutral
//! `focus_ring`.
use gpui::{div, prelude::*, px, rgb, rgba, Div, Pixels, Rems, Rgba, SharedString};

mod controls;
mod widgets;
pub use controls::*;
pub use widgets::*;

/// The title bar band every top row shares: page headers, the sidebar's top
/// row and the viewer's top bar. Its controls centre on `TITLEBAR_HEIGHT / 2`,
/// the same line as the macOS window controls (see `main.rs`).
pub const TITLEBAR_HEIGHT: f32 = 52.0;
/// Where content may start on macOS, right of the window controls, measured
/// from the window's left edge. The sidebar toggle sits here in both sidebar
/// states, so it never moves.
pub const TRAFFIC_LIGHTS_INSET: f32 = 84.0;

/// Left padding for a main-column header while the sidebar is collapsed on
/// macOS: the window controls reach past the rail into the header, so its
/// first control starts at [`TRAFFIC_LIGHTS_INSET`].
pub fn collapsed_header_inset() -> Pixels {
    px(TRAFFIC_LIGHTS_INSET - crate::views::grid::SIDEBAR_COLLAPSED_WIDTH)
}

// Type scale: seven sizes in rems (at the default 16px rem size, these equal
// 28, 20, 15, 13, 12, 11, and 10 px), scaling with `ui_text_scale`.
/// Hero headings: onboarding and the album page cover.
pub const TEXT_DISPLAY: Rems = Rems(28.0 / 16.0);
/// Page titles, the wordmark and section heads in dialogs.
pub const TEXT_TITLE: Rems = Rems(20.0 / 16.0);
/// Dialog titles, empty state headings and the viewer's title.
pub const TEXT_LARGE: Rems = Rems(15.0 / 16.0);
/// Body text: sidebar rows, fields and menus.
pub const TEXT_BODY: Rems = Rems(13.0 / 16.0);
/// Secondary text: buttons, hints, tooltips and list details.
pub const TEXT_SMALL: Rems = Rems(12.0 / 16.0);
/// Counts, dates, sizes and section labels.
pub const TEXT_CAPTION: Rems = Rems(11.0 / 16.0);
/// Badge digits inside 14px pills and the narrow timeline rail (10pt minimum).
pub const TEXT_MICRO: Rems = Rems(10.0 / 16.0);

// Icon sizes: Lucide at stroke 1.5 (see `assets.rs`), in five steps.
/// Inline glyphs in chips and pills: a chip's ×, a checkmark, a badge.
pub const ICON_XS: Pixels = px(12.0);
/// Buttons, menu rows and toolbars.
pub const ICON_SM: Pixels = px(14.0);
/// Sidebar rows and the viewer's bar buttons.
pub const ICON_MD: Pixels = px(16.0);
/// Placeholders and larger controls.
pub const ICON_LG: Pixels = px(20.0);
/// Overlays on the stage, empty tiles and hero marks.
pub const ICON_XL: Pixels = px(28.0);

/// Counts, dates and sizes set in [`FONT_SANS`] with tabular figures, so
/// columns of digits line up without a monospaced face.
pub fn tabular_figures() -> gpui::FontFeatures {
    gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

// Corner radii. Photo thumbnails stay square wherever they appear. Every
// radius in the app is one of these or `rounded_full`.
/// Hairline marks: progress bars, the scrub track, tiny swatches.
pub const RADIUS_XS: Pixels = px(2.0);
/// Chips, badges, swatches, and rows nested in an 8px menu.
pub const RADIUS_SM: Pixels = px(4.0);
/// Buttons, fields, rows and segmented controls.
pub const RADIUS_MD: Pixels = px(6.0);
/// Floating surfaces: menus, popovers, toasts, the palette; segmented
/// control wells.
pub const RADIUS_LG: Pixels = px(8.0);
/// Cards and panels: settings groups, duplicate cards, previews.
pub const RADIUS_XL: Pixels = px(12.0);
/// Large sheets and dialogs.
pub const RADIUS_2XL: Pixels = px(16.0);

/// System appearance (Dark or Light). Media stage surfaces stay dark in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}

#[cfg(test)]
thread_local! {
    static TEST_APPEARANCE: std::cell::Cell<Appearance> = const { std::cell::Cell::new(Appearance::Dark) };
    static TEST_INCREASED_CONTRAST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl From<gpui::WindowAppearance> for Appearance {
    fn from(appearance: gpui::WindowAppearance) -> Self {
        match appearance {
            gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight => Self::Light,
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark => Self::Dark,
        }
    }
}

/// The system appearance the palette follows: set from the main window
/// as it opens (`main.rs`) and on every change
/// (`LuminaApp::apply_system_appearance`).
/// On Linux GPUI learns the colour scheme from the desktop portal shortly
/// after the window opens, and reports Light when there is no portal.
#[cfg(not(test))]
static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Switches the palette to `appearance`. Returns whether it changed: every
/// token is read while elements are built, so the caller redraws the
/// windows then. GPUI reports the OS setting on macOS and, through the
/// desktop portal, on Linux, and tells the main window when it changes.
pub fn set_appearance(appearance: Appearance) -> bool {
    #[cfg(test)]
    {
        TEST_APPEARANCE.with(|a| a.replace(appearance)) != appearance
    }
    #[cfg(not(test))]
    {
        use std::sync::atomic::Ordering;
        LIGHT.swap(appearance == Appearance::Light, Ordering::Relaxed)
            != (appearance == Appearance::Light)
    }
}

#[cfg(all(not(test), target_os = "macos"))]
fn system_increased_contrast() -> bool {
    extern "C" {
        fn lumina_increase_contrast() -> std::os::raw::c_int;
    }
    // SAFETY: takes no arguments and only reads an NSWorkspace property.
    unsafe { lumina_increase_contrast() != 0 }
}

#[cfg(all(not(test), not(target_os = "macos")))]
fn system_increased_contrast() -> bool {
    false
}

/// Active appearance: the system's, kept current by [`set_appearance`].
pub fn appearance() -> Appearance {
    #[cfg(test)]
    {
        TEST_APPEARANCE.with(|a| a.get())
    }
    #[cfg(not(test))]
    {
        if LIGHT.load(std::sync::atomic::Ordering::Relaxed) {
            Appearance::Light
        } else {
            Appearance::Dark
        }
    }
}

/// Whether the OS Increase Contrast accessibility setting is active.
pub fn increased_contrast() -> bool {
    #[cfg(test)]
    {
        TEST_INCREASED_CONTRAST.with(|c| c.get())
    }
    #[cfg(not(test))]
    {
        static CONTRAST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *CONTRAST.get_or_init(system_increased_contrast)
    }
}

/// Resolves a semantic color across `(Appearance, increased_contrast)`.
macro_rules! tokens {
    ($($(#[$m:meta])* $name:ident = ($dark:literal, $dark_hc:literal, $light:literal, $light_hc:literal);)*) => {
        $($(#[$m])* #[inline] pub fn $name() -> Rgba {
            let hex = match (appearance(), increased_contrast()) {
                (Appearance::Dark, false) => $dark,
                (Appearance::Dark, true) => $dark_hc,
                (Appearance::Light, false) => $light,
                (Appearance::Light, true) => $light_hc,
            };
            rgb(hex)
        })*
    };
}

/// Like `tokens!`, for colours with alpha (`0xRRGGBBAA`).
macro_rules! tokens_alpha {
    ($($(#[$m:meta])* $name:ident = $hex:literal;)*) => {
        $($(#[$m])* #[inline] pub fn $name() -> Rgba { rgba($hex) })*
    };
}

// The `lumina.pen` variables: (dark, dark+high-contrast, light, light+high-contrast).
tokens! {
    /// Main canvas and inset fields.
    bg_0 = (0x0E0E0F, 0x080809, 0xF5F5F4, 0xFFFFFF);
    /// Sidebar, cards, panels and dialogs.
    bg_1 = (0x151516, 0x111112, 0xEBEBEA, 0xF2F2F0);
    /// Buttons, fields, chips, badges and hover.
    bg_2 = (0x1C1C1E, 0x1A1A1C, 0xE1E1E0, 0xE6E6E4);
    /// Selected row or segment, control hover, tracks.
    bg_3 = (0x262628, 0x262628, 0xD4D4D2, 0xD6D6D4);
    /// 1px outlines.
    line = (0x2A2A2C, 0x48484A, 0xD1D1CF, 0x8E8E8C);
    /// Stronger outlines.
    line_2 = (0x3A3A3C, 0x646466, 0xB8B8B6, 0x6E6E6C);
    /// Primary text.
    t1 = (0xF4F4F2, 0xFFFFFF, 0x141415, 0x000000);
    /// Secondary text, idle row labels and icons.
    t2 = (0xA3A3A1, 0xC8C8C6, 0x4A4A48, 0x2C2C2B);
    /// Section labels, placeholders and meta lines: 4.5:1 or better on
    /// bg-0/bg-1, so essential text stays AA there.
    t3 = (0x858583, 0xA8A8A6, 0x5C5C5A, 0x454544);
    accent = (0xE9A23B, 0xF0AE4A, 0x7A4400, 0x663800);
    danger = (0xE8584F, 0xFF6B61, 0xB8251E, 0x991610);
    /// Orange, not amber: a warning must not read as a selection.
    warn = (0xEE8A3C, 0xF27D30, 0x994400, 0x803600);
    positive = (0x5BC27A, 0x6FD68E, 0x186E34, 0x105727);
}

tokens_alpha! {
    /// Accent wash: selected cards, drag marquee.
    accent_soft = 0xE9A23B26;
    /// Positive wash: the link preview's ready tick. The alpha
    /// follows `accent_soft`.
    positive_soft = 0x5BC27A26;
    /// Accent-tinted 1 px outlines: the empty search's Drop chips.
    accent_outline = 0xE9A23B59;
    /// Danger wash: error banners and panels.
    danger_soft = 0xE8584F1F;
    /// Danger-tinted 1 px outlines: a failed card or danger row, and the
    /// unreachable-library glyph.
    danger_outline = 0xE8584F4D;
}

// Colours the app needs that the design has no variable for.
tokens! {
    /// Letterbox behind media (stays dark in all appearances).
    bg_media = (0x000000, 0x000000, 0x000000, 0x000000);
    /// Viewer, Compare and Map stage: near-black in Dark, the canvas
    /// colour in Light, so the chrome drawn on it follows the theme.
    bg_stage = (0x09090A, 0x040405, 0xF5F5F4, 0xFFFFFF);
    /// Where a photo is drawn while it loads or after it fails, and behind
    /// photos letterboxed for comparison: black in Dark, a neutral fill on
    /// the Light stage. Video and full-screen media keep `bg_media`.
    bg_canvas = (0x000000, 0x000000, 0xE1E1E0, 0xE6E6E4);
    /// Menus, popovers, tooltips and HUDs.
    bg_float = (0x1A1A1C, 0x18181A, 0xFFFFFF, 0xFFFFFF);
    /// Text and icons on an `accent` fill.
    on_accent = (0x1A1206, 0x1A1206, 0xFFFFFF, 0xFFFFFF);
    /// Text and icons over media and `media_scrim`.
    on_media = (0xFFFFFF, 0xFFFFFF, 0xFFFFFF, 0xFFFFFF);
    /// `accent` over media and its scrims (grid badges, PiP badge): the
    /// Dark values in both appearances, since the surface is always dark.
    accent_on_media = (0xE9A23B, 0xF0AE4A, 0xE9A23B, 0xF0AE4A);
    /// `danger` over media and its scrims.
    danger_on_media = (0xE8584F, 0xFF6B61, 0xE8584F, 0xFF6B61);
    /// The volume slider's empty track on the transport bar. Decorative:
    /// the filled part (`t1`) shows the level.
    volume_track = (0x2F2F30, 0x48484A, 0xC6C6C4, 0x9A9A98);
    /// Hovered `accent` fill (the design has no hover state).
    accent_hover = (0xF2B65E, 0xF7C274, 0x613600, 0x4D2A00);
    /// Shortcut hints on an `accent` fill (a hovered menu row).
    accent_hint = (0x5A4214, 0x5A4214, 0xFFE8C2, 0xFFE8C2);
    /// Keyboard focus on fields and controls. Neutral: amber means selection.
    focus_ring = (0xAAAAA8, 0xD4D4D2, 0x525250, 0x3A3A38);
    /// Selected sidebar row and rail button: amber at 14% over bg-1, drawn
    /// opaque. Its label is t1, its icon and count amber.
    bg_selected = (0x33291B, 0x3D301E, 0xE8DEC8, 0xE3D5B8);
    /// The album selection bar's fill: a dark amber band.
    accent_surface = (0x17120B, 0x1C150C, 0xFBF2E0, 0xF7EBD2);
    /// The album selection bar's bottom border, and the line
    /// of the viewer's original-offline bar.
    warn_border = (0x3A2E1A, 0x5E4928, 0xE0C484, 0xB89448);
    /// Fill of the viewer's original-offline bar.
    warn_surface = (0x1C1708, 0x241D0A, 0xFDF3DC, 0xFBF0D2);
    /// Text on a `warn_surface` fill.
    on_warn = (0xE8D7B0, 0xF5E8C8, 0x5C3B00, 0x452B00);
    /// Border of a danger panel or button. Invalid-value outlines use `danger`.
    danger_border = (0x45211E, 0x6E322D, 0xE6B0AB, 0xC47B74);
    /// Fill of the global error banner.
    danger_surface = (0x1E100F, 0x291412, 0xFCEAE8, 0xFADCD9);
    /// Text on a `danger_surface` fill.
    on_danger = (0xF0C4C0, 0xF7D7D4, 0x6E140F, 0x520C08);
    /// Timeline rail month bar.
    rail_bar = (0x323234, 0x525254, 0xC6C6C4, 0x9A9A98);
    /// Timeline rail month bar in the year on screen.
    rail_bar_current = (0x4A4A4D, 0x707074, 0x9E9E9C, 0x6E6E6C);
    /// Bar fills in charts and usage tracks (the Tags page usage column).
    chart_grey = (0x4E4E52, 0x6E6E72, 0x989896, 0x6E6E6C);
    /// The back plate of an album card's stack (frame Back2).
    plate = (0x2A2A2C, 0x3E3E40, 0xD4D4D2, 0xB4B4B2);
    /// The middle plate of an album card's stack (frame Back1).
    plate_2 = (0x3A3A3C, 0x525254, 0xC2C2C0, 0x9C9C9A);

    // Metadata marks. Grid cards draw them white on a scrim over the photo.
    rating = (0xE9A23B, 0xF0AE4A, 0x7A4400, 0x663800);
    /// Empty star outlines: dimmer than text, still 3:1 on every surface.
    rating_unset = (0x77797F, 0x98989D, 0x6E6E73, 0x525257);
    label_red = (0xE5484D, 0xFF6368, 0xE5484D, 0xC92D32);
    label_orange = (0xF28C38, 0xFFA04D, 0xF28C38, 0xD16B17);
    label_yellow = (0xF5D90A, 0xFFE629, 0xE5C600, 0xB89E00);
    label_green = (0x46A758, 0x58C46C, 0x46A758, 0x2E853E);
    label_blue = (0x3E8BF5, 0x5CA0FF, 0x3E8BF5, 0x206BD4);
    label_purple = (0x8E4EC6, 0xA86BE0, 0x8E4EC6, 0x7034A6);
}

/// The colour for a metadata label id (1..=6), or `None` for "no label".
///
/// The label menu, its swatches and the grid's label dot all read this one
/// table, so a palette change cannot make them disagree.
pub fn label_color(id: u8) -> Option<Rgba> {
    match id {
        1 => Some(label_red()),
        2 => Some(label_orange()),
        3 => Some(label_yellow()),
        4 => Some(label_green()),
        5 => Some(label_blue()),
        6 => Some(label_purple()),
        _ => None,
    }
}

tokens_alpha! {
    /// Hovered `danger_soft` button.
    danger_bg_hover = 0xE8584F33;
    /// A key hint on an accent button: on_accent at 20%.
    on_accent_kbd = 0x1A120633;
    /// Dialog scrim.
    scrim = 0x080808D9;
    /// Library dim behind modals and sheets: the grid stays readable.
    modal_dim = 0x00000066;
    /// Badges and buttons drawn over media.
    media_scrim = 0x000000A6;
    /// The key photo badge on an album's cover card (70% black).
    key_photo_scrim = 0x000000B3;
    /// Video scrub strip frames after the playhead (42% black).
    strip_dim = 0x0000006B;
    /// Chapter ticks over the scrub strip.
    strip_tick = 0xFFFFFFD9;
    /// The video volume slider's track (white 15%).
    /// Secondary text over media: an album header's breadcrumb (white 60%).
    on_media_muted = 0xFFFFFF99;
    /// Meta lines over media: an album header's counts (white 70%).
    on_media_meta = 0xFFFFFFB3;
    /// Top of [`header_fade`]: enough to keep the breadcrumb legible.
    header_fade_top = 0x00000066;
    /// Bottom of [`header_fade`], behind the title and meta line.
    header_fade_bottom = 0x000000CC;
    /// Unselected check circle on a tile in selection mode.
    check_idle = 0x00000059;
    /// Library card surface. Cards are transparent by request: thumbnails sit
    /// directly on the library background; selection shows as an outline.
    card_surface = 0x00000000;
}

/// The scrim over an album header's cover: darkest at the bottom, where
/// the white title and meta line sit.
pub fn header_fade() -> gpui::Background {
    gpui::linear_gradient(
        180.0,
        gpui::linear_color_stop(header_fade_top(), 0.0),
        gpui::linear_color_stop(header_fade_bottom(), 1.0),
    )
}

/// Section label (LIBRARY, TAGS, ...): 10px semibold `t3`. Callers add
/// spacing; sidebar and inspector sections sit 16px below the previous.
pub fn section_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(TEXT_CAPTION)
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(t3())
        .child(text.into())
}

/// Body and UI text.
pub const FONT_SANS: &str = "Inter";
/// The wordmark and page titles (600 only).
pub const FONT_DISPLAY: &str = "Inter Tight";
/// Keyboard shortcut keycaps and file paths only.
pub const FONT_MONO: &str = "JetBrains Mono";

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `.rs` file under `src/`, tests excluded, with its path.
    fn ui_sources() -> Vec<(std::path::PathBuf, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
            for entry in std::fs::read_dir(dir).expect("src dir") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n != "tests") {
                        walk(&path, out);
                    }
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).expect("source");
                    out.push((path, text));
                }
            }
        }
        let mut out = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut out,
        );
        out
    }

    #[test]
    fn icon_sizes_come_from_the_icon_scale() {
        let raw: Vec<String> = ui_sources()
            .into_iter()
            .flat_map(|(path, text)| {
                // A call's size follows its first comma; calls span lines.
                let mut hits = Vec::new();
                for (at, _) in text.match_indices(concat!("render_", "icon(")) {
                    let call = &text[at..text.len().min(at + 160)];
                    let size = call.split(',').nth(1).unwrap_or("").trim_start();
                    if size.starts_with("px(")
                        && size[3..].starts_with(|c: char| c.is_ascii_digit())
                    {
                        let line = text[..at].lines().count();
                        hits.push(format!("{}:{line}", path.display()));
                    }
                }
                hits
            })
            .collect();
        assert!(
            raw.is_empty(),
            "icon sizes use the ICON_* tokens, not raw sizes: {raw:#?}"
        );
    }

    #[test]
    fn radii_come_from_the_radius_scale() {
        let raw: Vec<String> = ui_sources()
            .into_iter()
            .flat_map(|(path, text)| {
                text.lines()
                    .enumerate()
                    .filter(|(_, line)| line.contains(concat!("rounded(", "px(")))
                    .map(|(i, _)| format!("{}:{}", path.display(), i + 1))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(
            raw.is_empty(),
            "radii use the RADIUS_* tokens, not raw sizes: {raw:#?}"
        );
    }

    #[test]
    fn animations_go_through_motion() {
        let raw: Vec<String> = ui_sources()
            .into_iter()
            .filter(|(path, _)| !path.ends_with("motion.rs"))
            .flat_map(|(path, text)| {
                text.lines()
                    .enumerate()
                    // Spelled in pieces so this test does not match itself.
                    .filter(|(_, line)| {
                        line.contains(concat!(".with_", "animation("))
                            || line.contains(concat!("Animation::", "new("))
                    })
                    .map(|(i, _)| format!("{}:{}", path.display(), i + 1))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(
            raw.is_empty(),
            "animations use the motion.rs helpers and durations: {raw:#?}"
        );
    }

    #[test]
    fn text_sizes_come_from_the_type_scale() {
        let raw: Vec<String> = ui_sources()
            .into_iter()
            .flat_map(|(path, text)| {
                text.lines()
                    .enumerate()
                    .filter(|(_, line)| {
                        // Spelled in pieces so this test does not match itself.
                        line.contains(concat!("text_size(", "px("))
                            || ["xs", "sm", "base", "lg"]
                                .iter()
                                .any(|n| line.contains(&format!(".text_{n}()")))
                    })
                    .map(|(i, _)| format!("{}:{}", path.display(), i + 1))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(
            raw.is_empty(),
            "text sizes use the TEXT_* tokens, not raw sizes: {raw:#?}"
        );
    }

    #[test]
    fn label_ids_map_to_the_six_palette_colours() {
        let expected = [
            label_red(),
            label_orange(),
            label_yellow(),
            label_green(),
            label_blue(),
            label_purple(),
        ];
        for (index, colour) in expected.into_iter().enumerate() {
            assert_eq!(label_color(index as u8 + 1), Some(colour));
        }
        assert_eq!(label_color(0), None, "0 is no label");
        assert_eq!(label_color(7), None, "an unknown id has no colour");
    }

    // WCAG relative luminance contrast, so palette tweaks can't silently break legibility.
    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let l = |c: Rgba| {
            let f = |v: f32| {
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        };
        let (x, y) = (l(a), l(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[core::prelude::v1::test]
    fn card_surface_is_transparent() {
        assert_eq!(
            card_surface().a,
            0.0,
            "grid cards must not paint a surface behind thumbnails"
        );
    }

    fn with_palette(app: Appearance, hc: bool, f: impl FnOnce()) {
        let prev_app = TEST_APPEARANCE.with(|a| a.replace(app));
        let prev_hc = TEST_INCREASED_CONTRAST.with(|c| c.replace(hc));
        f();
        TEST_APPEARANCE.with(|a| a.set(prev_app));
        TEST_INCREASED_CONTRAST.with(|c| c.set(prev_hc));
    }

    #[core::prelude::v1::test]
    fn the_palette_follows_a_system_appearance_change() {
        with_palette(Appearance::Dark, false, || {
            let dark_text = t1();
            assert!(
                set_appearance(gpui::WindowAppearance::VibrantLight.into()),
                "switching to Light is a change the windows must redraw for"
            );
            assert_eq!(appearance(), Appearance::Light);
            assert_ne!(t1(), dark_text, "text tokens take the Light values");
            assert!(
                !set_appearance(gpui::WindowAppearance::Light.into()),
                "the same appearance again needs no redraw"
            );
            assert!(set_appearance(gpui::WindowAppearance::Dark.into()));
            assert_eq!(t1(), dark_text, "and back to Dark");
        });
    }

    #[core::prelude::v1::test]
    fn focus_ring_is_neutral_and_visible() {
        for (app, hc) in [
            (Appearance::Dark, false),
            (Appearance::Dark, true),
            (Appearance::Light, false),
            (Appearance::Light, true),
        ] {
            with_palette(app, hc, || {
                let f = focus_ring();
                assert!(
                    (f.r - f.b).abs() < 0.02 && (f.g - f.b).abs() < 0.02,
                    "focus is grey, not amber ({app:?}, hc={hc})"
                );
                for bg in [bg_0(), bg_1(), bg_2(), bg_3(), bg_float()] {
                    assert!(
                        contrast(f, bg) >= 3.0,
                        "the focus border needs 3:1 against the field (WCAG 1.4.11) ({app:?}, hc={hc})"
                    );
                }
                assert!(contrast(f, bg_stage()) >= 3.0);
            });
        }
    }

    #[core::prelude::v1::test]
    fn pen_text_pairs_meet_aa() {
        for (app, hc) in [
            (Appearance::Dark, false),
            (Appearance::Dark, true),
            (Appearance::Light, false),
            (Appearance::Light, true),
        ] {
            with_palette(app, hc, || {
                let chrome = [bg_0(), bg_1(), bg_2(), bg_3(), bg_float()];
                for bg in chrome {
                    assert!(contrast(t1(), bg) >= 4.5, "t1 AA ({app:?}, hc={hc})");
                    assert!(contrast(t2(), bg) >= 4.5, "t2 AA ({app:?}, hc={hc})");
                    assert!(
                        contrast(accent(), bg) >= 4.5,
                        "accent AA ({app:?}, hc={hc})"
                    );
                    assert!(
                        contrast(rating_unset(), bg) >= 3.0,
                        "unset stars 3:1 ({app:?}, hc={hc})"
                    );
                }
                // Viewer, Compare and Map draw their chrome on the stage
                // and the photo's own placeholder or failure card on the
                // canvas, in both appearances.
                for bg in [bg_stage(), bg_canvas()] {
                    assert!(
                        contrast(t1(), bg) >= 4.5 && contrast(t2(), bg) >= 4.5,
                        "text on the stage and canvas AA ({app:?}, hc={hc})"
                    );
                }
                assert!(
                    contrast(accent(), bg_stage()) >= 4.5,
                    "accent on the stage AA ({app:?}, hc={hc})"
                );
                assert!(
                    contrast(on_media(), bg_media()) >= 4.5,
                    "text over media AA ({app:?}, hc={hc})"
                );
                for mark in [accent_on_media(), danger_on_media()] {
                    assert!(
                        contrast(mark, bg_media()) >= 4.5,
                        "badges over media AA ({app:?}, hc={hc})"
                    );
                }
                assert!(
                    contrast(volume_track(), bg_stage()) >= 1.3,
                    "the empty volume track must show on the transport ({app:?}, hc={hc})"
                );
                for bg in [bg_0(), bg_1(), bg_2(), bg_float()] {
                    assert!(
                        contrast(danger(), bg) >= 4.5,
                        "danger AA ({app:?}, hc={hc})"
                    );
                }
                for bg in [bg_0(), bg_1()] {
                    assert!(contrast(t3(), bg) >= 4.5, "t3 AA ({app:?}, hc={hc})");
                }
                assert!(
                    contrast(on_accent(), accent()) >= 4.5,
                    "on_accent ({app:?}, hc={hc})"
                );
                assert!(
                    contrast(on_danger(), danger_surface()) >= 4.5,
                    "on_danger ({app:?}, hc={hc})"
                );
                assert!(
                    contrast(on_warn(), warn_surface()) >= 4.5,
                    "on_warn ({app:?}, hc={hc})"
                );
                for bg in [bg_0(), bg_1(), bg_2(), bg_float()] {
                    assert!(
                        contrast(positive(), bg) >= 4.5,
                        "positive AA ({app:?}, hc={hc})"
                    );
                    assert!(contrast(warn(), bg) >= 4.5, "warn AA ({app:?}, hc={hc})");
                }
                assert!(
                    contrast(bg_0(), danger()) >= 4.5,
                    "text on danger fill ({app:?}, hc={hc})"
                );
            });
        }
    }

    #[core::prelude::v1::test]
    fn selected_row_text_meets_aa() {
        for (app, hc) in [
            (Appearance::Dark, false),
            (Appearance::Dark, true),
            (Appearance::Light, false),
            (Appearance::Light, true),
        ] {
            with_palette(app, hc, || {
                let bg = bg_selected();
                assert!(
                    contrast(t1(), bg) >= 4.5,
                    "selected row t1 ({app:?}, hc={hc})"
                );
                assert!(
                    contrast(accent(), bg) >= 4.5,
                    "selected row accent ({app:?}, hc={hc})"
                );
            });
        }
    }

    #[core::prelude::v1::test]
    fn neutrals_carry_no_hue() {
        // Photos are judged against these surfaces, so they stay grey: no
        // channel may differ from another by more than 2/255.
        for (app, hc) in [
            (Appearance::Dark, false),
            (Appearance::Dark, true),
            (Appearance::Light, false),
            (Appearance::Light, true),
        ] {
            with_palette(app, hc, || {
                for c in [
                    bg_stage(),
                    bg_0(),
                    bg_1(),
                    bg_2(),
                    bg_3(),
                    bg_float(),
                    line(),
                    line_2(),
                    t1(),
                    t2(),
                    t3(),
                ] {
                    let max = c.r.max(c.g).max(c.b);
                    let min = c.r.min(c.g).min(c.b);
                    assert!(
                        max - min <= 2.5 / 255.0,
                        "{c:?} is tinted ({app:?}, hc={hc})"
                    );
                }
            });
        }
    }

    #[core::prelude::v1::test]
    fn warning_is_distinct_from_the_accent() {
        for (app, hc) in [
            (Appearance::Dark, false),
            (Appearance::Dark, true),
            (Appearance::Light, false),
            (Appearance::Light, true),
        ] {
            with_palette(app, hc, || {
                let (w, a) = (warn(), accent());
                let distance =
                    ((w.r - a.r).powi(2) + (w.g - a.g).powi(2) + (w.b - a.b).powi(2)).sqrt();
                assert!(
                    distance > 0.08,
                    "a warning must not read as a selection ({app:?}, hc={hc})"
                );
            });
        }
    }
}

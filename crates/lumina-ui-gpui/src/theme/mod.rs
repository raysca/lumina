//! Lumina theme tokens ("Safelight v2 — Optical Studio"): strictly achromatic
//! darkroom surfaces with a restrained Optical Amber accent.
//!
//! Rules: achromatic `bg_0..bg_3` surface steps keep photo color judgment true,
//! borderless toolbar chrome lets media command the room, and `line_rim` adds a
//! crisp specular edge to floating panels and HUDs (GPUI has no backdrop blur).
//! Optical Amber is reserved for selection, active stars, playheads, and modal
//! primary actions; keyboard focus is always the neutral `focus_ring`.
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

/// Active surround appearance: Darkroom (`Dark`), Neutral Studio Grey
/// (`StudioGrey`), or Light Table (`Light`). Media letterbox stays dark in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    #[default]
    Dark,
    StudioGrey,
    Light,
}

impl Appearance {
    #[cfg(not(test))]
    fn to_u8(self) -> u8 {
        match self {
            Self::Dark => 0,
            Self::StudioGrey => 1,
            Self::Light => 2,
        }
    }

    #[cfg(not(test))]
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::StudioGrey,
            2 => Self::Light,
            _ => Self::Dark,
        }
    }
}

pub use crate::config::AccentScheme;

#[cfg(not(test))]
fn accent_to_u8(scheme: AccentScheme) -> u8 {
    match scheme {
        AccentScheme::Amber => 0,
        AccentScheme::Silver => 1,
        AccentScheme::Cobalt => 2,
        AccentScheme::Teal => 3,
    }
}

#[cfg(not(test))]
fn accent_from_u8(v: u8) -> AccentScheme {
    match v {
        1 => AccentScheme::Silver,
        2 => AccentScheme::Cobalt,
        3 => AccentScheme::Teal,
        _ => AccentScheme::Amber,
    }
}

#[cfg(test)]
thread_local! {
    static TEST_APPEARANCE: std::cell::Cell<Appearance> = const { std::cell::Cell::new(Appearance::Dark) };
    static TEST_ACCENT: std::cell::Cell<AccentScheme> = const { std::cell::Cell::new(AccentScheme::Amber) };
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

/// The active surround appearance, kept current by [`set_appearance`].
#[cfg(not(test))]
static ACTIVE_APPEARANCE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The active accent scheme, kept current by [`set_accent_scheme`].
#[cfg(not(test))]
static ACTIVE_ACCENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Switches the palette to `appearance`. Returns whether it changed: every
/// token is read while elements are built, so the caller redraws the
/// windows then.
pub fn set_appearance(appearance: Appearance) -> bool {
    #[cfg(test)]
    {
        TEST_APPEARANCE.with(|a| a.replace(appearance)) != appearance
    }
    #[cfg(not(test))]
    {
        use std::sync::atomic::Ordering;
        let next = appearance.to_u8();
        ACTIVE_APPEARANCE.swap(next, Ordering::Relaxed) != next
    }
}

/// Switches the accent palette to `scheme`. Returns whether it changed.
pub fn set_accent_scheme(scheme: AccentScheme) -> bool {
    #[cfg(test)]
    {
        TEST_ACCENT.with(|a| a.replace(scheme)) != scheme
    }
    #[cfg(not(test))]
    {
        use std::sync::atomic::Ordering;
        let next = accent_to_u8(scheme);
        ACTIVE_ACCENT.swap(next, Ordering::Relaxed) != next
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

/// Active surround appearance: kept current by [`set_appearance`].
pub fn appearance() -> Appearance {
    #[cfg(test)]
    {
        TEST_APPEARANCE.with(|a| a.get())
    }
    #[cfg(not(test))]
    {
        Appearance::from_u8(ACTIVE_APPEARANCE.load(std::sync::atomic::Ordering::Relaxed))
    }
}

/// Active accent color scheme: kept current by [`set_accent_scheme`].
pub fn accent_scheme() -> AccentScheme {
    #[cfg(test)]
    {
        TEST_ACCENT.with(|a| a.get())
    }
    #[cfg(not(test))]
    {
        accent_from_u8(ACTIVE_ACCENT.load(std::sync::atomic::Ordering::Relaxed))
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
    ($($(#[$m:meta])* $name:ident = ($dark:literal, $dark_hc:literal, $grey:literal, $grey_hc:literal, $light:literal, $light_hc:literal);)*) => {
        $($(#[$m])* #[inline] pub fn $name() -> Rgba {
            let hex = match (appearance(), increased_contrast()) {
                (Appearance::Dark, false) => $dark,
                (Appearance::Dark, true) => $dark_hc,
                (Appearance::StudioGrey, false) => $grey,
                (Appearance::StudioGrey, true) => $grey_hc,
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

/// Resolves an alpha colour across `(Appearance, increased_contrast)`.
macro_rules! tokens_alpha_adaptive {
    ($($(#[$m:meta])* $name:ident = ($dark:literal, $dark_hc:literal, $grey:literal, $grey_hc:literal, $light:literal, $light_hc:literal);)*) => {
        $($(#[$m])* #[inline] pub fn $name() -> Rgba {
            let hex = match (appearance(), increased_contrast()) {
                (Appearance::Dark, false) => $dark,
                (Appearance::Dark, true) => $dark_hc,
                (Appearance::StudioGrey, false) => $grey,
                (Appearance::StudioGrey, true) => $grey_hc,
                (Appearance::Light, false) => $light,
                (Appearance::Light, true) => $light_hc,
            };
            rgba(hex)
        })*
    };
}

/// Resolves a 6-way `(Appearance, increased_contrast)` hex table for an accent.
#[inline]
fn resolve_6(table: [u32; 6]) -> u32 {
    match (appearance(), increased_contrast()) {
        (Appearance::Dark, false) => table[0],
        (Appearance::Dark, true) => table[1],
        (Appearance::StudioGrey, false) => table[2],
        (Appearance::StudioGrey, true) => table[3],
        (Appearance::Light, false) => table[4],
        (Appearance::Light, true) => table[5],
    }
}

/// Swatch color representing `scheme` in the active appearance (Settings picker).
pub fn accent_swatch_color(scheme: AccentScheme) -> Rgba {
    let table = match scheme {
        AccentScheme::Amber => [0xF0A83C, 0xF6B856, 0xF6B64E, 0xFBC66C, 0x8E4600, 0x743800],
        AccentScheme::Silver => [0xE4E4E6, 0xFFFFFF, 0xEAEAEC, 0xFFFFFF, 0x2A2A2C, 0x101012],
        AccentScheme::Cobalt => [0x5CA2FF, 0x80B8FF, 0x78B4FF, 0x96C6FF, 0x0A4EB8, 0x073B8F],
        AccentScheme::Teal => [0x3CC8BC, 0x64DBD0, 0x54D4C8, 0x76E2D8, 0x086862, 0x054F4A],
    };
    rgb(resolve_6(table))
}

/// Active accent color: selection rings, active controls, playheads, modal CTAs.
#[inline]
pub fn accent() -> Rgba {
    accent_swatch_color(accent_scheme())
}

/// Hovered `accent` fill.
#[inline]
pub fn accent_hover() -> Rgba {
    let table = match accent_scheme() {
        AccentScheme::Amber => [0xF5BA62, 0xFAC77A, 0xFAC56E, 0xFCD289, 0x733800, 0x5A2B00],
        AccentScheme::Silver => [0xF5F5F7, 0xFFFFFF, 0xF7F7F9, 0xFFFFFF, 0x1A1A1C, 0x000000],
        AccentScheme::Cobalt => [0x78B4FF, 0x96C6FF, 0x94C5FF, 0xB0D5FF, 0x083F96, 0x052D70],
        AccentScheme::Teal => [0x5CD6CB, 0x7CE3D9, 0x72DFD4, 0x90EAE1, 0x06524D, 0x043D39],
    };
    rgb(resolve_6(table))
}

/// Text and icons on an `accent` fill.
#[inline]
pub fn on_accent() -> Rgba {
    let table = match accent_scheme() {
        AccentScheme::Amber => [0x171005, 0x140D04, 0x171005, 0x140D04, 0xFFFFFF, 0xFFFFFF],
        AccentScheme::Silver => [0x111112, 0x080809, 0x111112, 0x080809, 0xFFFFFF, 0xFFFFFF],
        AccentScheme::Cobalt => [0x081324, 0x050D1A, 0x081324, 0x050D1A, 0xFFFFFF, 0xFFFFFF],
        AccentScheme::Teal => [0x061918, 0x041211, 0x061918, 0x041211, 0xFFFFFF, 0xFFFFFF],
    };
    rgb(resolve_6(table))
}

/// Shortcut hints on an `accent` fill (a hovered menu row).
#[inline]
pub fn accent_hint() -> Rgba {
    let table = match accent_scheme() {
        AccentScheme::Amber => [0x523B12, 0x523B12, 0x523B12, 0x523B12, 0xFFE8C2, 0xFFE8C2],
        AccentScheme::Silver => [0x4A4A4E, 0x3A3A3E, 0x4A4A4E, 0x3A3A3E, 0xD8D8DC, 0xE8E8EC],
        AccentScheme::Cobalt => [0x163156, 0x163156, 0x163156, 0x163156, 0xD4E6FF, 0xD4E6FF],
        AccentScheme::Teal => [0x123C39, 0x123C39, 0x123C39, 0x123C39, 0xCCF5F1, 0xCCF5F1],
    };
    rgb(resolve_6(table))
}

/// `accent` over media and its scrims (grid badges, PiP scrub, playhead):
/// always high-contrast against dark media in every surround appearance.
#[inline]
pub fn accent_on_media() -> Rgba {
    let (norm, hc) = match accent_scheme() {
        AccentScheme::Amber => (0xF0A83C, 0xF6B856),
        AccentScheme::Silver => (0xEAEAEC, 0xFFFFFF),
        AccentScheme::Cobalt => (0x5CA2FF, 0x80B8FF),
        AccentScheme::Teal => (0x3CC8BC, 0x64DBD0),
    };
    rgb(if increased_contrast() { hc } else { norm })
}

/// Text and icons on an `accent_on_media` fill.
#[inline]
pub fn on_accent_media() -> Rgba {
    let hex = match accent_scheme() {
        AccentScheme::Amber => 0x171005,
        AccentScheme::Silver => 0x111112,
        AccentScheme::Cobalt => 0x081324,
        AccentScheme::Teal => 0x061918,
    };
    rgb(hex)
}

/// The album selection bar's subtle tinted band.
#[inline]
pub fn accent_surface() -> Rgba {
    let table = match accent_scheme() {
        AccentScheme::Amber => [0x17130C, 0x1C160D, 0x322C22, 0x362F24, 0xFBF3E4, 0xF7EBD2],
        AccentScheme::Silver => [0x1A1A1C, 0x202022, 0x323234, 0x38383A, 0xECECEB, 0xE2E2E0],
        AccentScheme::Cobalt => [0x0E1521, 0x121C2B, 0x242C38, 0x283242, 0xEAF2FC, 0xDCE9FA],
        AccentScheme::Teal => [0x0C1A19, 0x102220, 0x22302F, 0x263836, 0xE8F7F5, 0xD8F0ED],
    };
    rgb(resolve_6(table))
}

/// Accent wash: selected cards, drag marquee, active toggle chips.
/// Derived from `accent()` so Light + Silver stays a crisp dark graphite wash
/// rather than disappearing against light chrome.
#[inline]
pub fn accent_soft() -> Rgba {
    let mut c = accent();
    c.a = 0.16;
    c
}

/// Luminous accent wash over dark video frames (loop ranges, scrub bar) in all
/// surround appearances.
#[inline]
pub fn accent_soft_on_media() -> Rgba {
    let mut c = accent_on_media();
    c.a = 0.22;
    c
}

/// Accent-tinted 1 px outlines: the empty search's Drop chips.
/// Derived from `accent()` so polarity tracks Light vs Dark/Studio Grey.
#[inline]
pub fn accent_outline() -> Rgba {
    let mut c = accent();
    c.a = 0.36;
    c
}

/// A key hint on an accent button: adapts to dark ink vs white ink on `accent`.
#[inline]
pub fn on_accent_kbd() -> Rgba {
    match appearance() {
        Appearance::Light => rgba(0xFFFFFF33),
        Appearance::Dark | Appearance::StudioGrey => rgba(0x00000033),
    }
}

// Optical Studio surround tokens:
// (dark, dark+hc, studio-grey, studio-grey+hc, light, light+hc).
tokens! {
    /// Main canvas and inset fields.
    bg_0 = (0x0C0C0D, 0x080809, 0x262627, 0x1E1E1F, 0xF8F8F7, 0xFFFFFF);
    /// Sidebar, cards, panels and dialogs.
    bg_1 = (0x141415, 0x101011, 0x2E2E30, 0x262628, 0xEFEFEE, 0xF4F4F3);
    /// Buttons, fields, chips, badges and hover.
    bg_2 = (0x1D1D1F, 0x1A1A1C, 0x38383A, 0x323234, 0xE4E4E3, 0xE8E8E7);
    /// Selected row or segment, control hover, tracks.
    bg_3 = (0x28282A, 0x2B2B2D, 0x444446, 0x424244, 0xD8D8D7, 0xD4D4D3);
    /// 1px structural dividers and subtle outlines.
    line = (0x242426, 0x48484A, 0x464648, 0x6E6E70, 0xD4D4D2, 0x8E8E8C);
    /// Stronger outlines.
    line_2 = (0x363638, 0x646466, 0x58585A, 0x8A8A8C, 0xBABAB8, 0x6E6E6C);
    /// Primary text.
    t1 = (0xF5F5F4, 0xFFFFFF, 0xF5F5F5, 0xFFFFFF, 0x141415, 0x000000);
    /// Secondary text, idle row labels and icons.
    t2 = (0xA8A8AA, 0xCECED0, 0xC6C6C8, 0xE4E4E6, 0x4C4C4E, 0x2E2E30);
    /// Section labels, placeholders and meta lines: 4.5:1 or better on
    /// bg-0/bg-1, so essential text stays AA there.
    t3 = (0x868688, 0xACACAE, 0xA6A6A8, 0xC8C8CA, 0x606062, 0x464648);
    danger = (0xEE5D54, 0xFF736A, 0xFF8078, 0xFF9890, 0xC02921, 0x991811);
    /// Orange, distinct from every accent: a warning must not read as a selection.
    warn = (0xE8742C, 0xF2843D, 0xFA9650, 0xFFAA6E, 0xA83E00, 0x8A3200);
    positive = (0x4CC37A, 0x66D992, 0x63DA8F, 0x82E8A8, 0x166E36, 0x0E5427);
}

tokens_alpha! {
    /// Positive wash: the link preview's ready tick.
    positive_soft = 0x4CC37A26;
    /// Danger wash: error banners and panels.
    danger_soft = 0xEE5D541F;
    /// Danger-tinted 1 px outlines: a failed card or danger row, and the
    /// unreachable-library glyph.
    danger_outline = 0xEE5D544D;
}

tokens_alpha_adaptive! {
    /// Immersive fullscreen HUD backdrop: translucent dark over cinema black in
    /// Dark mode, translucent studio grey in Studio Grey, translucent warm
    /// canvas in Light mode so adaptive HUD text meets WCAG AA in all modes.
    immersive_hud_bg = (0x0C0C0DE8, 0x080809F5, 0x202021EB, 0x1A1A1BF5, 0xF6F6F5EC, 0xFFFFFFFA);
    /// Crisp 1px specular rim on floating menus, popovers, HUDs and modals.
    line_rim = (0xFFFFFF1A, 0xFFFFFF40, 0xFFFFFF24, 0xFFFFFF4D, 0x0000001A, 0x0000004D);
    /// Floating HUD surface (bottom dock, zoom pill): high-opacity tint.
    hud_surface = (0x18181AEF, 0x141416FA, 0x303032F2, 0x28282AFA, 0xFFFFFFF2, 0xFFFFFFFF);
    /// Viewer photo drop shadow: deep in Dark, balanced in Studio Grey, airy in Light.
    photo_shadow_color = (0x000000A6, 0x000000BF, 0x00000080, 0x000000A6, 0x00000028, 0x00000040);
}

// Colours the app needs that the base palette has no slot for.
tokens! {
    /// Letterbox behind media (stays dark in all appearances).
    bg_media = (0x000000, 0x000000, 0x000000, 0x000000, 0x000000, 0x000000);
    /// Viewer, Compare and Map stage: near-black in Dark, neutral mid-grey in
    /// Studio Grey, and archival paper in Light so chrome follows the theme.
    bg_stage = (0x080809, 0x040405, 0x202021, 0x1A1A1B, 0xF6F6F5, 0xFFFFFF);
    /// Where a photo is drawn while it loads or after it fails, and behind
    /// photos letterboxed for comparison.
    bg_canvas = (0x000000, 0x000000, 0x1A1A1B, 0x141415, 0xE4E4E3, 0xE8E8E7);
    /// Menus, popovers, tooltips and HUDs.
    bg_float = (0x1E1E20, 0x18181A, 0x343436, 0x2C2C2E, 0xFFFFFF, 0xFFFFFF);
    /// Text and icons over media and `media_scrim`.
    on_media = (0xFFFFFF, 0xFFFFFF, 0xFFFFFF, 0xFFFFFF, 0xFFFFFF, 0xFFFFFF);
    /// `danger` over media and its scrims.
    danger_on_media = (0xEE5D54, 0xFF736A, 0xEE5D54, 0xFF736A, 0xEE5D54, 0xFF736A);
    /// Outer border for always-dark PiP window (dark-tuned in all appearances).
    pip_border = (0x363638, 0x5C5C5E, 0x48484A, 0x6E6E70, 0x363638, 0x5C5C5E);
    /// Offline mini-map & Places land fill (distinct from `map_water` in all modes).
    map_land = (0x2A2A2D, 0x3E3E42, 0x444447, 0x5C5C60, 0xC8C8C6, 0xA8A8A6);
    /// Offline mini-map & Places ocean fill.
    map_water = (0x0F0F11, 0x09090B, 0x222224, 0x1A1A1C, 0xF4F4F2, 0xFFFFFF);
    /// The volume slider's empty track on the transport bar. Decorative:
    /// the filled part (`t1`) shows the level.
    volume_track = (0x2F2F30, 0x48484A, 0x4A4A4C, 0x6C6C6E, 0xC6C6C4, 0x9A9A98);
    /// Keyboard focus on fields and controls. Always neutral grey.
    focus_ring = (0xB4B4B6, 0xDCDCDD, 0xD0D0D2, 0xF0F0F2, 0x545456, 0x343436);
    /// Selected sidebar row and rail button: neutral graphite harmonized with all accents.
    bg_selected = (0x242426, 0x2E2E30, 0x3A3A3C, 0x464648, 0xE2E2E0, 0xD4D4D2);
    /// The album selection bar's bottom border, and the line
    /// of the viewer's original-offline bar.
    warn_border = (0x3A2E1A, 0x5E4928, 0x69542E, 0x8A6E3C, 0xE0C484, 0xB89448);
    /// Fill of the viewer's original-offline bar.
    warn_surface = (0x1C1708, 0x241D0A, 0x362C1A, 0x3E321C, 0xFDF3DC, 0xFBF0D2);
    /// Text on a `warn_surface` fill.
    on_warn = (0xE8D7B0, 0xF5E8C8, 0xF5E8C8, 0xFFF4DC, 0x5C3B00, 0x452B00);
    /// Border of a danger panel or button. Invalid-value outlines use `danger`.
    danger_border = (0x45211E, 0x6E322D, 0x6E3531, 0x914640, 0xE6B0AB, 0xC47B74);
    /// Fill of the global error banner.
    danger_surface = (0x1E100F, 0x291412, 0x38201F, 0x442624, 0xFCEAE8, 0xFADCD9);
    /// Text on a `danger_surface` fill.
    on_danger = (0xF0C4C0, 0xF7D7D4, 0xF7D7D4, 0xFFEAE8, 0x6E140F, 0x520C08);
    /// Timeline rail month bar.
    rail_bar = (0x323234, 0x525254, 0x4C4C4E, 0x6E6E70, 0xC6C6C4, 0x9A9A98);
    /// Timeline rail month bar in the year on screen.
    rail_bar_current = (0x4A4A4D, 0x707074, 0x6E6E70, 0x929296, 0x9E9E9C, 0x6E6E6C);
    /// Bar fills in charts and usage tracks (the Tags page usage column).
    chart_grey = (0x4E4E52, 0x6E6E72, 0x6E6E72, 0x929296, 0x989896, 0x6E6E6C);
    /// The back plate of an album card's stack (frame Back2).
    plate = (0x242426, 0x3E3E40, 0x3E3E40, 0x58585A, 0xD4D4D2, 0xB4B4B2);
    /// The middle plate of an album card's stack (frame Back1).
    plate_2 = (0x343436, 0x525254, 0x4E4E50, 0x6C6C6E, 0xC2C2C0, 0x9C9C9A);

    // Metadata marks. Grid cards draw them white on a scrim over the photo.
    rating = (0xF0A83C, 0xF6B856, 0xF6B64E, 0xFBC66C, 0x8E4600, 0x743800);
    /// Empty star outlines: dimmer than text, still 3:1 on every surface.
    rating_unset = (0x77797F, 0x98989D, 0x9E9EA0, 0xBCBCBE, 0x6E6E73, 0x525257);
    label_red = (0xE5484D, 0xFF6368, 0xE5484D, 0xFF6368, 0xE5484D, 0xC92D32);
    label_orange = (0xF28C38, 0xFFA04D, 0xF28C38, 0xFFA04D, 0xF28C38, 0xD16B17);
    label_yellow = (0xF5D90A, 0xFFE629, 0xF5D90A, 0xFFE629, 0xE5C600, 0xB89E00);
    label_green = (0x46A758, 0x58C46C, 0x46A758, 0x58C46C, 0x46A758, 0x2E853E);
    label_blue = (0x3E8BF5, 0x5CA0FF, 0x3E8BF5, 0x5CA0FF, 0x3E8BF5, 0x206BD4);
    label_purple = (0x8E4EC6, 0xA86BE0, 0x8E4EC6, 0xA86BE0, 0x8E4EC6, 0x7034A6);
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

    const ALL_SURROUNDS: [(Appearance, bool); 6] = [
        (Appearance::Dark, false),
        (Appearance::Dark, true),
        (Appearance::StudioGrey, false),
        (Appearance::StudioGrey, true),
        (Appearance::Light, false),
        (Appearance::Light, true),
    ];

    fn with_palette(app: Appearance, hc: bool, f: impl FnOnce()) {
        with_palette_accent(app, AccentScheme::Amber, hc, f);
    }

    fn with_palette_accent(app: Appearance, accent_kind: AccentScheme, hc: bool, f: impl FnOnce()) {
        let prev_app = TEST_APPEARANCE.with(|a| a.replace(app));
        let prev_acc = TEST_ACCENT.with(|a| a.replace(accent_kind));
        let prev_hc = TEST_INCREASED_CONTRAST.with(|c| c.replace(hc));
        f();
        TEST_APPEARANCE.with(|a| a.set(prev_app));
        TEST_ACCENT.with(|a| a.set(prev_acc));
        TEST_INCREASED_CONTRAST.with(|c| c.set(prev_hc));
    }

    #[core::prelude::v1::test]
    fn immersive_hud_text_meets_aa_over_media_in_all_modes() {
        let composite = |fg: Rgba, bg: Rgba| Rgba {
            r: fg.r * fg.a + bg.r * (1.0 - fg.a),
            g: fg.g * fg.a + bg.g * (1.0 - fg.a),
            b: fg.b * fg.a + bg.b * (1.0 - fg.a),
            a: 1.0,
        };
        for (app, hc) in ALL_SURROUNDS {
            for acc in AccentScheme::ALL {
                with_palette_accent(app, acc, hc, || {
                    // Worst-case backing: black letterbox behind translucent HUD bar.
                    let over_black = composite(immersive_hud_bg(), bg_media());
                    for (name, fg) in [("t1", t1()), ("t2", t2()), ("accent", accent())] {
                        let ratio = contrast(fg, over_black);
                        assert!(
                            ratio >= 4.5,
                            "immersive HUD {name} on immersive_hud_bg ({app:?}, {acc:?}, hc={hc}): \
                             {ratio:.2}:1 < 4.5:1"
                        );
                    }
                });
            }
        }
    }

    #[core::prelude::v1::test]
    fn card_surface_is_transparent() {
        assert_eq!(
            card_surface().a,
            0.0,
            "grid cards must not paint a surface behind thumbnails"
        );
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
            assert!(set_appearance(Appearance::StudioGrey));
            assert_eq!(appearance(), Appearance::StudioGrey);
            assert!(set_appearance(gpui::WindowAppearance::Dark.into()));
            assert_eq!(t1(), dark_text, "and back to Dark");
        });
    }

    #[core::prelude::v1::test]
    fn focus_ring_is_neutral_and_visible() {
        for (app, hc) in ALL_SURROUNDS {
            with_palette(app, hc, || {
                let f = focus_ring();
                assert!(
                    (f.r - f.b).abs() < 0.02 && (f.g - f.b).abs() < 0.02,
                    "focus is grey, not tinted ({app:?}, hc={hc})"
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
        for (app, hc) in ALL_SURROUNDS {
            for acc in AccentScheme::ALL {
                with_palette_accent(app, acc, hc, || {
                    let chrome = [bg_0(), bg_1(), bg_2(), bg_3(), bg_float()];
                    for bg in chrome {
                        assert!(
                            contrast(t1(), bg) >= 4.5,
                            "t1 AA ({app:?}, {acc:?}, hc={hc})"
                        );
                        assert!(
                            contrast(t2(), bg) >= 4.5,
                            "t2 AA ({app:?}, {acc:?}, hc={hc})"
                        );
                        assert!(
                            contrast(accent(), bg) >= 4.5,
                            "accent AA ({app:?}, {acc:?}, hc={hc}): {:.2}",
                            contrast(accent(), bg)
                        );
                        assert!(
                            contrast(rating_unset(), bg) >= 3.0,
                            "unset stars 3:1 ({app:?}, {acc:?}, hc={hc})"
                        );
                    }
                    // Viewer, Compare and Map draw their chrome on the stage
                    // and the photo's own placeholder or failure card on the
                    // canvas, in every appearance.
                    for bg in [bg_stage(), bg_canvas()] {
                        assert!(
                            contrast(t1(), bg) >= 4.5 && contrast(t2(), bg) >= 4.5,
                            "text on the stage and canvas AA ({app:?}, {acc:?}, hc={hc})"
                        );
                    }
                    assert!(
                        contrast(accent(), bg_stage()) >= 4.5,
                        "accent on the stage AA ({app:?}, {acc:?}, hc={hc})"
                    );
                    assert!(
                        contrast(on_media(), bg_media()) >= 4.5,
                        "text over media AA ({app:?}, {acc:?}, hc={hc})"
                    );
                    for mark in [accent_on_media(), danger_on_media()] {
                        assert!(
                            contrast(mark, bg_media()) >= 4.5,
                            "badges over media AA ({app:?}, {acc:?}, hc={hc})"
                        );
                    }
                    assert!(
                        contrast(on_accent_media(), accent_on_media()) >= 4.5,
                        "on_accent_media AA ({app:?}, {acc:?}, hc={hc})"
                    );
                    assert!(
                        contrast(volume_track(), bg_stage()) >= 1.3,
                        "the empty volume track must show on the transport ({app:?}, {acc:?}, hc={hc})"
                    );
                    for bg in [bg_0(), bg_1(), bg_2(), bg_float()] {
                        assert!(
                            contrast(danger(), bg) >= 4.5,
                            "danger AA ({app:?}, {acc:?}, hc={hc}): {:.2}",
                            contrast(danger(), bg)
                        );
                    }
                    for bg in [bg_0(), bg_1()] {
                        assert!(
                            contrast(t3(), bg) >= 4.5,
                            "t3 AA ({app:?}, {acc:?}, hc={hc})"
                        );
                    }
                    assert!(
                        contrast(on_accent(), accent()) >= 4.5,
                        "on_accent ({app:?}, {acc:?}, hc={hc}): {:.2}",
                        contrast(on_accent(), accent())
                    );
                    assert!(
                        contrast(on_accent(), accent_hover()) >= 4.5,
                        "on_accent on accent_hover ({app:?}, {acc:?}, hc={hc}): {:.2}",
                        contrast(on_accent(), accent_hover())
                    );
                    assert!(
                        contrast(accent_hint(), accent()) >= 4.5,
                        "accent_hint on accent ({app:?}, {acc:?}, hc={hc}): {:.2}",
                        contrast(accent_hint(), accent())
                    );
                    assert!(
                        contrast(t1(), accent_surface()) >= 4.5,
                        "t1 on accent_surface ({app:?}, {acc:?}, hc={hc}): {:.2}",
                        contrast(t1(), accent_surface())
                    );
                    // `accent_outline` composited over `bg_0`/`bg_2` must stay visibly
                    // distinct in every mode (including Light + Silver).
                    let composite = |fg: Rgba, bg: Rgba| Rgba {
                        r: fg.r * fg.a + bg.r * (1.0 - fg.a),
                        g: fg.g * fg.a + bg.g * (1.0 - fg.a),
                        b: fg.b * fg.a + bg.b * (1.0 - fg.a),
                        a: 1.0,
                    };
                    for bg in [bg_0(), bg_1(), bg_2()] {
                        let outline = composite(accent_outline(), bg);
                        assert!(
                            contrast(outline, bg) >= 1.4,
                            "accent_outline visible on chrome ({app:?}, {acc:?}, hc={hc}): {:.2}",
                            contrast(outline, bg)
                        );
                    }
                    assert!(
                        contrast(on_danger(), danger_surface()) >= 4.5,
                        "on_danger ({app:?}, {acc:?}, hc={hc})"
                    );
                    // The delete dialog's ↵ hint: the button's ink on a 20% wash
                    // of itself, a symbol, so the non-text 3:1 floor.
                    for (ink, button) in [(bg_0(), danger()), (on_accent(), accent())] {
                        let pill = composite(Rgba { a: 0.2, ..ink }, button);
                        assert!(
                            contrast(ink, pill) >= 3.0,
                            "confirm-button key hint ({app:?}, {acc:?}, hc={hc}): {:.2}",
                            contrast(ink, pill)
                        );
                    }
                    assert!(
                        contrast(on_warn(), warn_surface()) >= 4.5,
                        "on_warn ({app:?}, {acc:?}, hc={hc})"
                    );
                    for bg in [bg_0(), bg_1(), bg_2(), bg_float()] {
                        assert!(
                            contrast(positive(), bg) >= 4.5,
                            "positive AA ({app:?}, {acc:?}, hc={hc})"
                        );
                        assert!(
                            contrast(warn(), bg) >= 4.5,
                            "warn AA ({app:?}, {acc:?}, hc={hc})"
                        );
                    }
                    assert!(
                        contrast(bg_0(), danger()) >= 4.5,
                        "text on danger fill ({app:?}, {acc:?}, hc={hc})"
                    );
                });
            }
        }
    }

    #[core::prelude::v1::test]
    fn selected_row_text_meets_aa() {
        for (app, hc) in ALL_SURROUNDS {
            for acc in AccentScheme::ALL {
                with_palette_accent(app, acc, hc, || {
                    let bg = bg_selected();
                    assert!(
                        contrast(t1(), bg) >= 4.5,
                        "selected row t1 ({app:?}, {acc:?}, hc={hc})"
                    );
                    assert!(
                        contrast(accent(), bg) >= 4.5,
                        "selected row accent ({app:?}, {acc:?}, hc={hc})"
                    );
                });
            }
        }
    }

    #[core::prelude::v1::test]
    fn neutrals_carry_no_hue() {
        // Photos are judged against these surfaces, so they stay grey: no
        // channel may differ from another by more than 2/255.
        for (app, hc) in ALL_SURROUNDS {
            with_palette(app, hc, || {
                for c in [
                    bg_stage(),
                    bg_0(),
                    bg_1(),
                    bg_2(),
                    bg_3(),
                    bg_float(),
                    bg_selected(),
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
        for (app, hc) in ALL_SURROUNDS {
            for acc in AccentScheme::ALL {
                with_palette_accent(app, acc, hc, || {
                    let (w, a) = (warn(), accent());
                    let distance =
                        ((w.r - a.r).powi(2) + (w.g - a.g).powi(2) + (w.b - a.b).powi(2)).sqrt();
                    assert!(
                        distance > 0.08,
                        "a warning must not read as a selection ({app:?}, {acc:?}, hc={hc})"
                    );
                });
            }
        }
    }
}

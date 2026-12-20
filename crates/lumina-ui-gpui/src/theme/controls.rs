//! Shared control shapes: buttons, fields, menus, rows, badges, segmented
//! controls, tooltips and label swatches. Callers add content and handlers.
use super::*;
use gpui::{
    div, px, AnyView, App, Context, Div, ElementId, Render, Rgba, SharedString, Stateful, Window,
};

fn control_base(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(10.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded(RADIUS_MD)
        .border_1()
        .cursor_pointer()
        .text_size(TEXT_SMALL)
}

/// Toolbar button: 28px tall, 6px radius, 1px border.
pub fn control(id: impl Into<ElementId>) -> Stateful<Div> {
    control_base(id)
        .border_color(line())
        .bg(bg_2())
        .hover(|s| s.bg(bg_3()))
        .text_color(t1())
}

/// Borderless toolbar control: no fill until hover. The 1px
/// border is transparent so it sizes like `control_on`.
pub fn control_ghost(id: impl Into<ElementId>) -> Stateful<Div> {
    control_base(id)
        .border_color(gpui::transparent_black())
        .hover(|s| s.bg(bg_3()))
        .text_color(t2())
}

/// `control` in the "on" state (a toggle that is active): bg-3 and t1, as a
/// selected segment in the design. The border matches the fill so it sizes
/// like `control`.
pub fn control_on(id: impl Into<ElementId>) -> Stateful<Div> {
    control_base(id)
        .bg(bg_3())
        .border_color(bg_3())
        .text_color(t1())
}

/// The one primary (amber) action in a bar.
pub fn control_primary(id: impl Into<ElementId>) -> Stateful<Div> {
    control_base(id)
        .bg(accent())
        .border_color(accent())
        .text_color(on_accent())
        .hover(|s| s.bg(accent_hover()))
}

/// Text input field: 28px tall, 6px radius, 1px border.
pub fn field(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(8.0))
        .flex()
        .flex_row()
        .items_center()
        .rounded(RADIUS_MD)
        .border_1()
        .border_color(line())
        .bg(bg_2())
        .text_size(TEXT_BODY)
        .text_color(t1())
        .cursor_text()
}

/// Floating menu container (context menus, dropdowns).
pub fn menu(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .bg(bg_float())
        .border_1()
        .border_color(line_rim())
        .rounded(RADIUS_LG)
        .shadow_lg()
        .p(px(4.0))
        .flex()
        .flex_col()
        .gap(px(1.0))
}

/// Menu item row inside a menu.
pub fn menu_item(id: impl Into<ElementId>, active: bool) -> Stateful<Div> {
    let base = menu_row(id);

    // The highlighted row is amber with dark text. Mouse hover can only
    // change the fill (GPUI fixes text colour at layout), so it stays neutral.
    if active {
        base.bg(accent()).text_color(on_accent())
    } else {
        base.text_color(t1()).hover(|s| s.bg(bg_3()))
    }
}

/// A destructive menu row (Delete): red text, filled red on hover.
pub fn menu_item_danger(id: impl Into<ElementId>) -> Stateful<Div> {
    menu_row(id)
        .text_color(danger())
        .hover(|s| s.bg(danger_surface()).text_color(on_danger()))
}

/// The shape every menu row shares.
fn menu_row(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(26.0))
        .px(px(8.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .rounded(RADIUS_SM)
        .text_size(TEXT_BODY)
        .cursor_pointer()
}

/// 8px circular color label dot.
pub fn label_dot(color: Rgba) -> Div {
    div().size(px(8.0)).rounded_full().bg(color)
}

/// Floating HUD / panel container with specular rim and elevation.
pub fn hud_panel(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .bg(hud_surface())
        .border_1()
        .border_color(line_rim())
        .rounded(RADIUS_LG)
        .shadow_lg()
}

/// Small keyboard shortcut tag (e.g. `⌘I`, `Space`).
pub fn kbd(label: impl Into<SharedString>) -> Div {
    div()
        .px(px(4.0))
        .py(px(1.0))
        .rounded(RADIUS_SM)
        .bg(bg_2())
        .border_1()
        .border_color(line())
        .text_size(TEXT_SMALL)
        .font_family(FONT_MONO)
        .text_color(t2())
        .child(crate::i18n::keys(&label.into()))
}

/// Segmented control container: `bg_0`, 8px radius,
/// `line_2` outline, 3px inset, 2px between segments.
pub fn segmented(id: impl Into<ElementId>) -> Stateful<Div> {
    let id = id.into();
    div()
        .id(id.clone())
        .p(px(3.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .rounded(RADIUS_LG)
        .bg(bg_0())
        .border_1()
        .border_color(line_2())
        // The selected segment's fill, which glides to a new selection.
        .child(crate::motion::segment_pill(id, bg_3(), segment_radius))
}

/// The pill's corners: the viewer's compact 24px segments are 4, the rest 6.
fn segment_radius(height: Pixels) -> Pixels {
    if height <= px(24.0) {
        RADIUS_SM
    } else {
        RADIUS_MD
    }
}

/// Segmented control item: 28px, 6px radius, 12.5. The selected one is
/// bg-3, t1 and medium; hover lifts only an idle one's text, so bg-3 keeps
/// meaning selected.
pub fn segmented_item(id: impl Into<ElementId>, active: bool) -> Stateful<Div> {
    let base = div()
        .id(id)
        .h(px(28.0))
        .px(px(12.0))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1()
        .whitespace_nowrap()
        .rounded(RADIUS_MD)
        .text_size(TEXT_SMALL)
        .cursor_pointer();

    if active {
        // The control's pill paints the bg-3 fill under the mark.
        base.child(crate::motion::segment_mark())
            .text_color(t1())
            .font_weight(gpui::FontWeight::MEDIUM)
    } else {
        base.text_color(t3()).hover(|s| s.text_color(t1()))
    }
}

/// Small floating label used for hover tooltips.
struct TooltipLabel {
    text: SharedString,
}

impl Render for TooltipLabel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.text.clone();
        div()
            .debug_selector(move || format!("tooltip-{label}"))
            .px_2()
            .py_1()
            .bg(bg_float())
            .border_1()
            .border_color(line_rim())
            .rounded(RADIUS_MD)
            .shadow_md()
            .text_size(TEXT_SMALL)
            .text_color(t1())
            .child(self.text.clone())
    }
}

/// Builds a tooltip closure for `.tooltip(...)`.
pub fn tooltip_label(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = crate::i18n::keys(&text.into()).into();
    move |_window, cx| cx.new(|_cx| TooltipLabel { text: text.clone() }).into()
}

/// Color labels in menu order: a hollow "No label", then the colors.
pub fn label_options() -> [(u8, Option<Rgba>, &'static str); 7] {
    [
        (0, None, "No label"),
        (1, label_color(1), "Red"),
        (2, label_color(2), "Orange"),
        (3, label_color(3), "Yellow"),
        (4, label_color(4), "Green"),
        (5, label_color(5), "Blue"),
        (6, label_color(6), "Purple"),
    ]
}

/// A 14px label swatch in a 22px hit target; the chosen one gets a 2px ring
/// with a 2px gap. `prefix` names the selector, e.g. `context-label-3`.
pub fn label_swatch(
    prefix: &'static str,
    (idx, color, name): (u8, Option<Rgba>, &'static str),
    selected: bool,
) -> Stateful<Div> {
    let swatch = div().size(px(14.0)).rounded_full();
    let swatch = match color {
        Some(c) => swatch.bg(c),
        None => swatch.border_1().border_color(t2()),
    };
    let base = div()
        .id(ElementId::NamedInteger(prefix.into(), idx as u64))
        .debug_selector(move || format!("{prefix}-{idx}"))
        .role(gpui::Role::Button)
        .aria_label(name)
        .aria_toggled(if selected {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .tooltip(tooltip_label(name))
        .size(px(22.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(swatch);
    if selected {
        base.border_2().border_color(t1())
    } else {
        base
    }
}

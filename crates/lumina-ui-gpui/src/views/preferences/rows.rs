//! Settings row widgets: a labelled section around a
//! group of rows, each row a label column with an optional description
//! and its controls on the right.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::app::preferences::SettingsButton;
use crate::app::LuminaApp;
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::page_header::text_marker;

/// A section: its 10/600 label (with an optional 11.5 note on the right),
/// 9 px above a group of rows.
pub(super) fn section(
    label: &'static str,
    note: Option<SharedString>,
    rows: impl IntoIterator<Item = Div>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(9.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(theme::section_label(label))
                .children(text_marker("settings-section", &label.into()))
                .children(note.map(|note| {
                    let marker = note.clone();
                    div()
                        // Tests read the note as `settings-section-note:<text>`.
                        .debug_selector(move || format!("settings-section-note:{marker}"))
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::t3())
                        .child(note)
                })),
        )
        .child(group(rows))
}

/// A `bg_1` card, 12 px radius, with a bottom line between its rows.
fn group(rows: impl IntoIterator<Item = Div>) -> Div {
    let mut rows: Vec<Div> = rows.into_iter().collect();
    let last = rows.pop();
    div()
        .flex()
        .flex_col()
        .px(px(16.0))
        .rounded(theme::RADIUS_XL)
        .border_1()
        .border_color(theme::line())
        .bg(theme::bg_1())
        .children(
            rows.into_iter()
                .map(|row| row.border_b_1().border_color(theme::line())),
        )
        .children(last)
}

/// One row: the label column takes the free width; `controls` sit on the
/// right, 24 px away. 43.5 tall, or 62.5 with a description.
pub(super) fn row(label: &'static str, description: Option<&'static str>, controls: Div) -> Div {
    labelled_row(label_column(label, description, None), controls)
}

/// A row about a file or folder: the label, an optional description, then
/// the full path as a caption line. The path is shortened in the middle,
/// keeping its start and end; its tooltip and VoiceOver name give all of it.
pub(super) fn path_row(
    label: &'static str,
    description: Option<&'static str>,
    id: &'static str,
    path: String,
    controls: Div,
) -> Div {
    labelled_row(
        label_column(label, description, Some(path_line(id, path))),
        controls,
    )
}

fn labelled_row(label_column: Div, controls: Div) -> Div {
    div()
        .min_h(px(43.5))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(24.0))
        .child(label_column)
        .child(controls)
}

/// The label, then the description and the path (if any) under it.
fn label_column(
    label: &'static str,
    description: Option<&'static str>,
    path: Option<Stateful<Div>>,
) -> Div {
    let lines = description.is_some() || path.is_some();
    div()
        .flex_1()
        // The label column keeps room for the longest label; past that it
        // gives way (a path line shortens) so the controls stay in the card.
        .min_w(px(160.0))
        .flex()
        .flex_col()
        .when(lines, |s| s.py(px(14.0)))
        .child(
            div()
                .text_size(theme::TEXT_BODY)
                .line_height(px(18.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::t1())
                .child(label),
        )
        .children(description.map(|text| {
            div()
                .text_size(theme::TEXT_SMALL)
                .line_height(px(16.0))
                .text_color(theme::t2())
                .child(text)
        }))
        .children(path)
}

/// A path as one caption line, shortened in the middle. Tests read it as
/// `<id>-text:<path>`.
fn path_line(id: &'static str, path: String) -> Stateful<Div> {
    let marker = path.clone();
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .role(Role::Label)
        .aria_label(SharedString::from(path.clone()))
        .tooltip(theme::tooltip_label(path.clone()))
        .min_w_0()
        .child(
            div()
                .debug_selector(move || format!("{id}-text:{marker}"))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .font_family(theme::FONT_SANS)
                .font_features(theme::tabular_figures())
                .text_size(theme::TEXT_SMALL)
                .line_height(px(16.0))
                .text_color(theme::t3())
                .child(path),
        )
}

/// A two-line stacked row for wide multi-option controls (e.g. 4-option Theme
/// and Accent bars) so every segment stays single-line and inside the card
/// even at the minimum `720×520` Settings window width.
pub(super) fn row_stacked(
    label: &'static str,
    description: Option<&'static str>,
    control: impl IntoElement,
) -> Div {
    div()
        .w_full()
        .py(px(12.0))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(10.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(theme::TEXT_BODY)
                        .line_height(px(18.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::t1())
                        .child(label),
                )
                .children(description.map(|text| {
                    div()
                        .text_size(theme::TEXT_SMALL)
                        .line_height(px(16.0))
                        .text_color(theme::t2())
                        .child(text)
                })),
        )
        .child(control)
}

/// The controls of a row, 8 px apart. Its buttons never shrink.
pub(super) fn controls() -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
}

/// A read-only value beside a row's controls: mono 11.5 `t2` (counts and
/// sizes) or sans 12.5 `t1`.
pub(super) fn value(text: &str, mono: bool) -> Div {
    let v = div().min_w_0().truncate().child(text.to_string());
    if mono {
        v.font_family(theme::FONT_SANS)
            .font_features(theme::tabular_figures())
            .text_size(theme::TEXT_SMALL)
            .text_color(theme::t2())
    } else {
        v.text_size(theme::TEXT_SMALL).text_color(theme::t1())
    }
}

/// A 34 px row button (`bg_3`, `line_2` outline, 12.5/500), with an
/// optional 14 px icon before its label. It never shrinks or wraps. The
/// Tab walk's focus shows as a `focus_ring` outline.
pub(super) fn row_button(
    app: &LuminaApp,
    cx: &mut Context<LuminaApp>,
    button: SettingsButton,
    label: &'static str,
    icon: Option<Icon>,
) -> Stateful<Div> {
    let id = button.selector();
    div()
        .id(id.clone())
        .debug_selector(move || button.selector())
        .role(Role::Button)
        .aria_label(SharedString::from(label))
        .h(px(34.0))
        .px(px(13.0))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .rounded(theme::RADIUS_LG)
        .border_1()
        .border_color(focus_border(app, button, theme::line_2()))
        .bg(theme::bg_3())
        .hover(|s| s.bg(theme::line_2()))
        .whitespace_nowrap()
        .text_size(theme::TEXT_SMALL)
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::t1())
        .cursor_pointer()
        .children(icon.map(|icon| render_icon(icon, theme::ICON_SM, theme::t2())))
        // Tests read the label as `<id>-text:<label>`.
        .child(
            div()
                .debug_selector(move || format!("{}-text:{label}", button.selector()))
                .child(label),
        )
        .on_click(cx.listener(move |this, _e: &ClickEvent, _w, cx| {
            button.press(this, cx);
        }))
}

/// `focus_ring` while the Tab walk is on `button`, else `rest`.
pub(super) fn focus_border(app: &LuminaApp, button: SettingsButton, rest: impl Into<Hsla>) -> Hsla {
    if app.settings_focus == Some(button) {
        theme::focus_ring().into()
    } else {
        rest.into()
    }
}

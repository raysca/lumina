//! The import dialog: checking the dropped or picked items, then what will be
//! copied and what skipped.

use gpui::*;

use crate::app::import::ImportDialog;
use crate::app::types::format_bytes;
use crate::theme;
use crate::LuminaApp;

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The dialog for `import.dialog`, or nothing when it is unset.
pub fn render(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> AnyElement {
    let Some(dialog) = app.import.dialog.as_ref() else {
        return Empty.into_any_element();
    };

    let cancel = |label: &'static str| {
        dialog_footer_button("import-cancel", label, "Esc", false).on_click(cx.listener(
            |this, _e: &ClickEvent, _w, cx| {
                this.cancel_import_dialog(cx);
            },
        ))
    };
    let confirm = |label: &'static str| {
        dialog_footer_button("import-confirm", label, "↵", true).on_click(cx.listener(
            |this, _e: &ClickEvent, _w, cx| {
                this.confirm_import(cx);
            },
        ))
    };
    let line = |text: String| {
        div()
            .text_size(theme::TEXT_SMALL)
            .text_color(theme::t2())
            .child(text)
    };

    let mut bar = None;
    let (title, lines, buttons): (String, Vec<String>, Vec<AnyElement>) = match dialog {
        ImportDialog::Planning {
            count,
            walk,
            checked,
        } => {
            let mut lines = Vec::new();
            let title = match (checked, walk) {
                (Some((done, total)), _) if done < total => {
                    bar = Some(*done as f32 / (*total).max(1) as f32);
                    format!(
                        "Checking… {} of {}",
                        crate::i18n::count(*done),
                        crate::i18n::count(*total)
                    )
                }
                (Some(_), _) => {
                    bar = Some(1.0);
                    "Looking for duplicates…".to_string()
                }
                (None, Some((roots_done, roots_total, files_found))) => {
                    if *roots_total > 1 {
                        lines.push(format!(
                            "{} of {} sources",
                            crate::i18n::count(*roots_done),
                            crate::i18n::count(*roots_total)
                        ));
                    }
                    lines.push(format!(
                        "{} found so far",
                        plural(*files_found, "file", "files")
                    ));
                    "Finding files…".to_string()
                }
                (None, None) => format!("Checking {}…", plural(*count, "item", "items")),
            };
            (title, lines, vec![cancel("Cancel").into_any_element()])
        }
        ImportDialog::Ready(plan) => {
            let mut lines = Vec::new();
            if plan.duplicates + plan.in_library > 0 {
                lines.push(format!(
                    "{} already in your library will be skipped",
                    plan.duplicates + plan.in_library
                ));
            }
            if plan.unsupported > 0 {
                lines.push(format!(
                    "{} will be skipped",
                    plural(plan.unsupported, "unsupported file", "unsupported files")
                ));
            }
            if plan.unreadable > 0 {
                lines.push(format!(
                    "{} could not be read",
                    plural(plan.unreadable, "file", "files")
                ));
            }
            if plan.files.is_empty() {
                (
                    "Nothing new to import".to_string(),
                    lines,
                    vec![confirm("OK").into_any_element()],
                )
            } else {
                lines.push(
                    "Copied into Imports in your library folder, sorted by date taken. \
                     The originals are not changed."
                        .to_string(),
                );
                (
                    format!(
                        "Import {} ({})",
                        plural(plan.files.len(), "item", "items"),
                        format_bytes(plan.bytes)
                    ),
                    lines,
                    vec![
                        cancel("Cancel").into_any_element(),
                        confirm("Import").into_any_element(),
                    ],
                )
            }
        }
    };

    div()
        .id("import-dialog-backdrop")
        .debug_selector(|| "import-dialog-backdrop".to_string())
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
            cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                this.cancel_import_dialog(cx);
            }),
        )
        .child(
            div()
                .id("import-dialog")
                .debug_selector(|| "import-dialog".to_string())
                .role(Role::Dialog)
                .aria_label(title.clone())
                .occlude()
                .on_mouse_down(MouseButton::Left, |_e, _w, cx| {
                    cx.stop_propagation();
                })
                .w(px(440.0))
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
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .font_family(theme::FONT_DISPLAY)
                                        .text_size(theme::TEXT_LARGE)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::t1())
                                        .child(title),
                                )
                                .children(lines.into_iter().map(line)),
                        )
                        .children(
                            bar.map(|fraction| {
                                progress_bar("import-check-progress", fraction, 396.0)
                            }),
                        )
                        .children(
                            (bar.is_none() && matches!(dialog, ImportDialog::Planning { .. }))
                                .then(|| {
                                    crate::motion::activity_bar("import-walk-activity", 396.0)
                                }),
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
                        .children(buttons),
                ),
        )
        .into_any_element()
}

/// A dialog footer button: 36 high, r9, Inter 13, with a 22×20 key hint.
/// Primary is the accent action; the other is bg-3 with a `line_2` outline.
/// `id` is also the debug selector; `label` is the accessible name.
pub fn dialog_footer_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kbd: &'static str,
    primary: bool,
) -> Stateful<Div> {
    dialog_footer_button_with(id, label, kbd, primary, true)
}

/// [`dialog_footer_button`], drawn disabled when `enabled` is false: dimmed,
/// with no hover or pointer (tests see an `{id}-text:disabled` marker). It
/// keeps whatever click handler the caller adds.
pub fn dialog_footer_button_with(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kbd: &'static str,
    primary: bool,
    enabled: bool,
) -> Stateful<Div> {
    let id_str: SharedString = id.into();
    let selector = id_str.to_string();
    let marker_id = selector.clone();
    let label: SharedString = label.into();
    let (hint_bg, hint_fg) = if primary {
        (theme::on_accent_kbd(), theme::on_accent())
    } else {
        (theme::bg_0(), theme::t3())
    };
    let button = div()
        .id(ElementId::Name(id_str))
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label.clone())
        .flex_none()
        .h(px(36.0))
        .px(px(12.0))
        .rounded(theme::RADIUS_LG)
        .border_1()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(9.0))
        .text_size(theme::TEXT_BODY);
    let (hover_bg, button) = if primary {
        (
            theme::accent_hover(),
            button
                .bg(theme::accent())
                .border_color(theme::accent())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::on_accent()),
        )
    } else {
        (
            theme::plate(),
            button
                .bg(theme::bg_3())
                .border_color(theme::line_2())
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::t1()),
        )
    };
    let button = if enabled {
        button.hover(move |s| s.bg(hover_bg)).cursor_pointer()
    } else {
        button.opacity(0.45).children(cfg!(test).then(|| {
            div()
                .absolute()
                .size_0()
                .debug_selector(move || format!("{marker_id}-text:disabled"))
        }))
    };
    button.child(label).child(
        div()
            .min_w(px(22.0))
            .h(px(20.0))
            .px(px(4.0))
            .rounded(theme::RADIUS_SM)
            .bg(hint_bg)
            .flex()
            .items_center()
            .justify_center()
            .font_family(theme::FONT_SANS)
            .font_features(theme::tabular_figures())
            .text_size(theme::TEXT_CAPTION)
            .font_weight(FontWeight::NORMAL)
            .text_color(hint_fg)
            .child(crate::i18n::keys(kbd)),
    )
}

/// Destructive variant of [`dialog_footer_button_with`], using the WCAG AA
/// verified `danger_surface` + `on_danger` pairing across all 6 appearance and
/// increased-contrast modes.
pub fn dialog_footer_danger_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kbd: &'static str,
    enabled: bool,
) -> Stateful<Div> {
    let id_str: SharedString = id.into();
    let selector = id_str.to_string();
    let marker_id = selector.clone();
    let label: SharedString = label.into();
    let on_danger = theme::on_danger();
    let button = div()
        .id(ElementId::Name(id_str))
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label.clone())
        .flex_none()
        .h(px(36.0))
        .px(px(12.0))
        .rounded(theme::RADIUS_LG)
        .border_1()
        .border_color(theme::danger())
        .bg(theme::danger_surface())
        .text_color(on_danger)
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(9.0))
        .text_size(theme::TEXT_BODY);
    let button = if enabled {
        button.hover(|s| s.opacity(0.88)).cursor_pointer()
    } else {
        button
            .opacity(0.45)
            .cursor(CursorStyle::OperationNotAllowed)
            .children(cfg!(test).then(|| {
                div()
                    .absolute()
                    .size_0()
                    .debug_selector(move || format!("{marker_id}-text:disabled"))
            }))
    };
    button.child(label).child(
        div()
            .min_w(px(22.0))
            .h(px(20.0))
            .px(px(4.0))
            .rounded(theme::RADIUS_SM)
            .bg(Rgba {
                a: 0.14,
                ..on_danger
            })
            .flex()
            .items_center()
            .justify_center()
            .font_family(theme::FONT_SANS)
            .font_features(theme::tabular_figures())
            .text_size(theme::TEXT_CAPTION)
            .font_weight(FontWeight::NORMAL)
            .text_color(on_danger)
            .child(crate::i18n::keys(kbd)),
    )
}

/// A thin determinate bar, `fraction` (0–1) of `width` filled.
pub fn progress_bar(id: &'static str, fraction: f32, width: f32) -> Div {
    div()
        .debug_selector(move || id.to_string())
        .w(px(width))
        .h(px(4.0))
        .rounded(theme::RADIUS_XS)
        .bg(theme::bg_2())
        .child(
            div()
                .h_full()
                .w(px(width * fraction.clamp(0.0, 1.0)))
                .rounded(theme::RADIUS_XS)
                .bg(theme::accent()),
        )
}

/// A full-window target for files dragged in from Finder: invisible until a
/// drag is over the window, then "Drop to import".
///
/// Uses `on_drag_move::<ExternalPaths>` and window mouse listeners instead of
/// `Div::drag_over` / `Div::on_drop` because GPUI's `FileDropEvent` does not
/// switch `last_input_modality` away from `Keyboard`, which would otherwise
/// make `hitbox.is_hovered(window)` false whenever a key was pressed last.
pub fn render_drop_target(app: &LuminaApp, cx: &mut Context<LuminaApp>) -> impl IntoElement {
    use gpui::prelude::FluentBuilder;

    let active = app.import.drop_paths.is_some();
    let entity = cx.entity().clone();
    let listeners = canvas(
        |_, _, _| (),
        move |bounds, (), window, _cx| {
            let entity_for_drop = entity.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && cx.has_active_drag()
                    && bounds.contains(&event.position)
                {
                    let paths = entity_for_drop.update(cx, |app, _cx| app.import.drop_paths.take());
                    if let Some(paths) = paths {
                        cx.stop_active_drag(window);
                        cx.stop_propagation();
                        entity_for_drop.update(cx, |app, cx| app.begin_import(paths, cx));
                    }
                }
            });
            window.on_mouse_event(move |event: &FileDropEvent, phase, _window, cx| {
                if phase == DispatchPhase::Bubble
                    && matches!(event, FileDropEvent::Exited | FileDropEvent::Ended)
                {
                    entity.update(cx, |app, cx| {
                        if app.import.drop_paths.take().is_some() {
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0();

    deferred(
        div()
            .id("import-drop-target")
            .debug_selector(|| "import-drop-target".to_string())
            .absolute()
            .inset_0()
            .on_drag_move::<ExternalPaths>(cx.listener(
                |this, event: &DragMoveEvent<ExternalPaths>, _w, cx| {
                    let next = event
                        .bounds
                        .contains(&event.event.position)
                        .then(|| event.drag(cx).paths().to_vec());
                    if this.import.drop_paths != next {
                        this.import.drop_paths = next;
                        cx.notify();
                    }
                },
            ))
            .child(listeners)
            .when(active, |d| {
                d.flex()
                    .justify_center()
                    .items_center()
                    .bg(theme::modal_dim())
                    .border_2()
                    .border_color(theme::accent())
                    .child(
                        div()
                            .id("import-drop-target-pill")
                            .debug_selector(|| "import-drop-target-pill".to_string())
                            .px_4()
                            .py_2()
                            .rounded(theme::RADIUS_LG)
                            .bg(theme::bg_1())
                            .text_size(theme::TEXT_LARGE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::t1())
                            .child("Drop to import"),
                    )
            }),
    )
    .with_priority(10)
}

//! Compact toast for transient feedback, bottom centre over the grid.
//!
//! Toasts are deliberately separate from the top error banner: catalog and
//! config write failures keep using [`LuminaApp::set_error`] (AGENTS.md §2),
//! while successful actions get a short confirmation that can be dismissed or
//! undone. Warning and danger kinds are for transient notices that change no
//! data. Only one toast is shown
//! at a time; a newer toast replaces the previous one and invalidates the older
//! auto-dismiss timer through its generation id.

use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::app::LuminaApp;
use crate::icons::{render_icon, Icon};
use crate::theme;
use crate::views::page_header::text_marker;

/// How long a toast stays on screen before dismissing itself.
/// Hovering holds it open; it closes on the first tick after the pointer leaves.
pub const TOAST_DURATION: Duration = Duration::from_secs(8);

/// What a toast reports; sets its accent bar, icon and action colour.
// ponytail: no Danger kind; write failures go to the banner (AGENTS.md §2).
// Add it with its first transient, data-free failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    /// A success.
    Positive,
    /// A refusal that changed nothing ("close the open dialog first").
    Warning,
}

impl ToastKind {
    fn colour(self) -> Rgba {
        match self {
            Self::Positive => theme::positive(),
            Self::Warning => theme::warn(),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Positive => Icon::CircleCheck,
            Self::Warning => Icon::TriangleAlert,
        }
    }

    /// Test marker name: `toast-icon-{name}`.
    fn name(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Warning => "warning",
        }
    }
}

/// The toast's text action.
// ponytail: View/Retry from the design land with their first caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastAction {
    /// Runs [`LuminaApp::undo_from_toast`].
    Undo,
    /// Runs [`LuminaApp::restart_to_update`].
    RestartToUpdate,
}

impl ToastAction {
    /// The button's label and its tooltip / VoiceOver label.
    fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Undo => ("Undo", "Undo (⌘Z)"),
            Self::RestartToUpdate => ("Restart", "Restart to Update"),
        }
    }
}

/// The single visible toast.
#[derive(Debug, Clone)]
pub struct Toast {
    pub kind: ToastKind,
    /// Short user-facing title.
    pub message: String,
    /// Optional second line under the title.
    pub subtitle: Option<String>,
    pub action: Option<ToastAction>,
    /// The pointer is over the toast, so its timer waits.
    pub hovered: bool,
    /// Generation id that pairs this toast with its auto-dismiss timer.
    id: u64,
}

/// Toast state owned by [`LuminaApp`].
#[derive(Debug, Default)]
pub struct ToastState {
    current: Option<Toast>,
    next_id: u64,
    /// The toast just dismissed, fading out, and when it went.
    leaving: Option<Toast>,
}

impl ToastState {
    /// The toast currently on screen, if any.
    pub fn current(&self) -> Option<&Toast> {
        self.current.as_ref()
    }

    /// True when a toast is currently visible.
    pub fn is_visible(&self) -> bool {
        self.current.is_some()
    }

    /// Replaces any visible toast and returns the new generation id.
    fn show(
        &mut self,
        kind: ToastKind,
        message: String,
        subtitle: Option<String>,
        action: Option<ToastAction>,
    ) -> u64 {
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        // A toast replacing one under a resting pointer gets no new hover
        // event (same element id), so it inherits the hover state.
        let hovered = self.current.as_ref().is_some_and(|toast| toast.hovered);
        self.leaving = None;
        self.current = Some(Toast {
            kind,
            message,
            subtitle,
            action,
            hovered,
            id,
        });
        id
    }

    /// Clears the visible toast. Returns true when one was showing.
    pub fn dismiss(&mut self) -> bool {
        let Some(toast) = self.current.take() else {
            return false;
        };
        if crate::motion::exits_on() {
            self.leaving = Some(toast);
        }
        true
    }

    /// The dismissed toast still fading out, if any.
    fn leaving(&self) -> Option<&Toast> {
        self.leaving.as_ref()
    }

    /// Forgets the dismissed toast, once its fade is over.
    fn clear_leaving(&mut self) {
        self.leaving = None;
    }

    /// Marks the visible toast hovered or not.
    pub fn set_hovered(&mut self, hovered: bool) {
        if let Some(toast) = self.current.as_mut() {
            toast.hovered = hovered;
        }
    }

    /// Timer tick for toast `id`: clears it unless it was replaced (Done),
    /// carries an action (stays until acted on or dismissed), or is hovered.
    fn tick(&mut self, id: u64) -> Tick {
        match self.current.as_ref() {
            Some(toast) if toast.id == id && toast.action.is_some() => Tick::Done,
            Some(toast) if toast.id == id && toast.hovered => Tick::Wait,
            Some(toast) if toast.id == id => {
                self.dismiss();
                Tick::Dismissed
            }
            _ => Tick::Done,
        }
    }
}

enum Tick {
    Wait,
    Dismissed,
    Done,
}

impl LuminaApp {
    /// Shows a success toast and replaces any visible toast.
    pub fn show_toast(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast_kind(ToastKind::Positive, message, None, None, cx);
    }

    /// Shows a success toast whose Undo button runs [`LuminaApp::undo_last`].
    ///
    /// Call this from reversible actions after their undo entry was pushed, so
    /// Undo restores the state the message describes.
    pub fn show_undo_toast(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast_kind(
            ToastKind::Positive,
            message,
            None,
            Some(ToastAction::Undo),
            cx,
        );
    }

    /// Shows a warning toast: an action was refused and nothing changed.
    pub fn show_warning_toast(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.show_toast_kind(ToastKind::Warning, message, None, None, cx);
    }

    /// Dismisses the visible toast, if any.
    pub fn dismiss_toast(&mut self, cx: &mut Context<Self>) {
        if self.toast.dismiss() {
            self.drop_toast_after_fade(cx);
            cx.notify();
        }
    }

    /// Drops the dismissed toast once its fade is over.
    ///
    /// The timer does the dropping, not the clock: a render that took longer
    /// than the fade used to find the toast already gone, so a slow frame
    /// could swallow it before it had faded at all.
    fn drop_toast_after_fade(&self, cx: &mut Context<Self>) {
        if !crate::motion::exits_on() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(crate::motion::EXIT + Duration::from_millis(16))
                .await;
            this.update(cx, |app, cx| {
                app.toast.clear_leaving();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Applies the toast's Undo and closes it.
    pub fn undo_from_toast(&mut self, cx: &mut Context<Self>) {
        self.dismiss_toast(cx);
        self.undo_last(cx);
    }

    /// Shows a toast of `kind` with an optional second line and action,
    /// replacing any visible toast.
    pub fn show_toast_kind(
        &mut self,
        kind: ToastKind,
        message: impl Into<String>,
        subtitle: Option<&str>,
        action: Option<ToastAction>,
        cx: &mut Context<Self>,
    ) {
        let id = self.toast.show(
            kind,
            crate::i18n::keys(&message.into()),
            subtitle.map(crate::i18n::keys),
            action,
        );
        // Actionable toasts (Undo, Restart to Update) stay until the user acts
        // or explicitly dismisses them.
        if action.is_none() {
            // Auto-dismiss on the foreground task so no work blocks the UI thread.
            // The timer only clears the toast it was armed for: replacing a toast
            // leaves a stale task that becomes a no-op when it fires.
            cx.spawn(async move |this, async_cx| loop {
                async_cx.background_executor().timer(TOAST_DURATION).await;
                let tick = this.update(async_cx, |this, cx| {
                    let tick = this.toast.tick(id);
                    if matches!(tick, Tick::Dismissed) {
                        this.drop_toast_after_fade(cx);
                        cx.notify();
                    }
                    tick
                });
                if !matches!(tick, Ok(Tick::Wait)) {
                    break;
                }
            })
            .detach();
        }
        cx.notify();
    }

    /// Toast centred over the grid column, 20px above the status bar, or
    /// stacked above the selection dock when that is showing.
    pub fn render_toast_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        // A dismissed toast fades out where it stood.
        let (toast, leaving) = match (self.toast.current(), self.toast.leaving()) {
            (Some(toast), _) => (toast, false),
            (None, Some(toast)) => (toast, true),
            (None, None) => return Empty.into_any_element(),
        };
        let kind = toast.kind;
        let id = toast.id;
        let colour = kind.colour();
        let message = toast.message.clone();
        let subtitle = toast.subtitle.clone();
        let action = toast.action.map(|action| {
            let (label, tip) = action.labels();
            let label = SharedString::from(label);
            div()
                .id("toast-action")
                .debug_selector(|| "toast-action".to_string())
                .flex_none()
                .text_size(theme::TEXT_SMALL)
                .font_weight(FontWeight::MEDIUM)
                .text_color(colour)
                .cursor_pointer()
                .hover(|style| style.opacity(0.8))
                .tooltip(theme::tooltip_label(tip))
                .role(Role::Button)
                .aria_label(tip)
                .children(text_marker("toast-action", &label))
                .child(label)
                .on_click(
                    cx.listener(move |this, _event: &ClickEvent, _window, cx| match action {
                        ToastAction::Undo => this.undo_from_toast(cx),
                        ToastAction::RestartToUpdate => this.restart_to_update(cx),
                    }),
                )
        });

        let toast = div()
            .id("toast")
            .debug_selector(|| "toast".to_string())
            .role(Role::Status)
            .aria_label(message.clone())
            .w(px(480.0))
            .max_w_full()
            .min_h(px(48.0))
            .py(px(10.0))
            .relative()
            .overflow_hidden()
            .occlude()
            .on_hover(cx.listener(|this, hovered: &bool, _w, _cx| {
                this.toast.set_hovered(*hovered);
            }))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .px(px(14.0))
            .bg(theme::hud_surface())
            .border_1()
            .border_color(theme::line_rim())
            .rounded(theme::RADIUS_XL)
            .shadow(vec![BoxShadow::new(
                px(0.0),
                px(8.0),
                theme::photo_shadow_color().into(),
            )
            .blur_radius(px(20.0))])
            .child(
                div()
                    .debug_selector(|| "toast-accent".to_string())
                    // The left border of a card-sized quad, inside the 10 px
                    // card corner (1 px border): it follows the corner curve,
                    // where a 3 px wide quad clamps its radius to 1.5 px.
                    .absolute()
                    .inset_0()
                    .rounded(theme::RADIUS_LG)
                    .border_l(px(3.0))
                    .border_color(colour),
            )
            .child(
                div()
                    .debug_selector(move || format!("toast-icon-{}", kind.name()))
                    .flex_none()
                    .child(render_icon(kind.icon(), theme::ICON_MD, colour)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .id("toast-message")
                            .debug_selector(|| "toast-message".to_string())
                            .text_size(theme::TEXT_SMALL)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::t1())
                            .truncate()
                            .child(message),
                    )
                    .children(subtitle.map(|subtitle| {
                        div()
                            .debug_selector(|| "toast-subtitle".to_string())
                            .text_size(theme::TEXT_CAPTION)
                            .text_color(theme::t3())
                            .truncate()
                            .child(subtitle)
                    })),
            )
            .children(action)
            .child(
                div()
                    .id("toast-dismiss")
                    .debug_selector(|| "toast-dismiss".to_string())
                    .size(px(20.0))
                    .flex_none()
                    .rounded(theme::RADIUS_MD)
                    .hover(|s| s.bg(theme::bg_3()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(theme::tooltip_label("Dismiss"))
                    .role(Role::Button)
                    .aria_label("Dismiss")
                    .child(render_icon(Icon::X, theme::ICON_XS, theme::t3()))
                    .on_click(cx.listener(|this, _event: &ClickEvent, _window, cx| {
                        this.dismiss_toast(cx);
                    })),
            );
        // The toast is the top layer: above the zoom pill when it shows,
        // else above the dock, else above the Review Duplicates footer (its
        // height from the last layout: it wraps taller when narrow), else
        // at the dock's own offset.
        use crate::app::render::overlays::{ABOVE_DOCK, DOCK_BOTTOM, STACK_GAP};
        // Over settings the grid's pill, dock and rail are hidden.
        let over_grid = !self.preferences_open;
        let bottom = match self.zoom_pill_bottom().filter(|_| over_grid) {
            Some(pill) => pill + crate::views::zoom_pill::PILL_HEIGHT + STACK_GAP,
            None if over_grid && self.selection_dock_shown() => ABOVE_DOCK,
            None if over_grid && self.duplicates_review_shown() && self.duplicates_to_review() => {
                (self.stacks.review.footer_height.get() + STACK_GAP).max(DOCK_BOTTOM)
            }
            None => DOCK_BOTTOM,
        };
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(bottom))
            .when(over_grid && self.timeline_rail_shown(), |d| {
                d.pr(px(crate::views::grid::YEAR_RAIL_WIDTH))
            })
            .flex()
            .justify_center()
            // A replacing toast keeps this element, so it swaps text in place.
            .map(|d| {
                if leaving {
                    d.child(crate::motion::fade_out(
                        toast,
                        ElementId::NamedInteger("toast-out".into(), id),
                    ))
                } else {
                    d.child(crate::motion::rise_in(
                        toast,
                        "toast-in",
                        crate::motion::TOAST_IN,
                    ))
                }
            })
            .into_any_element()
    }
}

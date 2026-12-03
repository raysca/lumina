# Known issues

Open bugs, work that still runs on the UI thread or has not been measured,
flaky tests and tooling gaps. Remove an entry when it is fixed; add one when
you find something you are not fixing now. Planned features live in
[ROADMAP.md](ROADMAP.md).

## Bugs

### Organizing

- While Merge All runs, undo, redo and opening a library are refused in
  every view, not only in Duplicates (a toast explains why).

### Accessibility

- The toast's action button is **not keyboard-reachable**: it is a `div` with
  `.role(Role::Button)` and an `aria_label`, but no `.focusable(true)`, and
  GPUI's focusability is an explicit opt-in. The *Undo* and *Restart to
  Update* actions are therefore mouse-only. New controls must not copy that:
  put them in a keyboard-reachable place (a Settings row, a command palette
  row) rather than in the toast. Needs `.focusable(true)` plus a key handler
  on the toast action.
- Writing `AXSelectedText` (replace the selection) through the macOS
  Accessibility API does not reach Lumina's text fields: accesskit_macos
  0.26.3 implements no `setAccessibilitySelectedText:` (its `node.rs` only has
  `setAccessibilityValue:` -> `SetValue` and `setAccessibilitySelectedTextRange:`
  -> `SetTextSelection`), so `Action::ReplaceSelectedText` never reaches
  gpui-pre's `handle_a11y_action`. Needs that setter upstream in AccessKit.
  Writing `AXValue` (the whole text) does work: GPUI Kit's input handles
  `SetValue` (`gpui-base` `handle_accessibility_set_value`). Not checked with a
  real assistive client.

### Testing

Two tests measure the wall clock instead of a condition, so they fail when
the machine is busy — a concurrent `cargo test --workspace` elsewhere on the
tree starves them (the same run took 1494 s against 322 s uncontended).
Both pass in isolation.

- `tests::ui_thread.rs` `switching_library_never_waits_for_the_old_engine`
  asserts `started.elapsed() < HOLD` (5 s). A generous debug budget, or a
  condition rather than a clock, would make it stable under load.
- `tests::motion.rs` `closed_overlays_and_toasts_fade_out_and_take_no_clicks`
  asserts that a dismissed toast is still fading out. A dismissed toast
  stays in the tree only while `at.elapsed() < EXIT`
  (`views/toast.rs`, `leaving()`), which is checked when the tree renders:
  if the render after the dismissal takes longer than the exit animation,
  the toast is already gone and the assertion fails. It wants the
  animation's own state, not the clock.

### Updates

- A staging folder left in `/Applications` by an interrupted update is only
  cleaned up at the next staging attempt, and `remove_stale` runs on macOS
  only.
- GitHub's unauthenticated API allows 60 requests an hour per IP. A shared IP
  can be rate-limited (403), which the updater reports as a connection
  failure.

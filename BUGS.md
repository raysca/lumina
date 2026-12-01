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

- `tests::ui_thread::switching_library_never_waits_for_the_old_engine` is a
  wall-clock assertion (`started.elapsed() < HOLD`, 5 s) and fails when the
  machine is busy: a concurrent `cargo test --workspace` elsewhere on the
  tree starves it, and the same run took 1494 s against 322 s
  uncontended. It passes in isolation. The budget wants to be more generous
  in debug builds, or the assertion wants a condition rather than a clock.

### Updates

- `tests/ui_thread.rs` `switching_library_never_waits_for_the_old_engine` is
  a wall-clock assertion (`HOLD = 5 s`) and fails when the machine is busy:
  it was seen failing under three concurrent `cargo test --workspace` runs
  and passing in isolation. The budget is the issue, not the code it
  measures; a generous debug budget would make it stable under load.
- The update installer deletes the previous app bundle immediately after the
  swap, while the process is still running from it. macOS keeps the mapped
  image alive, but the bundle's files are gone, so anything read lazily
  afterwards fails — `About › MIT License` and `About › Acknowledgements`
  open `Contents/Resources/LICENSE` and `THIRD_PARTY_NOTICES.md`. Keeping the
  previous bundle until the next launch would close the window and leave a
  manual rollback, at the cost of ~80 MB in `/Applications` in the meantime
  and a startup sweep that must never remove the copy a failed rollback left
  behind. Not changed here: it is a behaviour decision, not a bug fix. See
  `docs/updates-plan.md` §4.7.
- The update download holds a shared executor worker for its whole length (up
  to 30 minutes), which can starve thumbnail work. Flagged in a `ponytail:`
  comment in `app/updates.rs`; the fix is a dedicated thread.
- A staging folder left in `/Applications` by an interrupted update is only
  cleaned up at the next staging attempt, and `remove_stale` runs on macOS
  only.
- GitHub's unauthenticated API allows 60 requests an hour per IP. A shared IP
  can be rate-limited (403), which the updater reports as a connection
  failure.

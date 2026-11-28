# Plan: video bookmarks

## Approach

Bookmarks are a small side table in the catalog, built like `media_rights`
(`catalog/rights.rs`): one module that owns the table, a handful of CRUD
methods on `Catalog`, and thin `LuminaEngine` wrappers. The UI loads a
video's bookmarks once when the video opens, keeps them on the video session
next to `tracks.chapters`, and re-reads them after every write. Nothing is
queried per frame.

Every UI write follows the existing write paths:

1. Call the engine.
2. On `Err`, show the error banner, log it, and re-read the list. This
   covers R1's "revert": the list on screen is always the catalog's list.
3. On `Ok`, push an `UndoAction`, update the list, and `cx.notify()`.

Undo and redo call the same engine methods.

Rendering reuses the patterns already in the viewer:
- The markers copy the chapter ticks in `views/viewer/transport.rs`.
- The popover copies the speed and audio menus in `transport_controls.rs`:
  a `*_menu_open` flag, an occluding card, a dismiss backdrop, and
  `hud_must_stay`.
- The rename field is a new `TextTarget` variant, so the text-input system
  already absorbs keys while it has focus.
- The time labels use `format_clock`.

`[`/`]` and Shift+`[`/`]` are handled in `keymap/viewer.rs` (R5, R10): a
playable video's bookmark branch is checked before the item-navigation
branch.

Data safety beyond the spec: `Catalog::fold_into` (a missing file found again
under a new path, `engine/duplicates.rs:164`, `files.rs:119`) deletes the old
row. The `ON DELETE CASCADE` would then drop its bookmarks, so a user who
renames or moves a video would silently lose them. `fold_in_tx` copies the
folded row's bookmarks onto the keeper first (`INSERT OR IGNORE`). Duplicate
merge stays out of scope: merged copies are only trashed, so their bookmarks
survive, and `merge_undo` needs no change.

Rough order (each step builds and tests on its own):

1. Core: schema, CRUD, fold, engine API.
2. UI state, actions and undo.
3. Markers and popover.
4. Keys, palette, shortcut sheet and i18n.

## Files and components

**lumina-core**

| File | Change |
|---|---|
| `src/catalog/schema.rs` | Add `CREATE TABLE IF NOT EXISTS video_bookmarks` and its index next to `media_rights`, idempotent. |
| `src/catalog/mod.rs` | `SCHEMA_VERSION` 27 → 28; `mod bookmarks;`; re-export `Bookmark`. |
| `src/catalog/bookmarks.rs` (new) | `Bookmark` type, CRUD on `Catalog`, name cleaning, and unit tests (CRUD, duplicate, cascade, Trash retention, migration, fold). |
| `src/catalog/files.rs` | `fold_in_tx`: copy `other`'s bookmarks onto `keep` before `other` is deleted. |
| `src/lib.rs` | `LuminaEngine` wrappers; re-export `Bookmark`. |

**lumina-ui-gpui**

| File | Change |
|---|---|
| `src/app/video_bookmarks.rs` (new) | `VideoBookmarks` session state (list, `menu_open`, `focused`, `renaming`). Actions: `add_bookmark_at_playhead`, `seek_to_bookmark`, `jump_bookmark(forward)`, `begin/commit/cancel_bookmark_rename`, `delete_bookmark`, `reload_bookmarks`. Pure helpers: `bookmark_target(positions, playhead, forward)` and `bookmark_label`. |
| `src/app/state.rs` | `pub bookmarks: VideoBookmarks` on the video state. |
| `src/app/video_load.rs` | Reset bookmarks in `load_video_player`. Load them in `finish_video_load` through the engine's read pool, on the UI thread after the load lands: a single indexed read, the same as the other metadata maps. |
| `src/app/undo.rs` | `UndoAction::Bookmark { id: MediaId, before: Option<Bookmark>, after: Option<Bookmark> }`, which covers add, rename and delete. Add it to the `ids`/label/apply matches; apply refreshes the list when `id` is the open video. |
| `src/app/text_input.rs` | `TextTarget::BookmarkRename`: single line, label "Bookmark name", limit 200 characters, commit and cancel hooks. |
| `src/app/viewer_actions.rs` | `hud_must_stay` also checks `video.bookmarks.menu_open`. |
| `src/app/keymap/viewer.rs` | Popover keys first (Up/Down/Enter/Delete/Backspace/Escape, absorbed). Then B; `[`/`]` → bookmarks on a playable, non-PiP video; Shift+`[`/`]` (also key `{`/`}`) → item navigation; otherwise `[`/`]` → item navigation as today. Escape closes the bookmarks popover like the speed and audio menus. |
| `src/app/video_tracks.rs` / `video_actions.rs` | Opening one menu closes the others (speed, audio, bookmarks). |
| `src/app/command_palette/{ids,rows,exec}.rs` | `AddBookmark`, `ShowBookmarks`, `PreviousBookmark`, `NextBookmark` (shown with the loop commands while a playable video is open); `PreviousItem`, `NextItem` (while the viewer is open). |
| `src/app/render/shortcuts.rs` | Rows: B; `[` / `]` previous/next bookmark (videos); Shift+`[` / Shift+`]` previous/next item (videos); existing `[`/`]` item row reworded to "photos". |
| `src/views/viewer/bookmarks.rs` (new) | `render_markers(..)` (absolute ticks plus tooltip and click) and `render_popover(..)` (rows, empty state, rename field, row actions). This is a new file because `transport_controls.rs` is already large (§5.1). |
| `src/views/viewer/transport.rs` | Draw the markers beside the chapter ticks. |
| `src/views/viewer/transport_controls.rs` | Add the Add Bookmark and Bookmarks icon buttons, and mount the popover. |
| `src/i18n/en_us.rs` | All strings: button labels and tooltips, "Bookmark {time}", toast, empty state, palette labels, rename label. |
| `src/tests/video_bookmarks.rs` (new) | UI automation (see Test strategy). |
| Icons | Reuse an existing icon if `Icon` has a bookmark or flag-like glyph; otherwise add one SVG under `resources/icons` in the existing style. |

**Docs:** add the shortcut rows in the app (above). Update
`docs/accessibility.md` only if it lists viewer controls. Add a release-notes
line.

## Data and API changes

Schema v28:

```sql
CREATE TABLE IF NOT EXISTS video_bookmarks (
    id INTEGER PRIMARY KEY,
    media_id INTEGER NOT NULL REFERENCES media_items(id) ON DELETE CASCADE,
    position_ms INTEGER NOT NULL CHECK (position_ms >= 0),
    name TEXT,
    created_epoch_ms INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_video_bookmarks_media_pos
    ON video_bookmarks(media_id, position_ms);
```

- The unique index serves both the per-video read (`WHERE media_id = ?
  ORDER BY position_ms`, an index seek, no sort) and the duplicate rule
  (R2).
- No FTS change, no triggers, no `media_items` columns. Nothing changes the
  media SELECT list or `map_query_rows`.
- A table-only migration needs no `current < 28` block: `CREATE … IF NOT
  EXISTS` runs on every open, and the version stamp at the end of `migrate`
  bumps `user_version`.

Core type and API:

```rust
/// A user bookmark on a video. `name` None shows as "Bookmark m:ss".
pub struct Bookmark { pub id: i64, pub media_id: MediaId,
                      pub position_ms: i64, pub name: Option<String>,
                      pub created_epoch_ms: i64 }

impl Catalog {
    pub fn bookmarks_for(&self, id: MediaId) -> Result<Vec<Bookmark>>;        // read pool, ascending
    /// Ok(None) when one already sits at that millisecond (INSERT OR IGNORE).
    pub fn add_bookmark(&self, id: MediaId, position_ms: i64) -> Result<Option<Bookmark>>;
    pub fn rename_bookmark(&self, bookmark_id: i64, name: Option<&str>) -> Result<()>;
    pub fn delete_bookmark(&self, bookmark_id: i64) -> Result<()>;
    /// Undo of a delete: re-inserts the exact row, id and created time included.
    pub fn restore_bookmark(&self, bookmark: &Bookmark) -> Result<()>;
}
```

- `LuminaEngine` gets one-line wrappers for each method.
- Names are cleaned with `crate::text::clean_text(name, 200)`, and a blank
  name becomes `None`. If `MAX_NAME_CHARS` is 200 it is used; otherwise a
  local `MAX_BOOKMARK_NAME_CHARS = 200`.
- An undo of an add deletes the row by id. A redo calls `restore_bookmark`
  with the same row, so the ids stay stable for later entries on the undo
  stack.
- Seeks convert milliseconds to seconds, clamped to `[0, duration]` (R3).

## Risks

- **Silent loss on a file move.** `fold_into` would cascade-delete the
  bookmarks unless they are copied first (handled above, with a regression
  test). Duplicate merge is out of scope and safe because merged copies are
  only trashed.
- **Delete/Backspace trashing the video (R7).** The viewer key handler must
  consume these keys while the popover has a focused row, before any
  global trash shortcut. Check the dispatch order in `keymap/mod.rs` (the
  viewer handler is reached at line ~425) and anything that runs earlier.
  A dedicated test asserts the item is not trashed.
- **`[`/`]` meaning changes.** Existing UI tests that press `[`/`]` on a
  playable video must move to Shift+`[`/`]`. Grep `src/tests/` for those
  keystrokes when implementing. The `[` handling at `viewer.rs:101` runs
  before `is_video` is computed and has to be reordered.
- **Shift+`[` key reporting.** GPUI may deliver it as `{` or as `[` with
  `shift`. Match both, and test both forms with synthetic keystrokes.
- **Undo after the viewer closes.** `apply` must write the catalog even
  when the video is not open, and refresh only when it is.
- **Undo after a cascade delete.** If the video was permanently deleted,
  `restore_bookmark` fails the foreign key. Surface the error in the banner;
  never panic.
- **Popover vs HUD idle.** Without the `hud_must_stay` hook, the fullscreen
  HUD hides under an open popover.
- **Toast spam.** Holding B fires repeated adds at the same playhead. The
  unique index makes these no-ops. Show no toast when nothing was added.
- **Performance.** One indexed read per video open and a few writes per
  user action, with no hot paths and no ORDER BY change on media queries.
  No bench is needed. Mention this in the PR.

## Test strategy

**Core unit tests** (`catalog/bookmarks.rs`), modelled on `rights.rs`:
- Add, list (ascending), rename (trim, blank → NULL, 200-character cap)
  and delete.
- Adding at the same millisecond returns `None` and leaves one row.
- Adding for an unknown media id fails (foreign key), and no partial row is
  left.
- Cascade on `permanently_delete_items`; rows kept through
  `set_trashed(true)` and back.
- Migration: drop the table and set `user_version = 27`, reopen twice, and
  assert `SCHEMA_VERSION` and a working round trip (temp dir, cleaned up).
- `restore_bookmark` brings back the same id, name and created time.
- `fold_into` keeps the folded row's bookmarks on the keeper. This
  regression test fails without the `fold_in_tx` change.
- The query plan for `bookmarks_for` uses `idx_video_bookmarks_media_pos`
  (`EXPLAIN QUERY PLAN` assert, as other catalog tests do).

**Pure helper tests** (`app/video_bookmarks.rs`, `#[core::prelude::v1::test]`):
- `bookmark_target`: next strictly after the playhead; previous skips any
  bookmark less than 1 s behind; nothing in either direction → `None`.
- `bookmark_label`: name + time, the unnamed form, and h:mm:ss for long
  clips.

**UI automation** (`src/tests/video_bookmarks.rs`; drives the real tree and
asserts both the UI and the catalog rows):
- B adds a bookmark at the playhead. A marker and a toast appear, and the
  catalog has the row. B again at the same time adds nothing.
- The Add Bookmark button and the palette command do the same. Neither is
  offered for an unplayable video or in PiP.
- Clicking a marker seeks (at rendered bounds via `VisualTestContext`).
- The popover opens from the button and from the palette:
  - Rows are in time order; the empty state names B.
  - Up/Down move focus without changing the volume; Enter seeks.
  - Escape closes the popover but not the viewer; a backdrop click closes
    it.
- Rename: Enter saves the trimmed text. Escape discards. While the field
  has focus, typing `k`, `j`, `[` or Space does not touch playback or the
  selection.
- Delete/Backspace on a focused row removes only that bookmark, and the
  video is not trashed (`is_trashed` false in the catalog).
- `]`/`[` jump between bookmarks. With no bookmark in the requested
  direction the playhead and the selection do not change. ⌥←/⌥→ still jump
  between chapters.
- R10: `[`/`]` move items on a photo. Shift+`[`/`]` (both key forms) move
  items on a playable video. The Previous/Next Item palette commands work.
- Undo/redo: add → ⌘Z removes it → ⇧⌘Z restores it. Delete → ⌘Z restores
  the same name and time. Rename → ⌘Z restores the old name. Undo after
  closing the viewer still updates the catalog.
- Write failure: make the write fail (for example, permanently delete the
  item underneath and then restore by undo). The error banner shows, and
  the list matches the catalog.
- The markers and popover render in the immersive fullscreen HUD, and the
  HUD stays visible while the popover is open.

**Gates:**
- `cargo fmt --all -- --check`.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`.
- `cargo test --workspace`.
- `make ui-smoke`, because the transport layout changes.
- `make ui-e2e` if permissions allow; otherwise report it as SKIP with the
  reason.
- No bench: no media query or hot path changes. Say so in the PR.

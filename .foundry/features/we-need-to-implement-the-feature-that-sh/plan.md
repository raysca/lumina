# Plan: video bookmarks in the info panel

## Approach

The work is UI-only, with no core or schema change. Five moves:

1. **One accessor for "the selected video's bookmarks".** It returns
   `video.bookmarks.list` when the selected item is the one loaded in the
   player and the player knows its duration. That is the same rule that
   `summary_video::video_panel` uses for chapters. Until the load completes,
   `video_load.rs:151` has not reloaded that list yet, so the accessor must
   not trust it. In every other case it returns a small per-selection cache
   (`PanelBookmarks`) that is read off the UI thread.
2. **The per-selection cache is a copy of the `InfoDetails` pattern**
   (`app/info_details.rs`). It is keyed by id and path, a placeholder is set
   before the read, and it waits `INFO_DETAILS_SETTLE` so arrow-scrubbing the
   grid reads only the item it stops on. The read runs on the background
   executor through `engine.bookmarks_for(id)` (the read pool, indexed on
   `media_id`). A reply for an item that is no longer shown is dropped. A
   read failure logs and leaves the list empty, which hides the section.
   `InspectorView::render` asks for it with `cx.defer`, the same way it asks
   for `info_details`.
3. **Make the existing actions work on any video, not only the open one.**
   - The rename, delete and refresh actions in `app/video_bookmarks.rs` take
     the media id and find the bookmark through the accessor. Today they
     assume `video.item` (`bookmark_media()`).
   - One helper, `refresh_bookmarks_of(media)`, replaces the bare
     `reload_bookmarks()` calls that follow writes and undo. It reloads the
     player list when `video.item` is that media, and re-reads the panel
     cache when the cache is for that media. That keeps the panel, the
     popover and the markers in step (R6, R7).
   - The re-read after a write is synchronous, as `reload_bookmarks` already
     is (one indexed read right after a write). It is marked with a
     `ponytail:` comment.
4. **One rename state, shared by both surfaces.** Today
   `VideoBookmarks.renaming: Option<i64>` becomes
   `Option<BookmarkRename { media, bookmark, in_panel }>`.
   - The existing modal key layer (`keymap/modals/mod.rs:231`, step 4c)
     already absorbs every key while a bookmark rename is active. It runs in
     both the grid and the viewer, so R4's key absorption needs no new
     keymap code.
   - Only one rename can exist at a time, so starting one in the panel or
     the popover replaces the other.
   - The popover draws its field only when `!in_panel`. The panel draws its
     field only when `in_panel` and `media` is the shown item.
5. **Jumping.**
   - **Loaded video:** call `seek_to_bookmark`, which already clamps to the
     duration.
   - **Not loaded:** call `open_viewer(item)`, then
     `seek_video_to_time(secs)`. While the player has no file yet, that
     stores `pending_load_seek`, and `pending_load_target` clamps it to the
     duration and takes precedence over the resume position. With PiP open,
     `open_viewer` plays the item in PiP, and the same queued seek applies.
6. **Rendering.** The section goes into the existing `VideoPanel`, so
   `render_summary_body` does not get a 13th argument.
   - `video_panel` fills `bookmarks` in both of its branches (loaded and
     not loaded). Chapters stay loaded-only.
   - `render_video_sections` pushes the Bookmarks section between Chapters
     and Playback.
   - Rows copy `chapter_row`: 44 px high, a 50×28 frame from
     `scrub_preview_at` or a neutral box, the label and time, then Rename
     and Delete.
   - The highlight comes from a new pure function, `current_bookmark`,
     beside `bookmark_target`.

## Files and components

| File | Change |
|---|---|
| `crates/lumina-ui-gpui/src/app/panel_bookmarks.rs` (new) | `PanelBookmarks { id, path, list }` with `is_for(item)`; `ensure_panel_bookmarks_settled` (the async read, modelled on `request_info_details`); `panel_bookmarks_for(&self, item) -> Option<&[Bookmark]>` (the accessor); `jump_to_panel_bookmark(item, bookmark_id)`. |
| `crates/lumina-ui-gpui/src/app/video_bookmarks.rs` | `BookmarkRename` struct; `begin/commit/cancel_bookmark_rename` and `delete_bookmark` take the media id (and `in_panel` for begin); `refresh_bookmarks_of(media)`; `bookmark_write` re-reads through it on failure; pure `current_bookmark(positions_ms, playhead_ms) -> Option<usize>` with unit tests. Remove the stale `#![allow(dead_code)]` (the keys landed). |
| `crates/lumina-ui-gpui/src/app/mod.rs` / `app/state.rs` | `mod panel_bookmarks`; a `panel_bookmarks: Option<PanelBookmarks>` field next to `info_details`. |
| `crates/lumina-ui-gpui/src/app/undo.rs` (~line 614) | Replace the open-video-only reload with `refresh_bookmarks_of(*id)`. |
| `crates/lumina-ui-gpui/src/app/text_input.rs` | `renaming.is_some()` and the buffer and cap mapping follow the new struct (same `TextTarget::BookmarkRename`). |
| `crates/lumina-ui-gpui/src/app/keymap/modals/mod.rs` | Step 4c: calls follow the new signatures. Update the comment to say "popover or info panel". No new key handling. |
| `crates/lumina-ui-gpui/src/views/viewer/bookmarks.rs` | Pass the media id to the actions; draw the rename field only for a popover rename. |
| `crates/lumina-ui-gpui/src/views/inspector/mod.rs` | Defer `ensure_panel_bookmarks_settled` when the single selected item is a video and the cache is not for it. |
| `crates/lumina-ui-gpui/src/views/inspector/summary_video.rs` | `VideoPanel` gains `bookmarks: Vec<BookmarkRow>`, `bookmarks_editable` (false in the Trash), and the rename editor; `video_panel` fills them in both branches; `render_video_sections` inserts the section. |
| `crates/lumina-ui-gpui/src/views/inspector/summary_bookmarks.rs` (new) | `BookmarkRow` and the section and row rendering (selectors, roles, labels, tooltips), with clicks through `WeakEntity` as `chapter_row` does. |
| `crates/lumina-ui-gpui/src/views/inspector/summary.rs` | Pass `is_trash` into `video_panel`'s caller if needed (`InspectorView::render` already knows `this.selection == Trash`); otherwise untouched. |
| `crates/lumina-ui-gpui/src/i18n/en_us.rs` | `inspector.bookmarks` = "Bookmarks". |
| `crates/lumina-ui-gpui/src/tests/inspector_bookmarks.rs` (new) + `tests/mod.rs` | UI tests (see Test strategy). |
| `docs/features.md`, `docs/accessibility.md` | One line each on the info panel bookmarks list (view, jump, rename, delete; keyboard path via the popover). |

## Data and API changes

- **No catalog, schema, migration or FTS change.** Uses the existing
  `LuminaEngine::{bookmarks_for, rename_bookmark, delete_bookmark,
  restore_bookmark}` and `UndoAction::Bookmark { id, before, after }`.
- **New UI state:**
  - `PanelBookmarks { id: MediaId, path: PathBuf, list: Vec<Bookmark> }`,
    held as `Option` on `LuminaApp`.
  - `BookmarkRename { media: MediaId, bookmark: i64, in_panel: bool }`
    replaces `VideoBookmarks.renaming: Option<i64>`. `rename_buffer`
    stays where it is.
- **Changed crate-internal signatures** (all `pub(crate)` in practice):
  - `begin_bookmark_rename(media, bookmark_id, in_panel, cx)`
  - `commit_bookmark_rename(cx)` (unchanged; it reads the media from the
    state)
  - `delete_bookmark(media, bookmark_id, cx)`
  - new: `refresh_bookmarks_of(media)`, `jump_to_panel_bookmark`,
    `panel_bookmarks_for`, `current_bookmark`

  Existing callers and tests in `tests/video_bookmarks.rs` and
  `tests/video_bookmark_keys.rs` are updated to match.
- **Selectors (new automation contract):**
  - the section: `inspector-bookmarks`
  - rows: `inspector-bookmark-{n}`
  - actions: `inspector-bookmark-rename-btn-{n}` and
    `inspector-bookmark-delete-{n}`
  - the rename field: `inspector-bookmark-rename-{n}`
  - the highlight mark: `inspector-bookmark-current`

  `{n}` is 1-based, in time order.

## Risks

- **Stale list during a video load.** `video.bookmarks.list` is reloaded
  only when the load finishes. The accessor must use it only when
  `video.item` matches and `video.duration > 0`, and otherwise use the
  cache. If this is wrong, the previous video's bookmarks show under the new
  one (R1). A test opens video B right after video A and asserts B's rows.
- **Stale async reply.** Key by id and path, and check that the
  placeholder still matches before writing, as `request_info_details` does.
  Media ids restart per catalog, so the path in the key covers a library
  switch.
- **Rename state outliving its item.** If the selection changes or the
  viewer closes while a panel rename is open, commit must still write to
  the stored `media` (or the rename must be cancelled on selection change).
  Choose cancel on selection change, the way the popover's
  `close_bookmarks_menu` drops its rename, so nothing is written to an item
  that is no longer shown.
- **Drawer click-through.** Use `on_click` on rows and actions so the
  existing overlay isolation guarantee holds. A test asserts the selection
  is unchanged.
- **Delete next to the Trash key.** The row's Delete action is a click.
  The Delete/Backspace keys while the rename field is open are absorbed by
  step 4c. A test proves the video is not trashed in either case.
- **`open_viewer` then seek.** This relies on `sync_viewer_player` setting
  `video.item` synchronously, so that `seek_video_to_time` takes the
  `pending_load_seek` branch. Verify this in the test. If it is async, set
  `video.pending_load_seek` directly after `open_viewer` instead.
- **Performance.** One read per resting selection, and nothing per frame.
  `current_bookmark` and `scrub_preview_at` are in-memory per render, the
  same cost as chapters. No hot SQL path changes, so no bench is needed.
- **File size.** `video_bookmarks.rs` is about 370 lines today, so the new
  cache and jump code goes in `panel_bookmarks.rs`, and the rows go in
  `summary_bookmarks.rs`, keeping every file under about 500 lines.

## Test strategy

**Unit tests** (`app/video_bookmarks.rs`, `#[core::prelude::v1::test]`):

- `current_bookmark`: before the first bookmark it returns `None`; exactly
  on a bookmark it returns that bookmark; between two it returns the
  earlier one; past the last it returns the last; an empty list returns
  `None`.

**In-process UI tests** (`tests/inspector_bookmarks.rs`). Reuse
`seed_library`, `app_with_library`, `render_ui`, `click` and the
bookmark seeding in `tests/video_bookmarks.rs`, and write rows through the
engine so the catalog is the truth.

1. **Grid selection, not loaded (R1):** select a video with 3 bookmarks
   with the inspector docked, and let the read land (run until parked).
   - The section and rows 1–3 render in time order with the right labels.
   - No `inspector-bookmark-current` mark shows.
   - A video with no bookmarks shows no section, and neither does a photo
     or a multi-selection.
2. **No stale list (R1):** select video A, then B before A's settle
   delay ends; only B's rows show. Then open A in the player and
   immediately select B; B's rows show, not A's.
3. **Jump when not loaded (R2):** click row 2 from the grid. The viewer
   opens on that item, the pending or landed seek equals the bookmark's
   position (not the resume position recorded in the config), and a
   bookmark past the duration lands at the duration.
4. **Jump when loaded, in the drawer (R2):** open the viewer and the info
   drawer, then click a row. `video.playback_time` equals the position,
   and the selected item id is unchanged.
5. **Highlight (R3):** with the video loaded, set `playback_time` before,
   on, and between bookmarks. The current mark sits on the expected row,
   and none shows before the first bookmark.
6. **Rename (R4):**
   - Click `inspector-bookmark-rename-btn-1`; the field shows prefilled.
   - Type and press Enter; the catalog row holds the trimmed name.
   - A blank name clears it. A 250-character input is stored as 200.
   - Escape keeps the old name, and the viewer and panel stay open.
   - While the field is open, `Delete`, arrows, Space, `B`, `]` and `1`
     change nothing: the selection, rating, playhead, trash state and
     bookmark count are unchanged.
   - Starting a popover rename closes the panel rename.
7. **Delete (R5):** click `inspector-bookmark-delete-1`. The catalog
   row is gone, the panel shows 2 rows, the popover and markers show 2
   when loaded, and the video is not in the Trash.
8. **Undo and sync (R6):**
   - With the video not loaded, delete from the panel and press Cmd+Z;
     the row is back with its original position, name and creation time,
     and the panel shows it.
   - Press Cmd+Shift+Z; it is gone again.
   - With the video loaded, press B; the panel gains the row.
9. **Errors (R7):** set the `BOOKMARK_WRITE_FAILS` thread-local and rename
   from the panel. The error banner shows, and the panel still shows the
   catalog's name.
10. **Trash (R8):** select a trashed video with bookmarks. Rows render
    without the rename and delete selectors.
11. **Accessibility (R9):** rows and actions expose their ids and labels
    (assert through the existing selector and bounds helpers).

**Gates:** `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets --all-features -- -D warnings`,
`cargo test --workspace`. Run `make ui-smoke` because the inspector layout
changes. If `make ui-e2e` skips, report the skip and the reason. Do not
run `make bench`, because no SQL or hot path changes.

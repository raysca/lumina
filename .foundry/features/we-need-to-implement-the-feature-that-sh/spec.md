# Video bookmarks in the info panel

## Goal

Show a video's bookmarks in the info panel (the single-item inspector
summary: the docked or floating inspector, and the viewer's info drawer),
next to the existing Chapters section. Clicking a bookmark plays the video
from that moment: it seeks if the video is already open in the player, and
otherwise opens the viewer on it there. Bookmarks can also be renamed and
deleted from the panel, and the bookmark just passed while playing is
highlighted.

The bookmarks feature already exists: the catalog table, scrub-bar markers,
the viewer popover, B / `[` / `]`, and undo. This feature reuses its catalog
API, labels, seek and undo, and does not change the schema.

## User stories

- As a user browsing the grid with the inspector open, I see which bookmarks
  a selected video has, and I click one to open the video at that moment.
- As a user watching a video with the info drawer open, I click a bookmark
  and the video jumps there, and I can see which bookmark I just passed.
- As a user tidying bookmarks, I rename or delete one straight from the info
  panel without opening the video or the popover, and Cmd+Z brings back a
  mistake.
- As a user who adds or changes bookmarks anywhere (B, the popover, undo), I
  see the info panel update straight away.

## Requirements

<!-- foundry:requirements (written by Foundry from the requirements it holds; edit them through Foundry) -->
### R1 Bookmarks section for the selected video

- While exactly one video with bookmarks is selected, the system shall show a Bookmarks section in the info panel directly after the Chapters section and before the Playback section, whether the video is open in the viewer or only selected in the grid.
- The system shall list one row per bookmark of that video in ascending time order.
- The system shall show each row's display label (its name, or 'Bookmark' followed by its time when it has no name), its time (m:ss, or h:mm:ss for clips an hour or longer), and the scrub preview frame nearest its position, with a neutral placeholder while no preview frame is available.
- While the selected video has no bookmarks, the system shall not show the Bookmarks section.
- While the selected item is a photo or more than one item is selected, the system shall not show the Bookmarks section.
- When the selected video is not loaded in the player, the system shall read its bookmarks from the catalog without blocking the UI thread.
- When the selection changes, the system shall never show the bookmarks of a previously selected video under the newly selected one.

### R2 Clicking a bookmark jumps to it

- While the selected video is loaded in the player, when the user clicks a bookmark row, the system shall seek the player to that bookmark's position.
- While the selected video is not loaded in the player, when the user clicks a bookmark row, the system shall open the viewer on that video and start it at the bookmark's position instead of its saved resume position.
- If the bookmark's position is past the video's duration, then the system shall seek to the end of the video.
- When the user clicks a bookmark row, the system shall not change the selected media item to a different item.

### R3 Highlight the bookmark just passed

- While the selected video is loaded in the player and the playhead is at or after its first bookmark, the system shall highlight the row of the last bookmark at or before the playhead.
- While the playhead is before the first bookmark, the system shall highlight no row.
- While the selected video is not loaded in the player, the system shall highlight no row.
- When the playhead moves past another bookmark by playback, seeking or scrubbing, the system shall move the highlight to that bookmark's row.

### R4 Rename a bookmark from the info panel

- When the user chooses Rename on a bookmark row in the info panel, the system shall show an inline text field in that row prefilled with the current name.
- When the user presses Enter in the rename field, the system shall save the trimmed name, and shall clear the name if the trimmed text is empty.
- If the entered name is longer than 200 characters, then the system shall truncate it to 200 characters before saving.
- When the user presses Escape in the rename field, the system shall discard the edit without closing the info panel or the viewer.
- While the rename field has focus, the system shall absorb grid and viewer shortcuts so typing cannot move the selection, control playback, rate, trash or otherwise change media.
- When the user starts a rename in the info panel, the system shall close any rename field open in the viewer's bookmarks popover, and the reverse.

### R5 Delete a bookmark from the info panel

- When the user chooses Delete on a bookmark row in the info panel, the system shall remove that bookmark from the catalog, the info panel, the bookmarks popover and the scrub bar.
- When the user deletes a bookmark from the info panel, the system shall not move the video to the Trash.

### R6 Undo and sync

- When the user renames or deletes a bookmark from the info panel, the system shall record one entry on the existing undo stack, whether or not the video is loaded in the player.
- When an undo or redo changes the bookmarks of the selected video, the system shall update the info panel list, whether or not the video is loaded in the player.
- When a bookmark of the selected video is added, renamed or deleted from the viewer, the system shall update the info panel list without reselecting the video.
- When a bookmark is renamed or deleted from the info panel while that video is loaded in the player, the system shall update the bookmarks popover and the scrub bar markers.

### R7 Errors are surfaced

- If a rename or delete from the info panel fails to write, then the system shall show the error in the error banner, log the failure, and show the list as the catalog holds it.
- If reading a selected video's bookmarks fails, then the system shall log the failure and not show the Bookmarks section.

### R8 Videos in the Trash

- While the selected video is in the Trash, the system shall show its Bookmarks section without the Rename and Delete actions.

### R9 Accessibility, copy and docs

- The system shall give the Bookmarks section the debug_selector inspector-bookmarks, each row inspector-bookmark-{n} (1-based in time order), and each row's Rename action, Delete action, rename field and highlight mark stable debug_selector names.
- The system shall give each bookmark row and row action an id, a button role and an accessibility label naming the bookmark.
- The system shall take every user-facing string in the Bookmarks section from the i18n catalog.
- The system shall describe viewing, jumping to, renaming and deleting bookmarks from the info panel in docs/features.md.
<!-- /foundry:requirements -->

## Out of scope

- Adding bookmarks from the info panel. Adding needs a playhead, so it stays
  in the viewer (B, the transport button, the command palette).
- Bookmarks in the tabbed Get Info window (`tabs/info.rs`), the batch
  inspector (several items selected), and the floating PiP window.
- Grid thumbnails or file-decoded frames for a video that is not loaded.
  Rows show frames only from the player's scrub strip.
- New keyboard shortcuts or command-palette entries for the panel rows. The
  keyboard path is described in Analysis.
- Any catalog, schema, FTS or core change.

## Decisions

The developer's Clarify answers:

- **when:** Also when the video is selected in the grid. Clicking a row opens
  the viewer and jumps to that time.
- **edit:** Also rename and delete from the info panel.
- **look:** The same style as the chapter rows: a small frame thumbnail, then
  the name and time.
- **current:** Highlight the last bookmark at or before the playhead.
- **empty:** Hide the Bookmarks section (the same as Chapters when there are
  none).

How these are applied, plus the defaults I chose:

- **Where the list comes from.** When the selected video is the one loaded
  in the player, the panel shows `video.bookmarks.list`, which every write
  and undo path already keeps fresh. For any other selected video, the panel
  reads that video's bookmarks from the catalog off the UI thread, once per
  selection, the way `InfoDetails` does (wait for the selection to rest,
  key by id and path, drop stale replies). The panel must not show one
  video's bookmarks under another (R1).
- **Placement.** A "Bookmarks" section directly after Chapters and before
  Playback, in the inspector summary. `summary_video.rs` is about 240
  lines, so the bookmark section goes in its own module
  (`views/inspector/summary_bookmarks.rs`) to stay under the 500-line limit.
- **Row look.** Like chapter rows: 44 px high, a 50×28 frame from
  `scrub_preview_at` (a neutral box while the strip is not built, which is
  always the case for a video that is not loaded), the label from
  `bookmark_label`, the time from `bookmark_time`, then small Rename and
  Delete actions. The highlighted row uses the chapter row's accent outline.
- **Highlight rule.** Only while the selected video is loaded in the
  player: the last bookmark whose position is at or before the playhead.
  None before the first bookmark, and none for a video that is not loaded.
- **Jump.** Loaded video: `seek_to_bookmark` (it already clamps to the
  duration). Not loaded: open the viewer on that item and queue the seek.
  `seek_video_to_time` already stores a `pending_load_seek` while the player
  loads, and `pending_load_target` clamps it to the duration and takes
  precedence over the saved resume position. Play or pause state follows
  what opening the viewer does today.
- **Rename and delete.** These reuse the catalog calls
  (`rename_bookmark`, `delete_bookmark`), `clean_text` with the 200-character
  cap, and `UndoAction::Bookmark`, so they work on a video that is not
  loaded. Only one rename field is open at a time across the panel and the
  popover. Starting a rename in one place closes a rename open in the other.
- **Trash.** For a video in the Trash, the section is shown and rows jump,
  but Rename and Delete are hidden. That matches the Trash being a holding
  area, and the bookmarks feature keeps bookmarks unchanged there.
- **Selectors.** Section `inspector-bookmarks`; rows `inspector-bookmark-{n}`
  (1-based, in time order, matching `inspector-chapter-{n}`); actions
  `inspector-bookmark-rename-btn-{n}`, `inspector-bookmark-delete-{n}`; field
  `inspector-bookmark-rename-{n}`; highlight mark
  `inspector-bookmark-current`.
- **Copy.** A new i18n key `inspector.bookmarks` ("Bookmarks"). Labels and
  actions reuse `video.bookmark_unnamed`, `video.bookmark_rename`,
  `video.bookmark_delete` and `video.bookmark_failed`.

## Analysis

**Ambiguities (resolved by default; confirm if they matter):**

1. *Trash editing (R8).* I chose read-only in the Trash. If you want rename
   and delete there too, this is a one-line change in the render code.
   Also confirm that the viewer opens a trashed video; if it does not, rows
   in the Trash should not be clickable.
2. *Clicking a row while a different video plays in PiP.* Opening the viewer
   on the selected item replaces the player's item, as opening any video
   from the grid does today. No special handling.
3. *Highlight while scrubbing or paused.* The rule uses the player's current
   position (`video.playback_time`), so the highlight follows scrubs too.
   It is computed at render time and is never stored.

**Conflicts checked:**

- *Two copies of a list.* The popover and the scrub markers read
  `video.bookmarks.list`; the panel reads the same list for the loaded video
  and a selection cache otherwise. Every write path (panel, popover, B,
  undo/redo, failed-write reload) must refresh both when their media ids
  match. The undo hook in `app/undo.rs:614` today reloads only the open
  video. It must also refresh the panel cache (R6).
- *Rename field shared with the popover.* `TextTarget::BookmarkRename` writes
  into `video.bookmarks.rename_buffer` and `renaming`, which assume the open
  video. A panel rename on a video that is not loaded needs its own target
  (or a target that carries the media id). Otherwise a panel rename and the
  popover would read and write each other's state.
- *Keys reaching the grid or viewer.* The panel's rename field must absorb
  Delete/Backspace (move to Trash), the arrow keys (selection, seek and
  volume), Space, B, `[` / `]`, and letter shortcuts (rating, flags, `I`) in
  both the grid and the viewer (R4). Pressing Delete on a row action must
  never trash the video (R5). Each needs a UI test.
- *Info drawer clicks.*
  `overlay_isolation.rs::info_drawer_click_does_not_change_the_selected_media`
  requires that drawer clicks do not reach the media underneath. Row,
  Rename and Delete clicks must stop there (use `on_click`, as chapter rows
  do).
- *Leftover `#![allow(dead_code)]`* in `app/video_bookmarks.rs`. The
  implementer will touch that file, so they must remove the allow if
  nothing still needs it (AGENTS §5.1).

**Gaps and risks:**

- *Keyboard path (AGENTS §11).* The panel rows are mouse targets, like
  chapter rows. Every action already has a keyboard path: Enter opens the
  selected video, the Bookmarks popover lists, jumps, renames and deletes
  (Up/Down/Enter/Delete), and `[` / `]` jump. Rows still get an id, a role,
  a label and tooltips (R9). If a keyboard path inside the panel itself is
  wanted, that is a separate focus-order change.
- *Performance.* One indexed read on the read pool per resting selection,
  never per frame or per render. Arrow-scrubbing the grid must not issue a
  read per item (use the settle delay). `scrub_preview_at` is an in-memory
  binary search.
- *Stale reply.* A read that lands after the selection moved must be dropped
  (key by id and path, as `InfoDetails` does), or the panel would show the
  wrong video's bookmarks.
- *Catalog/library switch.* Media ids restart per catalog, so the panel
  cache must be keyed by path as well, and cleared when the library changes.
- *Errors.* A failed read logs and hides the section (nothing to show). A
  failed write shows the error banner, logs, and re-reads the list (R7),
  through the same path `bookmark_write` uses today.
- *Docs.* Update the bookmarks entry in `docs/features.md`, and
  `docs/accessibility.md` if it lists inspector controls.
- *Testing.* Use in-process UI tests, sharing the setup in
  `tests/video_bookmarks.rs`. Cover:
  - the section from the grid selection with the video not loaded, and the
    section hidden with no bookmarks;
  - no stale list after a quick selection change;
  - a click that opens the viewer at the time (clamped past the end), and a
    click on a loaded video that seeks and keeps the selection;
  - the highlight moving with the playhead;
  - rename (Enter, Escape, blank, the 200-character cap, key absorption);
  - delete that does not trash the video;
  - undo/redo refreshing the panel while the video is not loaded;
  - the Trash being read-only;
  - a failed write showing the banner.

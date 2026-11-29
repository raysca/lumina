# Video bookmarks in the info panel

## Goal

Show the open video's bookmarks in the info panel (the inspector summary,
which is both the docked inspector and the viewer's info drawer), beside the
existing Chapters section. Clicking a bookmark moves the video to that time.
The bookmarks feature already exists (catalog table, scrub-bar markers, popover,
B / `[` / `]`, undo). This feature adds one more read-only view of the same
list and reuses its state and seek action.

## User stories

- As a user watching a video with the info panel open, I see my bookmarks
  listed with their names and times, so I know what I marked without opening
  the popover.
- As that user, I click a bookmark in the info panel and the video jumps to
  that moment.
- As a user who adds, renames, deletes or undoes a bookmark, I see the info
  panel list update straight away.

## Requirements

<!-- foundry:requirements (written by Foundry from the requirements it holds; edit them through Foundry) -->
### R1 Bookmarks section in the info panel

- While a video that has bookmarks is open in the player and its duration is known, the system shall show a Bookmarks section in the info panel directly after the Chapters section and before the Playback section.
- The system shall list one row per bookmark of the open video in ascending time order.
- The system shall show each row's display label (its name, or 'Bookmark' followed by its time when it has no name), its time (m:ss, or h:mm:ss for clips an hour or longer), and the scrub preview frame nearest its position, with a neutral placeholder while no preview frame is available.
- While the open video has no bookmarks, the system shall not show the Bookmarks section.
- While the selected video is not the one loaded in the player, the system shall not show the Bookmarks section.

### R2 Clicking a bookmark jumps to it

- When the user clicks a bookmark row in the info panel, the system shall seek the player to that bookmark's position.
- If the bookmark's position is past the video's duration, then the system shall seek to the end of the video.
- When the user clicks a bookmark row in the info panel, the system shall leave the selected media item unchanged.

### R3 The list stays in sync

- When a bookmark of the open video is added, renamed or deleted, the system shall update the info panel list without reopening the video.
- When an undo or redo changes the bookmarks of the open video, the system shall update the info panel list.

### R4 Accessibility, copy and docs

- The system shall give the Bookmarks section the debug_selector inspector-bookmarks and each row the debug_selector inspector-bookmark-{n}, 1-based in time order.
- The system shall give each bookmark row an id, a button role and an accessibility label naming the bookmark and its time.
- The system shall take the Bookmarks section title from the i18n catalog.
- The system shall describe the info panel bookmarks list in docs/features.md.
<!-- /foundry:requirements -->

## Out of scope

- Renaming or deleting bookmarks from the info panel. The viewer's Bookmarks
  popover already does that.
- Showing bookmarks for a video that is only selected in the grid and not open
  in the player, and opening the viewer from the info panel to jump to a
  bookmark.
- Highlighting the bookmark you most recently passed while playing.
- Bookmarks in the tabbed Get Info window, the batch inspector, or the
  floating PiP window.
- Any catalog, schema or core change. The list is already loaded into
  `video.bookmarks.list`.

## Decisions

The Clarify round timed out with no answers, so the recommended answers below
are used as defaults. Tell me if any of them is wrong.

- **when:** Only while the video is open in the player, the same rule as
  Chapters (`summary_video::video_panel` shows chapters only when
  `video.item` is this item and the duration is known). No extra catalog read.
  The section uses the cached `video.bookmarks.list`.
- **edit:** List only. Clicking a row jumps to that time. Rename and delete
  stay in the popover.
- **look:** The same row style as chapters: a 50×28 frame from the scrub
  preview strip (`scrub_preview_at`, with a neutral box until the strip is
  ready), the label (`bookmark_label`), and the time (`bookmark_time`).
  The original bookmarks spec left thumbnails out of the popover list. This
  section shows them anyway because the chapter rows it sits beside already
  do, and it costs no new work.
- **current:** No "currently playing" highlight.
- **empty:** The section is hidden when the video has no bookmarks.

Defaults I chose:

- **Placement:** a "Bookmarks" section directly after Chapters and before
  Playback, built in `views/inspector/summary_video.rs`, which is about 240
  lines, so it stays under the 500-line limit.
- **Seek:** rows call the existing `LuminaApp::seek_to_bookmark`, which already
  clamps to the clip's duration (bookmarks past the end go to the end).
- **Freshness:** the section reads `video.bookmarks.list` at render time.
  Every write and undo path already calls `reload_bookmarks` and notifies,
  so nothing new is needed to keep it up to date.
- **Selectors:** section `inspector-bookmarks`, rows `inspector-bookmark-{n}`
  (1-based, in time order, matching `inspector-chapter-{n}`).
- **Copy:** the section title comes from a new i18n key
  `inspector.bookmarks` ("Bookmarks"). The row label reuses
  `video.bookmark_unnamed`.

## Analysis

**Ambiguities (resolved by default; confirm if they matter):**

1. *"Info panel" scope.* This is read as the single-item inspector summary
   (`InspectorView::render` → `render_summary_body`), which is both the
   docked inspector and the viewer's info drawer. It does not include the
   tabbed Get Info window (`tabs/info.rs`).
2. *Grid selection.* With the inspector docked and a video only selected
   (not playing), the section does not show (R1). This matches Chapters.
   If you expect bookmarks there too, the change is larger: a catalog read
   per selection off the UI thread, plus "open and seek" on click.

**Conflicts checked:**

- *Click while the info drawer is over the viewer.*
  `overlay_isolation.rs::info_drawer_click_does_not_change_the_selected_media`
  checks that drawer clicks do not reach the media underneath. Bookmark rows
  must use `on_click` like chapter rows, and the test for R2 must assert that
  the selection is unchanged.
- *Popover vs panel.* Both read the same `video.bookmarks.list`. R3 holds
  only if every mutation path calls `reload_bookmarks`. Today
  `add`/`rename`/`delete`/failed-write do. Check that the undo/redo path in
  `app/undo.rs` does too when implementing.
- *Leftover `#![allow(dead_code)]`* at the top of `app/video_bookmarks.rs`
  (marked "arrives with the keyboard task"). This feature does not need to
  touch it. If the implementer edits that file, they should check whether
  the allow is now stale (AGENTS §5.1).

**Gaps and risks:**

- *Keyboard path (AGENTS §11).* The info panel rows are mouse targets, like
  chapter rows. The keyboard path to the same action already exists: the
  Bookmarks popover (Up/Down/Enter) and `[` / `]`. No new shortcut is added.
  Rows still get an id, a `Role::Button` and an aria label (R4).
- *Long lists.* The summary body already scrolls (`inspector-summary-scroll`),
  so the section does not need its own cap. A video with hundreds of
  bookmarks makes a long panel, which is acceptable for v1.
- *Performance.* Nothing is queried per frame. `scrub_preview_at` is a binary
  search over the in-memory strip, the same cost chapters already pay.
- *Docs.* Add one line to `docs/features.md` under the bookmarks entry.
- *Testing.* In-process UI tests in `tests/inspector.rs` (or
  `tests/video_bookmarks.rs`): section hidden with no bookmarks, rows in
  time order with the right labels, a click seeks and keeps the selection,
  and the list refreshes after add/delete/undo.

# Video bookmarks

## Goal

Let a user mark moments in a video (bookmarks) and get back to them quickly:
add one at the playhead with one key, see them on the scrub bar, jump between
them, and manage them from a small list in the viewer. Bookmarks are the
user's own markers. They sit alongside the read-only chapters that come from
the file (`views/viewer/chapter_labels.rs`, `app/video_tracks.rs`) and do not
replace them.

## User stories

- As a viewer of a long clip, I press B at a moment I care about so I can
  return to it later without scrubbing.
- As a user reopening a video, I see my bookmarks on the scrub bar and click
  one to jump straight there.
- As a keyboard user, I jump to the previous or next bookmark with `[` / `]`
  and manage bookmarks without a mouse.
- As a user with many bookmarks, I name them ("goal", "speech starts") and
  pick one from a list.
- As a user who deleted a bookmark by mistake, I press Cmd+Z to get it back.

## Requirements

<!-- foundry:requirements (written by Foundry from the requirements it holds; edit them through Foundry) -->
### R1 Bookmarks are persisted per video in the catalog

- The system shall store each bookmark in the catalog with its media id, position in whole milliseconds, an optional name, and a creation time.
- When an existing catalog at the previous schema version is opened, the system shall create the bookmarks table through an idempotent migration and bump PRAGMA user_version.
- When a media item is permanently deleted from the catalog, the system shall delete its bookmarks in the same transaction.
- While a media item is in the Trash, the system shall keep its bookmarks so that a restore brings them back unchanged.
- The system shall never modify the video file or its XMP sidecar to store a bookmark.
- If a bookmark write fails, then the system shall revert the optimistic UI change, show the error in the error banner, and log the failure.

### R10 Item navigation keeps a keyboard path

- While a photo, an unplayable video, or a video playing in picture-in-picture is open in the viewer, when the user presses [ or ], the system shall move to the previous or next item as it does today.
- While a playable video is open in the viewer, when the user presses Shift+[ or Shift+], the system shall move to the previous or next item.
- The system shall offer Previous Item and Next Item in the command palette while the viewer is open.
- The system shall list Shift+[ and Shift+] as Previous Item and Next Item for videos in the shortcut sheet.

### R2 Add a bookmark at the playhead

- While a playable video is open in the viewer, when the user presses B, the system shall add an unnamed bookmark at the current playhead position.
- While a playable video is open in the viewer, when the user picks the Add Bookmark transport button or the Add Bookmark command palette entry, the system shall add an unnamed bookmark at the current playhead position.
- If a bookmark already exists at the same millisecond on that video, then the system shall not create a duplicate and shall leave the existing bookmark unchanged.
- While the open video is unplayable or is playing in picture-in-picture, the system shall not offer Add Bookmark from the viewer.
- When a bookmark is added, the system shall show a brief confirmation toast with the bookmark's time.

### R3 Bookmark markers on the scrub bar

- While a video with bookmarks is open in the viewer or the immersive fullscreen HUD, the system shall draw one marker per bookmark on the scrub bar at position/duration of the track width, visually distinct from chapter ticks.
- When the user clicks a bookmark marker, the system shall seek the player to that bookmark's position.
- When the pointer hovers a bookmark marker, the system shall show a tooltip with the bookmark's display label.
- If a bookmark's position is past the video's current duration, then the system shall draw its marker at the end of the track and seek to the end when it is chosen.

### R4 Bookmarks list in the viewer

- When the user picks the Bookmarks transport button or the Show Bookmarks command palette entry, the system shall open a bookmarks popover listing the open video's bookmarks in ascending time order.
- The system shall show each row's display label as its name followed by its time (m:ss, or h:mm:ss for clips an hour or longer), and as 'Bookmark' followed by its time when it has no name.
- When the user clicks a row, or presses Enter on the focused row, the system shall seek the player to that bookmark's position.
- While the bookmarks popover is open, when the user presses Up or Down, the system shall move the focused row, and the popover shall absorb those keys so they do not change volume or selection.
- While the bookmarks popover is open, when the user presses Escape or clicks the backdrop, the system shall close the popover without closing the viewer.
- While the open video has no bookmarks, the system shall show an empty state in the popover that names the B shortcut.

### R5 Jump to previous or next bookmark

- While a playable video is open in the viewer and not in picture-in-picture, when the user presses ], the system shall seek to the first bookmark after the playhead.
- While a playable video is open in the viewer and not in picture-in-picture, when the user presses [, the system shall seek to the last bookmark that is more than 1 second before the playhead.
- If no bookmark exists in the requested direction, then the system shall leave the playhead and the selected item unchanged.
- The system shall offer Previous Bookmark and Next Bookmark in the command palette while a playable video is open.
- While a playable video is open in the viewer, when the user presses Option+Left Arrow or Option+Right Arrow, the system shall keep jumping between chapters as it does today.

### R6 Rename a bookmark

- When the user chooses Rename on a bookmark row in the popover, the system shall show an inline text field prefilled with the current name.
- When the user presses Enter in the rename field, the system shall save the trimmed name, and shall clear the name if the trimmed text is empty.
- When the user presses Escape in the rename field, the system shall discard the edit and keep the popover open.
- If the entered name is longer than 200 characters, then the system shall truncate it to 200 characters before saving.
- While the rename field has focus, the system shall absorb viewer shortcuts so typing cannot control playback or change media.

### R7 Delete a bookmark

- When the user chooses Delete on a bookmark row, or presses Delete or Backspace on the focused row, the system shall remove that bookmark from the catalog, the list and the scrub bar.
- While the bookmarks popover has a focused row, when the user presses Delete or Backspace, the system shall delete only that bookmark and shall not move the video to the Trash.

### R8 Undo and redo bookmark changes

- When the user adds, renames or deletes a bookmark, the system shall record one entry on the existing undo stack.
- When the user undoes a bookmark change with Cmd+Z, the system shall restore the previous catalog state, including the original position, name and creation time of a deleted bookmark.
- When the user redoes an undone bookmark change with Cmd+Shift+Z, the system shall reapply it.
- When an undo or redo changes the bookmarks of the open video, the system shall refresh the markers and the popover list.

### R9 Keyboard, accessibility and docs

- The system shall list Add Bookmark (B), Previous Bookmark ([) and Next Bookmark (]) in the shortcut sheet, noting that [ and ] still move between items on photos.
- The system shall give the bookmark transport buttons, markers, popover, rows and row actions stable debug_selector names, an id, an accessibility role and a label.
- The system shall take every user-facing bookmark string from the i18n catalog.
- The system shall give each icon-only bookmark control a tooltip.
<!-- /foundry:requirements -->

## Out of scope

- A library-wide bookmarks view, and bookmarks in search or smart albums
  (for example "has bookmarks").
- Bookmarks on photos, and range bookmarks (in/out); the loop range already
  covers ranges.
- Writing bookmarks to XMP sidecars or into the video file, and importing or
  exporting them.
- Bookmark thumbnails in the list. The scrub preview already exists and can
  be added later.
- Bookmark controls in the floating PiP window.
- Carrying bookmarks over when duplicates are merged.

## Decisions

The developer's Clarify answers:

- storage: In the catalog only (new table, schema migration). No XMP
  sidecar, since XMP has no standard field for this. The video file is never
  modified.
- naming: Optional name. A new bookmark is added instantly at the playhead
  with no name and shows as its time (e.g. 'Bookmark 1:23'). You can rename
  it later.
- ui: Markers on the scrub bar (styled differently from chapter ticks) plus
  a bookmarks list in the viewer (a popover from a transport button). Each
  row shows name and time; clicking a row seeks, and rows can be renamed or
  deleted.
- keys: B adds a bookmark at the playhead. [ and ] jump to the
  previous/next bookmark. All three are also in the command palette and the
  shortcut sheet. Chapter jumping stays as it is.
- undo: Yes, through the existing undo stack, so deleting by mistake is
  recoverable.
- scope: No. Not in v1: a library-wide bookmarks view, searching or smart
  albums by bookmark, or bookmarks on photos.

How these are applied, plus the defaults I chose:

- **Storage (Q storage):** catalog only, in a new `video_bookmarks` table
  (`id`, `media_id` FK `ON DELETE CASCADE`, `position_ms INTEGER`,
  `name TEXT NULL`, `created_epoch_ms`), with a `(media_id, position_ms)`
  unique index. Adding it needs a migration and a `SCHEMA_VERSION` bump. XMP
  has no standard field for bookmarks, so sidecars are left alone. No FTS
  change: bookmark names are not searchable in v1.
- **Naming (Q naming):** a bookmark is created instantly with no name and
  shows as "Bookmark m:ss". It can be renamed inline later. Names are trimmed
  and capped at 200 characters.
- **UI (Q ui):** markers on the scrub bar, styled differently from chapter
  ticks, plus a Bookmarks transport button that opens a popover list (seek,
  rename, delete). The same transport is used in the immersive fullscreen
  HUD.
- **Keys (Q keys):** B adds a bookmark. `[` and `]` jump to the previous and
  next bookmark, as the developer chose. Today the viewer uses `[` and `]`
  for previous/next item (`keymap/viewer.rs:101`), and on a playable video
  they are the only keyboard path for that, because the plain arrows seek.
  To keep a keyboard path (AGENTS §11), R10 does three things:
  - `[` and `]` still move between items on photos, unplayable videos, and
    while the video is in PiP.
  - On a playable video, Shift+`[` and Shift+`]` move between items.
  - Previous Item and Next Item are added to the command palette.

  Option+arrows still jump between chapters. ⌘[ and ⌘] (Back/Forward) are
  unchanged.
- **Previous-bookmark tolerance:** while playing, "previous" skips any
  bookmark less than 1 s behind the playhead, so repeated presses move
  backwards instead of landing on the bookmark just passed (the usual
  previous-track behaviour).
- **Duplicates:** adding a bookmark at a millisecond that already has one
  does nothing (the unique index enforces this).
- **Undo (Q undo):** add, rename and delete go on the existing `UndoAction`
  stack in `app/undo.rs`.
- **Scope (Q scope):** the single-video player only (v1).
- **Trash:** bookmarks stay while the video is in the Trash and are removed
  on permanent delete (cascade).

## Analysis

**Ambiguities resolved by default (confirm if they matter):**

1. *`[` / `]` change meaning by context (R5, R10).* On a playable video they
   jump between bookmarks; on a photo they move between items. This is the
   developer's choice. The cost is that someone who uses `[`/`]` to go
   through a mix of videos and photos now has to use Shift+`[`/`]` on
   videos. When a video has no bookmark in that direction, the key does
   nothing (R5). It deliberately does not fall through to item navigation,
   so one key never does two different things. Confirm with the developer.
   The alternative is to fall through to the next item.
   - *Key reporting:* GPUI may report Shift+`[` as key `{` (with or without
     the shift flag), depending on the keyboard layout. The implementer must
     match both forms and test them.
2. *"Navigate easily" scope.* This is read as navigation inside the open
   video. A cross-library "jump to bookmark" (open video X at 3:12) is out
   of scope. That is the biggest possible gap in the request.
3. *Display time format (R4).* This follows `format_clock`, which already
   switches to h:mm:ss for long clips. R4 states the rule; implementers
   should reuse `format_clock` rather than add a new formatter.

**Conflicts checked:**

- *Delete/Backspace (R7)* is the global "move to Trash" key in the viewer.
  R7 requires the popover to absorb it when a row has focus. This is a
  data-safety point and needs a dedicated UI test proving that the video is
  not trashed.
- *Up/Down (R4)* control volume in the viewer. The popover must absorb them
  (R4 covers this).
- *`[` / `]` (R5 vs R10)* are now split by context. Any existing UI test
  that presses `[`/`]` on a playable video to change items (grep
  `crates/lumina-ui-gpui/src/tests/` for those keystrokes; not yet
  audited) must be updated to Shift+`[`/`]`, and new tests must
  prove that `[`/`]` still change items on a photo. Slideshow navigation
  (`slideshow.rs`) calls `navigate_selection` directly and is not affected.
- *B (R2)* is unbound in the viewer and the grid today. It must apply only
  in the viewer with a playable video, never in the grid.
- *Undo (R8)* is a catalog-level, per-media change. It must not depend on
  the video being open: undoing after closing the viewer still has to write
  the catalog correctly, and only refreshes the UI when that video is open.

**Gaps and risks:**

- *Positions past the duration (R3).* A file replaced on disk with a shorter
  version keeps its old bookmarks. R3 clamps the display and seek rather
  than deleting data. Nothing prunes these bookmarks, which is deliberate
  (no silent data loss).
- *Marker density.* Many bookmarks close together can overlap. Markers are
  thin ticks, so overlap is harmless. The popover list is the precise path.
  No collision logic like `chapter_labels` is needed for ticks.
- *Load path / performance.* Bookmarks load once per opened video through
  the read pool (indexed on `media_id`). Never query per frame, and cache
  them on the video state as `tracks.chapters` is.
- *Accessibility.* The AccessKit coverage claim must stay honest. Roles and
  labels are added (R9), but VoiceOver has not been checked.
- *Docs.* The shortcut sheet is covered (R9). If there is a user-facing help
  or keyboard doc, update it too. No README claim is needed.
- *Testing layers.* Catalog CRUD, cascade, unique index and migration go in
  core tests. The keyboard flows (B, `[`/`]`, Shift+`[`/`]`, popover navigation,
  rename absorbing keys, Delete not trashing) and marker clicks go in
  in-process UI tests in `crates/lumina-ui-gpui/src/tests/`.

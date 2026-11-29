# Tasks: We need to implement the feature that shows the video bookmarks in the info pane

Written by Foundry from the PM's proposal. Edit tasks in Foundry, not here.

## Slice 1: See and jump to bookmarks in the info panel

The info panel lists the selected video's bookmarks (grid selection or open in the viewer), highlights the one just passed, and a click seeks or opens the viewer at that time. Read-only; edits elsewhere show up straight away.

Delivers R1, R3, R2. Merges first.

| Ref | Task | Covers | Depends on | Size | Loop | Checks |
|---|---|---|---|---|---|---|
| T1 | Panel bookmarks cache, accessor, jump and highlight rule | R1, R3, R6 |  | M | backend | fmt, clippy, test |
| T2 | Bookmarks section in the inspector summary (list, highlight, click to jump) | R1, R2, R3, R6, R9 | T1 (Rendering uses the accessor, cache request, jump action and current_bookmark from T1.) | M | frontend | fmt, clippy, test |

## Slice 2: Rename and delete from the info panel

Bookmarks can be renamed and deleted from the info panel, for open and unopened videos, with undo, error banner, read-only Trash, and docs.

Delivers R6, R9, R4, R5, R7, R8. Merges after slice 1.

| Ref | Task | Covers | Depends on | Size | Loop | Checks |
|---|---|---|---|---|---|---|
| T3 | Make bookmark rename and delete work on any video with one shared rename state | R4, R5, R6, R7 | T1 (Uses panel_bookmarks_for and refresh_bookmarks_of, and edits the same video_bookmarks.rs.); T2 (Ships in slice 2 after the read-only section exists, and shares the test module setup.) | M | backend | fmt, clippy, test |
| T4 | Rename and Delete actions on info panel rows, read-only in the Trash | R4, R5, R6, R7, R8, R9 | T3 (The actions call the generalised rename/delete and the shared rename state.); T2 (Adds actions to the rows and section built in T2.) | M | frontend | fmt, clippy, test |
| T5 | Document the info panel bookmarks list | R9 | T4 (Documents the final behaviour, including rename, delete and the Trash rule.) | S | docs | fmt |

Critical path: T1 → T2 → T3 → T4 → T5

## Warnings

- T3 → T1 is implied by a longer path and will be dropped.
- T4 → T2 is implied by a longer path and will be dropped.
- One chain is 5 tasks long (T1 → T2 → T3 → T4 → T5).

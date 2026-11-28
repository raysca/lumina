# Tasks: I want to add bookmarks to videos so that I can navigate to them easily

Written by Foundry from the PM's proposal. Edit tasks in Foundry, not here.

## Wave 1

| Ref | Task | Covers | Depends on | Size | Checks |
|---|---|---|---|---|---|
| T1 | Core: video_bookmarks table, catalog CRUD, fold carry-over, engine API | R1 |  | M | path crates/lumina-core |

## Wave 2

| Ref | Task | Covers | Depends on | Size | Checks |
|---|---|---|---|---|---|
| T2 | UI: bookmark session state, actions, load, undo and rename text target | R1, R2, R5, R6, R7, R8 | T1 (Uses the Bookmark type and LuminaEngine bookmark API.) | L | path crates/lumina-ui-gpui |

## Wave 3

| Ref | Task | Covers | Depends on | Size | Checks |
|---|---|---|---|---|---|
| T3 | UI: scrub-bar markers, Bookmarks popover and transport buttons | R2, R3, R4, R6, R7, R9 | T2 (Renders VideoBookmarks state and calls its actions and the BookmarkRename text target.) | L | path crates/lumina-ui-gpui |

## Wave 4

| Ref | Task | Covers | Depends on | Size | Checks |
|---|---|---|---|---|---|
| T4 | UI: keyboard paths, command palette, shortcut sheet and docs | R2, R4, R5, R6, R7, R8, R9, R10 | T3 (Keyboard tests drive the rendered popover and markers; also serialises edits to i18n/en_us.rs.) | L | path crates/lumina-ui-gpui, path docs |

Critical path: T1 → T2 → T3 → T4

## Warnings

- One chain is 4 tasks long (T1 → T2 → T3 → T4).
- T2 is size L; consider splitting it.
- T3 is size L; consider splitting it.
- T4 is size L; consider splitting it.

//! The info panel's Bookmarks section: rows for a selected video (loaded or
//! not), no stale rows after a selection change, click to jump, and the
//! highlight that follows the playhead, and rename and delete from the rows.

use crate::app::info_details::INFO_DETAILS_SETTLE;
use crate::app::video_bookmarks::BOOKMARK_WRITE_FAILS;
use crate::tests::helpers::{app_with_library, click, focus_app, keystrokes, leak, render_ui};
use crate::views::sidebar::AlbumSelection;
use crate::LuminaApp;
use gpui::{Entity, VisualTestContext};
use lumina_core::{LuminaEngine, MediaItem, MediaType};
use std::sync::Arc;

struct Lib {
    _dir: crate::tests::helpers::TempLibrary,
    engine: Arc<LuminaEngine>,
    a: MediaItem,
    b: MediaItem,
    photo: MediaItem,
}

/// Two real clips and one photo, scanned.
fn lib(prefix: &str) -> Lib {
    let dir = std::env::temp_dir().join(format!(
        "lumina_ib_{prefix}_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let clip = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/clip.mp4");
    std::fs::copy(&clip, dir.join("video_a.mp4")).unwrap();
    std::fs::copy(&clip, dir.join("video_b.mp4")).unwrap();
    std::fs::write(dir.join("photo_a.jpg"), crate::tests::helpers::tiny_jpeg()).unwrap();
    let (engine, rx) =
        LuminaEngine::open_with_paths(dir.clone(), dir.join("catalog.db"), Some(dir.join("cache")))
            .unwrap();
    crate::tests::helpers::wait_for_scan(|t| rx.recv_timeout(t).ok());
    let items = engine.get_item_slice(0..10);
    let named = |n: &str| items.iter().find(|i| i.file_name == n).unwrap().clone();
    let (a, b, photo) = (
        named("video_a.mp4"),
        named("video_b.mp4"),
        named("photo_a.jpg"),
    );
    assert_eq!(a.media_type, MediaType::Video);
    Lib {
        _dir: crate::tests::helpers::TempLibrary(dir),
        engine,
        a,
        b,
        photo,
    }
}

fn app<'a>(
    cx: &'a mut gpui::TestAppContext,
    lib: &Lib,
) -> (Entity<LuminaApp>, &'a mut VisualTestContext) {
    let (view, vcx) = app_with_library(cx, lib.engine.clone());
    vcx.simulate_resize(gpui::size(gpui::px(1600.0), gpui::px(1000.0)));
    view.update(vcx, |app, cx| {
        app.inspector_open = true;
        app.window_bounds = Some((0.0, 0.0, 1600.0, 1000.0));
        cx.notify();
    });
    (view, vcx)
}

/// Selects `item` in the grid and lets the settle delay and read land.
fn select(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext, item: &MediaItem) {
    view.update(vcx, |app, cx| app.select_item_at(item.clone(), 0, cx));
    render_ui(vcx);
    vcx.executor().advance_clock(INFO_DETAILS_SETTLE * 2);
    vcx.run_until_parked();
    render_ui(vcx);
}

fn shown(vcx: &mut VisualTestContext, n: usize) -> bool {
    vcx.debug_bounds(leak(format!("inspector-bookmark-{n}")))
        .is_some()
}

/// Opens `item` as the loaded video (60 s) with its bookmarks read.
fn load(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext, item: &MediaItem) {
    view.update(vcx, |app, cx| {
        app.open_viewer(item.clone(), cx);
        app.video.item = Some(item.clone());
        app.video.duration = 60.0;
        app.reload_bookmarks();
        cx.notify();
    });
    render_ui(vcx);
}

#[core::prelude::v1::test]
fn grid_selected_video_lists_rows_in_time_order_without_highlight() {
    let lib = lib("rows");
    lib.engine.add_bookmark(lib.a.id, 30_000).unwrap();
    lib.engine.add_bookmark(lib.a.id, 5_000).unwrap();
    let named = lib
        .engine
        .add_bookmark(lib.a.id, 3_725_000)
        .unwrap()
        .unwrap();
    lib.engine.rename_bookmark(named.id, "Finale").unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);

    select(&view, vcx, &lib.a);
    assert!(vcx.debug_bounds("inspector-bookmarks").is_some());
    for n in 1..=3 {
        assert!(shown(vcx, n), "row {n} shows");
    }
    assert!(!shown(vcx, 4));
    view.update(vcx, |app, _| {
        let labels: Vec<_> = app
            .panel_bookmarks_for(&lib.a)
            .iter()
            .map(|b| {
                (
                    crate::app::video_bookmarks::bookmark_label(b),
                    crate::app::video_bookmarks::bookmark_time(b.position_ms),
                )
            })
            .collect();
        assert_eq!(
            labels,
            vec![
                ("Bookmark 0:05".to_string(), "0:05".to_string()),
                ("Bookmark 0:30".to_string(), "0:30".to_string()),
                ("Finale".to_string(), "1:02:05".to_string()),
            ]
        );
    });
    assert!(
        vcx.debug_bounds("inspector-bookmark-current").is_none(),
        "unloaded: no highlight"
    );

    select(&view, vcx, &lib.b);
    assert!(
        vcx.debug_bounds("inspector-bookmarks").is_none(),
        "no bookmarks, no section"
    );
    select(&view, vcx, &lib.photo);
    assert!(
        vcx.debug_bounds("inspector-bookmarks").is_none(),
        "photos have none"
    );

    select(&view, vcx, &lib.a);
    assert!(vcx.debug_bounds("inspector-bookmarks").is_some());
    view.update(vcx, |app, cx| {
        app.selected_indices.insert(1);
        cx.notify();
    });
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("inspector-bookmarks").is_none(),
        "multi-selection has none"
    );
}

#[core::prelude::v1::test]
fn selection_change_never_shows_the_previous_videos_rows() {
    let lib = lib("stale");
    lib.engine.add_bookmark(lib.a.id, 1_000).unwrap();
    lib.engine.add_bookmark(lib.a.id, 2_000).unwrap();
    lib.engine.add_bookmark(lib.b.id, 9_000).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);

    // A then B before A's settle delay ends.
    view.update(vcx, |app, cx| app.select_item_at(lib.a.clone(), 0, cx));
    render_ui(vcx);
    select(&view, vcx, &lib.b);
    assert!(shown(vcx, 1) && !shown(vcx, 2), "only B's one row");

    // Open A, then select B: B's rows, not A's loaded list.
    select(&view, vcx, &lib.a);
    load(&view, vcx, &lib.a);
    select(&view, vcx, &lib.b);
    assert!(shown(vcx, 1) && !shown(vcx, 2), "B's rows under B");
    view.update(vcx, |app, _| {
        assert_eq!(app.panel_bookmarks_for(&lib.b)[0].position_ms, 9_000);
    });
}

#[core::prelude::v1::test]
fn click_from_the_grid_opens_the_viewer_at_the_bookmark() {
    let lib = lib("jump_grid");
    lib.engine.add_bookmark(lib.a.id, 5_000).unwrap();
    lib.engine.add_bookmark(lib.a.id, 20_000).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    select(&view, vcx, &lib.a);
    click(vcx, "inspector-bookmark-2");
    view.update(vcx, |app, _| {
        assert!(app.is_fullscreen_viewer, "the viewer opens");
        assert_eq!(app.selected_item.as_ref().map(|i| i.id), Some(lib.a.id));
        assert!(
            app.video.pending_load_seek == Some(20.0) || app.video.playback_time == 20.0,
            "starts at the bookmark, not the resume position"
        );
    });
}

#[core::prelude::v1::test]
fn click_in_the_drawer_seeks_loaded_video_and_keeps_the_selection() {
    let lib = lib("jump_loaded");
    lib.engine.add_bookmark(lib.a.id, 12_000).unwrap();
    lib.engine.add_bookmark(lib.a.id, 90_000).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    load(&view, vcx, &lib.a);
    click(vcx, "inspector-bookmark-1");
    view.update(vcx, |app, _| {
        assert_eq!(app.video.playback_time, 12.0);
        assert_eq!(
            app.selected_item.as_ref().map(|i| i.id),
            Some(lib.a.id),
            "selection kept"
        );
    });
    click(vcx, "inspector-bookmark-2");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.video.playback_time, 60.0,
            "past the end clamps to the duration"
        );
    });
}

#[core::prelude::v1::test]
fn highlight_follows_the_playhead_and_new_bookmarks_appear() {
    let lib = lib("highlight");
    lib.engine.add_bookmark(lib.a.id, 10_000).unwrap();
    lib.engine.add_bookmark(lib.a.id, 30_000).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    load(&view, vcx, &lib.a);
    let at = |view: &Entity<LuminaApp>, vcx: &mut VisualTestContext, t: f64| {
        view.update(vcx, |app, cx| {
            app.video.playback_time = t;
            cx.notify();
        });
        render_ui(vcx);
    };
    at(&view, vcx, 5.0);
    assert!(
        vcx.debug_bounds("inspector-bookmark-current").is_none(),
        "before the first"
    );
    for (t, row) in [(10.0, 1), (20.0, 1), (30.0, 2), (45.0, 2)] {
        at(&view, vcx, t);
        let mark = vcx
            .debug_bounds("inspector-bookmark-current")
            .expect("a mark shows");
        let row = vcx
            .debug_bounds(leak(format!("inspector-bookmark-{row}")))
            .unwrap();
        assert!(
            row.contains(&mark.center()),
            "at {t}s the mark is on row {row:?}"
        );
    }
    view.update(vcx, |app, cx| {
        app.video.playback_time = 50.0;
        app.add_bookmark_at_playhead(cx);
    });
    render_ui(vcx);
    assert!(shown(vcx, 3), "a bookmark added in the viewer appears");
}

#[core::prelude::v1::test]
fn rows_are_buttons_with_labels() {
    let lib = lib("a11y");
    lib.engine.add_bookmark(lib.a.id, 7_000).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    select(&view, vcx, &lib.a);
    assert!(shown(vcx, 1), "row 1 has its selector");
    assert_eq!(
        crate::i18n::t("inspector.bookmarks"),
        "BOOKMARKS",
        "the title comes from the catalog"
    );
}

fn names(lib: &Lib, id: lumina_core::MediaId) -> Vec<Option<String>> {
    lib.engine
        .bookmarks_for(id)
        .unwrap()
        .into_iter()
        .map(|b| b.name)
        .collect()
}

fn rename_with(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext, text: &str) {
    click(vcx, "inspector-bookmark-rename-btn-1");
    view.update(vcx, |app, _| {
        app.video.bookmarks.rename_buffer = text.into()
    });
    keystrokes(vcx, "enter");
}

#[core::prelude::v1::test]
fn rename_prefills_saves_trimmed_clears_blank_and_caps_at_200() {
    let lib = lib("rename");
    let id = lib
        .engine
        .add_bookmark(lib.a.id, 5_000)
        .unwrap()
        .unwrap()
        .id;
    lib.engine.rename_bookmark(id, "Old").unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    select(&view, vcx, &lib.a);
    focus_app(vcx, &view);
    click(vcx, "inspector-bookmark-rename-btn-1");
    assert!(
        vcx.debug_bounds("inspector-bookmark-rename-1").is_some(),
        "the inline field shows"
    );
    view.update(vcx, |app, _| {
        assert_eq!(app.video.bookmarks.rename_buffer, "Old", "prefilled");
    });
    view.update(vcx, |app, _| {
        app.video.bookmarks.rename_buffer = "  Intro  ".into()
    });
    keystrokes(vcx, "enter");
    assert_eq!(names(&lib, lib.a.id), vec![Some("Intro".to_string())]);
    rename_with(&view, vcx, "   ");
    assert_eq!(names(&lib, lib.a.id), vec![None], "blank clears the name");
    rename_with(&view, vcx, &"x".repeat(250));
    assert_eq!(
        names(&lib, lib.a.id)[0].as_ref().map(|n| n.chars().count()),
        Some(200),
        "250 characters store 200"
    );
}

#[core::prelude::v1::test]
fn escape_keeps_the_name_and_leaves_panel_and_viewer_open() {
    let lib = lib("escape");
    let id = lib
        .engine
        .add_bookmark(lib.a.id, 5_000)
        .unwrap()
        .unwrap()
        .id;
    lib.engine.rename_bookmark(id, "Keep").unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    load(&view, vcx, &lib.a);
    focus_app(vcx, &view);
    click(vcx, "inspector-bookmark-rename-btn-1");
    view.update(vcx, |app, _| {
        app.video.bookmarks.rename_buffer = "Nope".into()
    });
    keystrokes(vcx, "escape");
    assert_eq!(names(&lib, lib.a.id), vec![Some("Keep".to_string())]);
    view.update(vcx, |app, _| {
        assert!(app.video.bookmarks.renaming.is_none(), "field closed");
        assert!(app.is_fullscreen_viewer, "viewer stays open");
        assert!(app.inspector_open, "panel stays open");
    });
    assert!(shown(vcx, 1));
}

#[core::prelude::v1::test]
fn typing_in_the_panel_field_changes_nothing_else() {
    let lib = lib("absorb");
    lib.engine.add_bookmark(lib.a.id, 5_000).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    select(&view, vcx, &lib.a);
    focus_app(vcx, &view);
    click(vcx, "inspector-bookmark-rename-btn-1");
    let snap = |view: &Entity<LuminaApp>, vcx: &mut VisualTestContext| {
        view.update(vcx, |app, _| {
            (
                app.selected_item.as_ref().map(|i| i.id),
                app.get_item_rating(&lib.a),
                app.video.playback_time,
                app.video.bookmarks.list.len(),
                app.selected_item.as_ref().map(|i| i.is_trashed),
            )
        })
    };
    let before = snap(&view, vcx);
    for k in ["delete", "right", "down", "space", "b", "]", "1"] {
        keystrokes(vcx, k);
    }
    assert_eq!(snap(&view, vcx), before, "no shortcut leaks past the field");
    assert_eq!(lib.engine.bookmarks_for(lib.a.id).unwrap().len(), 1);
    assert!(!lib.engine.get_item_by_id(lib.a.id).unwrap().is_trashed);
}

#[core::prelude::v1::test]
fn popover_rename_closes_the_panel_rename() {
    let lib = lib("exclusive");
    lib.engine.add_bookmark(lib.a.id, 5_000).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    load(&view, vcx, &lib.a);
    click(vcx, "inspector-bookmark-rename-btn-1");
    view.update(vcx, |app, cx| {
        let id = app.video.bookmarks.list[0].id;
        app.begin_bookmark_rename(lib.a.id, id, false, cx);
    });
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("inspector-bookmark-rename-1").is_none(),
        "the panel field closed"
    );
    view.update(vcx, |app, _| {
        assert!(app.video.bookmarks.renaming.is_some_and(|r| !r.in_panel));
    });
}

#[core::prelude::v1::test]
fn delete_removes_the_row_everywhere_without_trashing() {
    let lib = lib("delete");
    for ms in [5_000, 10_000, 20_000] {
        lib.engine.add_bookmark(lib.a.id, ms).unwrap();
    }
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    load(&view, vcx, &lib.a);
    view.update(vcx, |app, cx| {
        app.video.bookmarks.menu_open = true;
        cx.notify();
    });
    render_ui(vcx);
    assert!(vcx.debug_bounds("video-bookmark-marker-2").is_some());
    click(vcx, "inspector-bookmark-delete-1");
    assert_eq!(lib.engine.bookmarks_for(lib.a.id).unwrap().len(), 2);
    assert!(shown(vcx, 2) && !shown(vcx, 3), "the panel shows 2 rows");
    assert!(vcx.debug_bounds("video-bookmark-row-1").is_some());
    assert!(vcx.debug_bounds("video-bookmark-row-2").is_none());
    assert!(vcx.debug_bounds("video-bookmark-marker-1").is_some());
    assert!(vcx.debug_bounds("video-bookmark-marker-2").is_none());
    assert!(!lib.engine.get_item_by_id(lib.a.id).unwrap().is_trashed);
    view.update(vcx, |app, _| {
        assert!(app.is_fullscreen_viewer, "no jump or close from the click");
    });
}

#[core::prelude::v1::test]
fn undo_and_redo_of_a_panel_delete_on_an_unloaded_video() {
    let lib = lib("undo");
    let id = lib
        .engine
        .add_bookmark(lib.a.id, 7_000)
        .unwrap()
        .unwrap()
        .id;
    lib.engine.rename_bookmark(id, "Keep me").unwrap();
    let original = lib.engine.bookmarks_for(lib.a.id).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    select(&view, vcx, &lib.a);
    focus_app(vcx, &view);
    click(vcx, "inspector-bookmark-delete-1");
    assert!(lib.engine.bookmarks_for(lib.a.id).unwrap().is_empty());
    assert!(!shown(vcx, 1));
    keystrokes(vcx, "cmd-z");
    render_ui(vcx);
    assert_eq!(
        lib.engine.bookmarks_for(lib.a.id).unwrap(),
        original,
        "position, name and creation time restored"
    );
    assert!(shown(vcx, 1), "the panel shows it again");
    keystrokes(vcx, "cmd-shift-z");
    render_ui(vcx);
    assert!(lib.engine.bookmarks_for(lib.a.id).unwrap().is_empty());
    assert!(!shown(vcx, 1), "redo removes it again");
}

#[core::prelude::v1::test]
fn failed_panel_rename_shows_the_banner_and_the_catalogs_name() {
    let lib = lib("fail");
    let id = lib
        .engine
        .add_bookmark(lib.a.id, 5_000)
        .unwrap()
        .unwrap()
        .id;
    lib.engine.rename_bookmark(id, "Real").unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    select(&view, vcx, &lib.a);
    focus_app(vcx, &view);
    BOOKMARK_WRITE_FAILS.with(|f| f.set(true));
    rename_with(&view, vcx, "Typed");
    BOOKMARK_WRITE_FAILS.with(|f| f.set(false));
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(app.error_message.is_some(), "the banner shows the error");
        assert_eq!(
            app.panel_bookmarks_for(&lib.a)[0].name.as_deref(),
            Some("Real"),
            "the panel shows the catalog's name"
        );
    });
}

#[core::prelude::v1::test]
fn trashed_video_shows_rows_without_actions() {
    let lib = lib("trash");
    lib.engine.add_bookmark(lib.a.id, 5_000).unwrap();
    lib.engine.batch_set_trashed(&[lib.a.id], true).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    view.update(vcx, |app, cx| app.select_album(AlbumSelection::Trash, cx));
    render_ui(vcx);
    let item = lib.engine.get_item_by_id(lib.a.id).unwrap();
    select(&view, vcx, &item);
    assert!(shown(vcx, 1), "the row shows in the Trash");
    for sel in [
        "inspector-bookmark-rename-btn-1",
        "inspector-bookmark-delete-1",
    ] {
        assert!(vcx.debug_bounds(sel).is_none(), "{sel} hidden in the Trash");
    }
}

#[core::prelude::v1::test]
fn row_actions_are_present_with_selectors_when_editable() {
    let lib = lib("actions_a11y");
    lib.engine.add_bookmark(lib.a.id, 5_000).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    select(&view, vcx, &lib.a);
    for sel in [
        "inspector-bookmark-rename-btn-1",
        "inspector-bookmark-delete-1",
    ] {
        assert!(vcx.debug_bounds(sel).is_some(), "{sel} shows");
    }
}

#[core::prelude::v1::test]
fn toggling_inspector_clears_panel_bookmark_rename() {
    let lib = lib("panel_hide_rename");
    let bm_id = lib
        .engine
        .add_bookmark(lib.a.id, 5_000)
        .unwrap()
        .unwrap()
        .id;
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app(&mut cx, &lib);
    select(&view, vcx, &lib.a);
    focus_app(vcx, &view);

    view.update(vcx, |app, cx| {
        app.begin_bookmark_rename(lib.a.id, bm_id, true, cx);
        assert!(app.video.bookmarks.renaming.is_some());
        app.toggle_inspector(cx);
    });
    render_ui(vcx);

    view.update(vcx, |app, _| {
        assert!(
            app.video.bookmarks.renaming.is_none(),
            "hiding the inspector must cancel an open panel bookmark rename"
        );
    });
}

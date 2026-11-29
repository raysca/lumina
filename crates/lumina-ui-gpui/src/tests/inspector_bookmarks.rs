//! The info panel's Bookmarks section: rows for a selected video (loaded or
//! not), no stale rows after a selection change, click to jump, and the
//! highlight that follows the playhead.

use crate::app::info_details::INFO_DETAILS_SETTLE;
use crate::tests::helpers::{app_with_library, click, leak, render_ui};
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

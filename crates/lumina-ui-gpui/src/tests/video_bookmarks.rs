//! Bookmark actions on the open video: catalog rows, undo and redo, and
//! failed writes. The video session is set up without a player: the actions
//! need only the open item and the playhead.

use crate::app::video_bookmarks::BOOKMARK_WRITE_FAILS;
use crate::tests::helpers::{app_with_library, seed_library};
use lumina_core::{Bookmark, MediaId};

fn rows(engine: &lumina_core::LuminaEngine, id: MediaId) -> Vec<Bookmark> {
    engine.bookmarks_for(id).unwrap()
}

/// An app with the library's first item open as a video session.
fn open_session(
    prefix: &str,
) -> (
    super::helpers::TempLibrary,
    std::sync::Arc<lumina_core::LuminaEngine>,
    gpui::Entity<crate::LuminaApp>,
    &'static mut gpui::VisualTestContext,
    MediaId,
) {
    let (dir, engine) = seed_library(prefix, 2);
    let item = engine.get_item_slice(0..1).remove(0);
    let id = item.id;
    let cx = Box::leak(Box::new(crate::tests::TestApp::single()));
    let (view, vcx) = app_with_library(cx, engine.clone());
    view.update(vcx, |app, _| app.video.item = Some(item));
    (dir, engine, view, vcx, id)
}

fn add_at(view: &gpui::Entity<crate::LuminaApp>, vcx: &mut gpui::VisualTestContext, secs: f64) {
    view.update(vcx, |app, cx| {
        app.video.playback_time = secs;
        app.add_bookmark_at_playhead(cx);
    });
}

#[core::prelude::v1::test]
fn add_writes_one_row_and_a_repeat_writes_nothing() {
    let (_dir, engine, view, vcx, id) = open_session("bookmark_add");
    add_at(&view, vcx, 12.5);
    assert_eq!(rows(&engine, id).len(), 1);
    assert_eq!(rows(&engine, id)[0].position_ms, 12_500);
    let undo_len = view.update(vcx, |app, _| app.undo.undo_stack.len());
    add_at(&view, vcx, 12.5);
    view.update(vcx, |app, _| {
        assert_eq!(rows(&engine, id).len(), 1, "same millisecond adds no row");
        assert_eq!(app.undo.undo_stack.len(), undo_len, "and no undo entry");
        assert_eq!(app.video.bookmarks.list, rows(&engine, id));
    });
}

#[core::prelude::v1::test]
fn undo_and_redo_cover_add_rename_and_delete() {
    let (_dir, engine, view, vcx, id) = open_session("bookmark_undo");
    add_at(&view, vcx, 3.0);
    let original = rows(&engine, id).remove(0);
    view.update(vcx, |app, cx| {
        app.begin_bookmark_rename(id, original.id, false, cx);
        app.video.bookmarks.rename_buffer = "  Start  ".into();
        app.commit_bookmark_rename(cx);
    });
    assert_eq!(rows(&engine, id)[0].name.as_deref(), Some("Start"));
    view.update(vcx, |app, cx| app.undo_last(cx));
    assert_eq!(
        rows(&engine, id)[0].name,
        None,
        "undo brings the old name back"
    );
    view.update(vcx, |app, cx| app.redo_last(cx));
    assert_eq!(rows(&engine, id)[0].name.as_deref(), Some("Start"));

    let named = rows(&engine, id).remove(0);
    view.update(vcx, |app, cx| app.delete_bookmark(id, named.id, cx));
    assert!(rows(&engine, id).is_empty());
    view.update(vcx, |app, cx| app.undo_last(cx));
    assert_eq!(
        rows(&engine, id),
        vec![named.clone()],
        "same id, name and time"
    );
    view.update(vcx, |app, cx| {
        assert_eq!(app.video.bookmarks.list.len(), 1, "the open list refreshes");
        app.redo_last(cx);
    });
    assert!(rows(&engine, id).is_empty());
    // Undo the delete, then the rename and the add, all the way down.
    for _ in 0..3 {
        view.update(vcx, |app, cx| app.undo_last(cx));
    }
    assert!(rows(&engine, id).is_empty(), "undo of the add removes it");
    view.update(vcx, |app, cx| app.redo_last(cx));
    assert_eq!(rows(&engine, id).len(), 1, "redo of the add restores it");
}

#[core::prelude::v1::test]
fn undo_after_the_video_closed_still_writes_the_catalog() {
    let (_dir, engine, view, vcx, id) = open_session("bookmark_closed");
    add_at(&view, vcx, 7.0);
    let row = rows(&engine, id).remove(0);
    view.update(vcx, |app, cx| app.delete_bookmark(id, row.id, cx));
    view.update(vcx, |app, cx| {
        app.video.item = None;
        app.undo_last(cx);
    });
    assert_eq!(
        rows(&engine, id),
        vec![row],
        "restored with the video closed"
    );
    assert!(view.update(vcx, |app, _| app.error_message.is_none()));
}

#[core::prelude::v1::test]
fn failed_write_shows_the_banner_and_the_list_matches_the_catalog() {
    let (_dir, engine, view, vcx, id) = open_session("bookmark_fail");
    add_at(&view, vcx, 1.0);
    // A row the app has not seen: the failure's reload must pick it up.
    engine.add_bookmark(id, 9_000).unwrap();
    BOOKMARK_WRITE_FAILS.with(|f| f.set(true));
    let row = rows(&engine, id).remove(0);
    view.update(vcx, |app, cx| {
        app.delete_bookmark(id, row.id, cx);
    });
    BOOKMARK_WRITE_FAILS.with(|f| f.set(false));
    view.update(vcx, |app, _| {
        assert!(app.error_message.is_some(), "the error banner shows it");
        assert_eq!(app.video.bookmarks.list, rows(&engine, id));
    });
    assert_eq!(rows(&engine, id).len(), 2, "nothing was deleted");
}

#[core::prelude::v1::test]
fn menus_exclude_each_other() {
    let (_dir, _engine, view, vcx, _id) = open_session("bookmark_menus");
    view.update(vcx, |app, cx| {
        app.toggle_video_speed_menu(cx);
        app.toggle_bookmarks_menu(cx);
        assert!(app.video.bookmarks.menu_open && !app.video.speed_menu_open);
        app.toggle_video_speed_menu(cx);
        assert!(!app.video.bookmarks.menu_open && app.video.speed_menu_open);
    });
}

// ---- Rendered controls: markers, buttons and the popover. ----

use crate::tests::helpers::{click, keystrokes, render_ui};
use gpui::Modifiers;

type Fixture = (
    super::helpers::TempLibrary,
    std::sync::Arc<lumina_core::LuminaEngine>,
    gpui::Entity<crate::LuminaApp>,
    &'static mut gpui::VisualTestContext,
    MediaId,
);

/// A catalogued item opened in the viewer as a loaded 60 s video, rendered.
fn open_rendered(prefix: &str) -> Fixture {
    let (dir, engine) = seed_library(prefix, 2);
    let mut item = engine.get_item_slice(0..1).remove(0);
    item.media_type = lumina_core::MediaType::Video;
    let id = item.id;
    let cx = Box::leak(Box::new(crate::tests::TestApp::single()));
    let (view, vcx) = app_with_library(cx, engine.clone());
    view.update(vcx, |app, cx| {
        app.open_viewer(item, cx);
        // The file is not a real video: pretend the load succeeded.
        app.video.load_error = None;
        app.video.duration = 60.0;
        app.reload_bookmarks();
        cx.notify();
    });
    render_ui(vcx);
    (dir, engine, view, vcx, id)
}

fn playhead(view: &gpui::Entity<crate::LuminaApp>, vcx: &mut gpui::VisualTestContext) -> f64 {
    view.update(vcx, |app, _| app.video.playback_time)
}

#[core::prelude::v1::test]
fn add_button_adds_a_row_marker_and_catalog_row() {
    let (_dir, engine, view, vcx, id) = open_rendered("bm_add_btn");
    view.update(vcx, |app, _| app.video.playback_time = 30.0);
    click(vcx, "video-bookmark-add");
    assert_eq!(rows(&engine, id)[0].position_ms, 30_000);
    let track = vcx.debug_bounds("video-scrubber").unwrap();
    let marker = vcx.debug_bounds("video-bookmark-marker-0").unwrap();
    let mid = f32::from(track.left()) + f32::from(track.size.width) * 0.5;
    assert!(
        (f32::from(marker.center().x) - mid).abs() < 1.5,
        "a marker at 30 of 60 s sits mid-track"
    );
    click(vcx, "video-bookmarks-button");
    assert!(vcx.debug_bounds("video-bookmark-row-0").is_some());
    assert!(vcx.debug_bounds("video-bookmark-row-1").is_none());
}

#[core::prelude::v1::test]
fn clicking_a_marker_seeks_and_one_past_the_end_draws_at_track_end() {
    let (_dir, engine, view, vcx, id) = open_rendered("bm_marker");
    engine.add_bookmark(id, 15_000).unwrap();
    engine.add_bookmark(id, 90_000).unwrap();
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        cx.notify();
    });
    render_ui(vcx);
    click(vcx, "video-bookmark-marker-0");
    assert!((playhead(&view, vcx) - 15.0).abs() < 0.01, "seeks to 0:15");
    assert!(
        !view.update(vcx, |app, _| app.video.is_scrubbing),
        "a marker press does not start a scrub"
    );
    let track = vcx.debug_bounds("video-scrubber").unwrap();
    let late = vcx.debug_bounds("video-bookmark-marker-1").unwrap();
    assert!(
        (f32::from(late.center().x) - f32::from(track.right())).abs() < 1.5,
        "a bookmark past the duration draws at the track end"
    );
    click(vcx, "video-bookmark-marker-1");
    assert!(
        (playhead(&view, vcx) - 60.0).abs() < 0.01,
        "seeks to the end"
    );
}

#[core::prelude::v1::test]
fn popover_lists_rows_in_time_order_and_shows_the_empty_state() {
    let (_dir, engine, view, vcx, id) = open_rendered("bm_popover");
    click(vcx, "video-bookmarks-button");
    assert!(vcx.debug_bounds("video-bookmarks-popover").is_some());
    assert!(
        vcx.debug_bounds(
            "video-bookmarks-empty-text:No bookmarks yet. Press B to add one at the playhead."
        )
        .is_some(),
        "the empty state names B"
    );
    engine.add_bookmark(id, 40_000).unwrap();
    engine.add_bookmark(id, 5_000).unwrap();
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        cx.notify();
    });
    render_ui(vcx);
    let first = vcx.debug_bounds("video-bookmark-row-0").unwrap();
    let second = vcx.debug_bounds("video-bookmark-row-1").unwrap();
    assert!(first.top() < second.top(), "rows are in ascending time");
    view.update(vcx, |app, _| {
        assert_eq!(app.video.bookmarks.list[0].position_ms, 5_000)
    });
    click(vcx, "video-bookmark-seek-1");
    assert!(
        (playhead(&view, vcx) - 40.0).abs() < 0.01,
        "a row click seeks"
    );
}

#[core::prelude::v1::test]
fn rename_action_saves_the_trimmed_name_and_delete_removes_everywhere() {
    let (_dir, engine, view, vcx, id) = open_rendered("bm_rename");
    engine.add_bookmark(id, 10_000).unwrap();
    engine.add_bookmark(id, 20_000).unwrap();
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        cx.notify();
    });
    render_ui(vcx);
    click(vcx, "video-bookmarks-button");
    click(vcx, "video-bookmark-rename-btn-0");
    assert!(
        vcx.debug_bounds("video-bookmark-rename-0").is_some(),
        "the inline field shows"
    );
    view.update(vcx, |app, _| {
        app.video.bookmarks.rename_buffer = "  Intro  ".into()
    });
    keystrokes(vcx, "enter");
    assert_eq!(rows(&engine, id)[0].name.as_deref(), Some("Intro"));
    assert!(
        vcx.debug_bounds("video-bookmarks-popover").is_some(),
        "the popover stays open after a rename"
    );

    click(vcx, "video-bookmark-delete-0");
    assert_eq!(rows(&engine, id).len(), 1, "the catalog row is gone");
    assert_eq!(rows(&engine, id)[0].position_ms, 20_000);
    assert!(vcx.debug_bounds("video-bookmark-row-1").is_none());
    assert!(vcx.debug_bounds("video-bookmark-marker-1").is_none());
    assert!(vcx.debug_bounds("video-bookmark-marker-0").is_some());
}

#[core::prelude::v1::test]
fn backdrop_click_closes_the_popover_but_not_the_viewer() {
    let (_dir, _engine, view, vcx, _id) = open_rendered("bm_backdrop");
    click(vcx, "video-bookmarks-button");
    assert!(vcx.debug_bounds("video-bookmarks-popover").is_some());
    let controls = vcx.debug_bounds("video-time").unwrap().center();
    vcx.simulate_click(controls, Modifiers::default());
    render_ui(vcx);
    assert!(vcx.debug_bounds("video-bookmarks-popover").is_none());
    view.update(vcx, |app, _| assert!(app.is_fullscreen_viewer));
}

#[core::prelude::v1::test]
fn buttons_are_absent_for_an_unplayable_video() {
    let (_dir, _engine, view, vcx, _id) = open_rendered("bm_unplayable");
    assert!(vcx.debug_bounds("video-bookmark-add").is_some());
    view.update(vcx, |app, cx| {
        app.video.load_error = Some("broken".into());
        app.video.player = None;
        cx.notify();
    });
    render_ui(vcx);
    assert!(vcx.debug_bounds("video-bookmark-add").is_none());
    assert!(vcx.debug_bounds("video-bookmarks-button").is_none());
}

#[core::prelude::v1::test]
fn markers_and_popover_render_in_the_immersive_hud_and_keep_it_up() {
    let (_dir, engine, view, vcx, id) = open_rendered("bm_hud");
    engine.add_bookmark(id, 12_000).unwrap();
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        app.enter_immersive_fullscreen(None, cx);
    });
    render_ui(vcx);
    assert!(vcx.debug_bounds("video-bookmark-marker-0").is_some());
    click(vcx, "video-bookmarks-button");
    assert!(vcx.debug_bounds("video-bookmarks-popover").is_some());
    vcx.executor()
        .advance_clock(crate::app::viewer_actions::HUD_IDLE * 2);
    vcx.run_until_parked();
    render_ui(vcx);
    assert!(
        view.update(vcx, |app, _| app.immersive_hud_visible),
        "an open popover holds the HUD up past the idle time"
    );
    assert!(vcx.debug_bounds("video-bookmarks-popover").is_some());
}

#[core::prelude::v1::test]
fn rename_and_delete_work_on_a_video_that_is_not_loaded() {
    let (_dir, engine, view, vcx, id) = open_session("bookmark_unloaded");
    add_at(&view, vcx, 4.0);
    let row = rows(&engine, id).remove(0);
    // The player moves on; the info panel's cache holds the list.
    view.update(vcx, |app, cx| {
        app.video.item = None;
        app.panel_bookmarks = Some(crate::app::panel_bookmarks::PanelBookmarks {
            id,
            path: std::path::PathBuf::new(),
            list: vec![row.clone()],
        });
        let undo_len = app.undo.undo_stack.len();
        app.begin_bookmark_rename(id, row.id, true, cx);
        app.video.bookmarks.rename_buffer = " Cut ".into();
        app.commit_bookmark_rename(cx);
        assert_eq!(app.undo.undo_stack.len(), undo_len + 1, "one undo entry");
        assert_eq!(
            app.panel_bookmarks.as_ref().unwrap().list[0]
                .name
                .as_deref(),
            Some("Cut")
        );
        app.delete_bookmark(id, row.id, cx);
        assert_eq!(app.undo.undo_stack.len(), undo_len + 2, "one undo entry");
        assert!(app.panel_bookmarks.as_ref().unwrap().list.is_empty());
    });
    assert!(rows(&engine, id).is_empty(), "the catalog reflects both");
}

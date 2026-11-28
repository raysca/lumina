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
        app.begin_bookmark_rename(original.id, cx);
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
    view.update(vcx, |app, cx| app.delete_bookmark(named.id, cx));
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
    view.update(vcx, |app, cx| app.delete_bookmark(row.id, cx));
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
        app.delete_bookmark(row.id, cx);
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

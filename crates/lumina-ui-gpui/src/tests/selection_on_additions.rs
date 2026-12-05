//! Files arriving in the library (an import batch, a download, a file
//! dropped into the folder) shift positions but must not take the selection,
//! the open viewer or an unsaved edit away.

use crate::app::types::UiMessage;
use crate::tests::helpers::{app_with_library, keystrokes, render_ui};
use crate::tests::quick_edit::{edit_library, editing, open_viewer_on};
use lumina_core::{EngineEvent, LuminaEngine, MediaItem, MediaType};

/// Catalogues a copy of `like` as a new file dated after every other item,
/// so it sorts first and moves every row down by one.
fn add_newest(engine: &LuminaEngine, like: &MediaItem) -> Vec<MediaItem> {
    let path = like.path.with_file_name("arrived.jpg");
    std::fs::copy(&like.path, &path).expect("copy the photo");
    let mut item = like.clone();
    item.id = lumina_core::MediaId(0);
    item.file_name = "arrived.jpg".into();
    item.path = path;
    item.timestamp_epoch_ms += 86_400_000;
    engine
        .catalog()
        .insert_or_update_batch(&[item])
        .expect("catalogue the new file")
}

#[core::prelude::v1::test]
fn a_new_file_keeps_the_viewer_and_the_edit_draft_on_the_same_photo() {
    let (_dir, engine, _photos, _) = edit_library("additions_keep_viewer");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    // Rows sort by file date, so the clip may come first; only a photo has
    // an edit draft.
    let (row, first) = view.update(vcx, |app, _| {
        app.get_active_slice(0..4)
            .into_iter()
            .enumerate()
            .find(|(_, item)| item.media_type != MediaType::Video)
            .expect("a photo is listed")
    });
    open_viewer_on(&view, vcx, &engine, first.id);
    view.update(vcx, |app, cx| app.select_item_at(first.clone(), row, cx));
    keystrokes(vcx, "e =");
    assert!(editing(&view, vcx), "the draft is open");

    let added = add_newest(&engine, &first);
    view.update(vcx, |app, cx| {
        // The scan is over: batches from here on are the watcher's or an
        // import's.
        app.grid_state.as_mut().expect("library").is_scanning = false;
        app.handle_ui_message(
            UiMessage::Engine(EngineEvent::BatchDiscovered { items: added }),
            cx,
        );
    });
    render_ui(vcx);

    assert!(
        editing(&view, vcx),
        "an unrelated file arriving must not discard the edit draft"
    );
    view.update(vcx, |app, _| {
        assert!(app.viewer_shown(), "the viewer stays open");
        assert_eq!(
            app.selected_item.as_ref().map(|item| item.id),
            Some(first.id),
            "the viewer still shows the same photo"
        );
        assert_eq!(
            app.selected_index,
            Some(row + 1),
            "the position follows the photo, which moved down one row"
        );
        assert_eq!(
            app.get_active_slice(row + 1..row + 2)
                .first()
                .map(|item| item.id),
            Some(first.id),
            "so the next arrow key starts from the right row"
        );
    });
}

#[core::prelude::v1::test]
fn a_new_file_still_clears_a_multi_selection() {
    let (_dir, engine, _photos, _) = edit_library("additions_multi");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let first = view.update(vcx, |app, cx| {
        let rows = app.get_active_slice(0..2);
        app.select_item_at(rows[0].clone(), 0, cx);
        app.selected_indices = [0, 1].into_iter().collect();
        rows[0].clone()
    });
    let added = add_newest(&engine, &first);
    view.update(vcx, |app, cx| {
        // The scan is over: batches from here on are the watcher's or an
        // import's.
        app.grid_state.as_mut().expect("library").is_scanning = false;
        app.handle_ui_message(
            UiMessage::Engine(EngineEvent::BatchDiscovered { items: added }),
            cx,
        );
        assert!(
            app.selected_indices.is_empty() && app.selected_item.is_none(),
            "positions of a multi-selection cannot be trusted after rows shift, \
             so it is cleared rather than left on other items"
        );
    });
}

#[core::prelude::v1::test]
fn arrows_after_a_file_arrives_step_to_the_true_neighbour() {
    let (_dir, engine, _photos, _) = edit_library("additions_arrows");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let rows = view.update(vcx, |app, _| app.get_active_slice(0..3));
    open_viewer_on(&view, vcx, &engine, rows[0].id);

    // The watcher and imports write on their own threads, so the UI
    // thread's cache is not invalidated by its own write.
    let added = {
        let (engine, first) = (engine.clone(), rows[0].clone());
        std::thread::spawn(move || add_newest(&engine, &first))
            .join()
            .expect("the writer thread finishes")
    };
    view.update(vcx, |app, cx| {
        app.grid_state.as_mut().expect("library").is_scanning = false;
        // The refetch is slow (an import holds the lock): the cached rows
        // keep the old order.
        app.active_view.hold_fetch();
        app.handle_ui_message(
            UiMessage::Engine(EngineEvent::BatchDiscovered { items: added }),
            cx,
        );
    });
    keystrokes(vcx, "right");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.selected_item.as_ref().map(|item| item.id),
            Some(rows[1].id),
            "→ steps to the photo after the shown one, not one row further"
        );
    });
}

#[core::prelude::v1::test]
fn a_finishing_scan_keeps_the_open_photo_and_its_edit_draft() {
    let (_dir, engine, _photos, _) = edit_library("scan_end_keeps_viewer");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let (row, first) = view.update(vcx, |app, _| {
        app.get_active_slice(0..4)
            .into_iter()
            .enumerate()
            .find(|(_, item)| item.media_type != MediaType::Video)
            .expect("a photo is listed")
    });
    open_viewer_on(&view, vcx, &engine, first.id);
    view.update(vcx, |app, cx| app.select_item_at(first.clone(), row, cx));
    keystrokes(vcx, "e =");
    assert!(editing(&view, vcx), "the draft is open");

    // The startup scan (or a rescan) is still running: a file it finds
    // moves the photo down a row, then it finishes.
    let added = add_newest(&engine, &first);
    view.update(vcx, |app, cx| {
        app.grid_state.as_mut().expect("library").is_scanning = true;
        app.handle_ui_message(
            UiMessage::Engine(EngineEvent::BatchDiscovered { items: added }),
            cx,
        );
        let total_items = app.grid_state.as_ref().expect("library").total_count;
        app.handle_ui_message(
            UiMessage::Engine(EngineEvent::ScanComplete { total_items }),
            cx,
        );
    });
    render_ui(vcx);

    assert!(
        editing(&view, vcx),
        "a scan finishing must not discard the edit draft of the open photo"
    );
    view.update(vcx, |app, _| {
        assert!(app.viewer_shown(), "the viewer stays open");
        assert_eq!(
            app.selected_item.as_ref().map(|item| item.id),
            Some(first.id),
            "the viewer still shows the same photo"
        );
        assert_eq!(
            app.selected_index,
            Some(row + 1),
            "the position followed the photo while the scan added a row"
        );
    });
}

#[core::prelude::v1::test]
fn a_file_found_during_a_scan_clears_a_multi_selection() {
    let (_dir, engine, _photos, _) = edit_library("scan_multi");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let first = view.update(vcx, |app, cx| {
        let rows = app.get_active_slice(0..2);
        app.select_item_at(rows[0].clone(), 0, cx);
        app.selected_indices = [0, 1].into_iter().collect();
        rows[0].clone()
    });
    let added = add_newest(&engine, &first);
    view.update(vcx, |app, cx| {
        app.grid_state.as_mut().expect("library").is_scanning = true;
        app.handle_ui_message(
            UiMessage::Engine(EngineEvent::BatchDiscovered { items: added }),
            cx,
        );
        assert!(
            app.selected_indices.is_empty() && app.selected_item.is_none(),
            "rows shifted during a scan, so a multi-selection is cleared \
             rather than left on other items"
        );
    });
}

#[core::prelude::v1::test]
fn another_file_going_away_keeps_the_open_photo() {
    let (_dir, engine, _photos, _) = edit_library("removal_keeps_viewer");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let rows = view.update(vcx, |app, _| app.get_active_slice(0..4));
    let (gone, shown) = (rows[0].clone(), rows[2].clone());
    open_viewer_on(&view, vcx, &engine, shown.id);
    view.update(vcx, |app, cx| app.select_item_at(shown.clone(), 2, cx));
    engine
        .permanently_delete_items(&[gone.id], lumina_core::DeletionTarget::CatalogOnly)
        .expect("catalog delete");
    view.update(vcx, |app, cx| {
        app.handle_ui_message(
            UiMessage::Engine(EngineEvent::ItemsRemoved(vec![gone.id])),
            cx,
        );
        assert!(
            app.viewer_shown(),
            "an unrelated file removed must not close the viewer"
        );
        assert_eq!(
            app.selected_item.as_ref().map(|item| item.id),
            Some(shown.id),
            "the viewer still shows the same item"
        );
        assert_eq!(
            app.selected_index,
            Some(1),
            "the position follows the item, which moved up one row"
        );
    });
}

#[core::prelude::v1::test]
fn a_selection_that_cannot_be_followed_closes_the_viewer_with_it() {
    let (_dir, engine, _photos, _) = edit_library("additions_close_viewer");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let rows = view.update(vcx, |app, _| app.get_active_slice(0..2));
    open_viewer_on(&view, vcx, &engine, rows[0].id);
    let added = add_newest(&engine, &rows[0]);
    view.update(vcx, |app, cx| {
        app.select_item_at(rows[0].clone(), 0, cx);
        // Another row is marked too: its item is unknown once rows shift.
        app.selected_indices = [0, 1].into_iter().collect();
        app.grid_state.as_mut().expect("library").is_scanning = true;
        app.handle_ui_message(
            UiMessage::Engine(EngineEvent::BatchDiscovered { items: added }),
            cx,
        );
        assert!(app.selected_item.is_none(), "the selection is cleared");
        assert!(
            !app.is_fullscreen_viewer,
            "the viewer must not stay open with no item to show"
        );
    });
}

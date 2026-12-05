//! Delete dialog: every delete from the library asks first,
//! with Move to Trash (undoable) preselected.

use crate::tests::helpers::{
    app_with_library, click, focus_app, keystrokes, leak, render_ui, right_click, seed_library,
};
use crate::{DeleteIntent, LuminaApp};
use gpui::{Entity, VisualTestContext};
use lumina_core::{DeletionTarget, MediaItem};

fn first(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext) -> MediaItem {
    keystrokes(vcx, "home");
    view.update(vcx, |app, _| app.selected_item.clone().unwrap())
}

fn target(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext) -> Option<DeletionTarget> {
    view.update(vcx, |app, _| {
        app.delete_confirm_state.as_ref().map(|s| s.target)
    })
}

#[core::prelude::v1::test]
fn backspace_asks_first_then_enter_moves_to_recently_deleted() {
    let (_dir, engine) = seed_library("del_backspace", 3);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let item = first(&view, vcx);

    keystrokes(vcx, "backspace");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let st = app
            .delete_confirm_state
            .as_ref()
            .expect("⌫ opens the dialog");
        assert_eq!(st.intent, DeleteIntent::LibrarySelection);
        assert_eq!(
            st.target,
            DeletionTarget::SystemTrash,
            "Move to Trash is preselected"
        );
        assert_eq!((st.photos, st.videos), (1, 0));
    });
    assert!(
        !engine.get_item_by_id(item.id).unwrap().is_trashed,
        "nothing is trashed until the dialog is confirmed"
    );
    for selector in [
        "delete-title",
        "delete-summary",
        "opt-system-trash",
        "delete-more-options-btn",
        "cancel-delete-btn",
        "confirm-delete-btn",
        "delete-hint",
    ] {
        assert!(
            vcx.debug_bounds(selector).is_some(),
            "{selector} must render"
        );
    }
    assert!(
        vcx.debug_bounds("opt-catalog-only").is_none()
            && vcx.debug_bounds("opt-disk-permanent").is_none(),
        "secondary removal options stay collapsed until expanded"
    );
    let dialog = vcx.debug_bounds("delete-confirm-dialog").unwrap();
    let confirm = vcx.debug_bounds("confirm-delete-btn").unwrap();
    let cancel = vcx.debug_bounds("cancel-delete-btn").unwrap();
    assert!(
        cancel.right() <= confirm.left() && f32::from(dialog.right() - confirm.right()) < 24.0,
        "Cancel then the primary button, right-aligned: {cancel:?} {confirm:?} {dialog:?}"
    );

    keystrokes(vcx, "enter");
    view.update(vcx, |app, _| {
        assert!(app.delete_confirm_state.is_none(), "↵ confirms and closes");
        assert!(app.error_message.is_none());
    });
    assert!(
        engine.get_item_by_id(item.id).unwrap().is_trashed,
        "Move to Trash from the library is Lumina's soft trash"
    );
    assert!(item.path.exists(), "the file stays on disk");
}

#[core::prelude::v1::test]
fn escape_and_cancel_close_without_changes() {
    let (_dir, engine) = seed_library("del_cancel", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let item = first(&view, vcx);

    keystrokes(vcx, "backspace escape");
    assert!(target(&view, vcx).is_none(), "Esc cancels");
    keystrokes(vcx, "backspace");
    render_ui(vcx);
    click(vcx, "cancel-delete-btn");
    assert!(target(&view, vcx).is_none(), "Cancel closes");
    assert!(!engine.get_item_by_id(item.id).unwrap().is_trashed);
}

/// Regression: the grid's right-click menu let keys through, so ⌘⌫ or an
/// arrow changed or deleted the items it was about to act on.
#[core::prelude::v1::test]
fn an_open_grid_menu_absorbs_keys_until_escape() {
    let (_dir, engine) = seed_library("del_menu_keys", 3);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let item = first(&view, vcx);
    right_click(vcx, leak(format!("media-card-{}", item.id.0)));
    render_ui(vcx);
    let selected = view.update(vcx, |app, _| {
        assert!(app.context_menu_state.is_some(), "the menu is open");
        app.selected_item.as_ref().map(|i| i.id)
    });

    keystrokes(vcx, "secondary-backspace down f");

    assert!(
        target(&view, vcx).is_none(),
        "⌘⌫ does not open Delete under a menu"
    );
    view.update(vcx, |app, _| {
        assert_eq!(
            app.selected_item.as_ref().map(|i| i.id),
            selected,
            "↓ does not move the selection the menu acts on"
        );
        assert!(app.context_menu_state.is_some(), "the menu stays open");
    });
    assert!(
        !engine.get_item_by_id(item.id).unwrap().is_favorite,
        "F does not favorite under a menu"
    );

    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| {
        assert!(app.context_menu_state.is_none(), "Escape closes the menu")
    });
}

#[core::prelude::v1::test]
fn context_menu_opens_dialog_and_remove_from_library_keeps_the_file() {
    let (_dir, engine) = seed_library("del_menu", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let item = first(&view, vcx);

    right_click(vcx, leak(format!("media-card-{}", item.id.0)));
    render_ui(vcx);
    click(vcx, "trash-menu-btn");
    render_ui(vcx);
    assert!(target(&view, vcx).is_some(), "Delete… opens the dialog");

    keystrokes(vcx, "down");
    assert_eq!(
        target(&view, vcx),
        Some(DeletionTarget::CatalogOnly),
        "↓ picks the next option"
    );
    keystrokes(vcx, "up up");
    assert_eq!(
        target(&view, vcx),
        Some(DeletionTarget::SystemTrash),
        "↑ stops at the first"
    );
    click(vcx, "opt-catalog-only");
    click(vcx, "confirm-delete-btn");

    assert!(target(&view, vcx).is_none());
    assert!(
        engine.get_item_by_id(item.id).is_none(),
        "Remove from Library drops the catalog row"
    );
    assert!(item.path.exists(), "…and keeps the file on disk");
}

#[core::prelude::v1::test]
fn permanent_delete_needs_the_acknowledgement() {
    let (_dir, engine) = seed_library("del_permanent", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let item = first(&view, vcx);

    keystrokes(vcx, "backspace down down");
    assert_eq!(target(&view, vcx), Some(DeletionTarget::PermanentDisk));
    render_ui(vcx);
    assert!(vcx.debug_bounds("delete-permanent-ack-row").is_some());

    keystrokes(vcx, "enter");
    assert!(
        target(&view, vcx).is_some(),
        "↵ without the acknowledgement must not delete or close"
    );
    assert!(item.path.exists());

    keystrokes(vcx, "space enter");
    assert!(target(&view, vcx).is_none());
    assert!(engine.get_item_by_id(item.id).is_none());
    assert!(!item.path.exists(), "Delete permanently removes the file");
}

#[core::prelude::v1::test]
fn dock_delete_asks_for_the_whole_selection() {
    let (_dir, engine) = seed_library("del_dock", 3);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    keystrokes(vcx, "home secondary-a");
    render_ui(vcx);
    focus_app(vcx, &view);
    click(vcx, "batch-trash-dock-btn");
    view.update(vcx, |app, _| {
        let st = app
            .delete_confirm_state
            .as_ref()
            .expect("dock Delete opens the dialog");
        assert_eq!(st.item_count, 3, "the dialog covers every selected item");
        assert_eq!(st.preview_ids.len(), 3, "up to three header thumbnails");
    });
    keystrokes(vcx, "enter");
    view.update(vcx, |app, _| assert_eq!(app.get_active_count(), 0));
}

#[core::prelude::v1::test]
fn single_delete_moves_to_the_next_item_and_undoes() {
    let (_dir, engine) = seed_library("del_next", 3);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let item = first(&view, vcx);

    keystrokes(vcx, "backspace enter");
    view.update(vcx, |app, _| {
        let next = app
            .selected_item
            .as_ref()
            .expect("selection stays on the grid");
        assert_ne!(next.id, item.id, "⌫↵ selects the next item for the next ⌫");
        assert_eq!(app.selected_index, Some(0));
    });
    keystrokes(vcx, "secondary-z");
    assert!(
        !engine.get_item_by_id(item.id).unwrap().is_trashed,
        "⌘Z restores a library delete"
    );
}

#[core::prelude::v1::test]
fn trash_view_keeps_the_macos_trash_meaning() {
    let (_dir, engine) = seed_library("del_trash_view", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let item = first(&view, vcx);
    engine.set_trashed(item.id, true).unwrap();
    view.update(vcx, |app, cx| {
        app.refresh_album_counts();
        app.select_album(crate::AlbumSelection::Trash, cx)
    });
    render_ui(vcx);
    view.update(vcx, |app, cx| app.select_index(0, cx));
    keystrokes(vcx, "backspace");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let st = app.delete_confirm_state.as_ref().expect("⌫ in Trash asks");
        assert_eq!(st.intent, DeleteIntent::DeleteSelected);
    });
    assert!(
        vcx.debug_bounds("delete-hint").is_none(),
        "the Recently Deleted hint is for library deletes only"
    );
    // ponytail: not confirmed here, it would move a file to the real ~/.Trash.
    keystrokes(vcx, "escape");
}

#[core::prelude::v1::test]
fn move_to_trash_takes_the_items_the_dialog_named_not_the_current_positions() {
    let (_dir, engine) = seed_library("del_named_items", 4);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let rows = view.update(vcx, |app, cx| {
        let rows = app.get_active_slice(0..4);
        app.select_item_at(rows[0].clone(), 0, cx);
        app.selected_indices = [0, 1].into_iter().collect();
        app.prompt_delete_selected(cx);
        // Rows arrive while the dialog is open (a scan, the watcher): the
        // marked positions now name the other two photos.
        app.select_item_at(rows[2].clone(), 2, cx);
        app.selected_indices = [2, 3].into_iter().collect();
        app.execute_confirmed_deletion(cx);
        rows
    });
    let trashed: Vec<bool> = rows
        .iter()
        .map(|row| engine.get_item_by_id(row.id).unwrap().is_trashed)
        .collect();
    assert_eq!(
        trashed,
        [true, true, false, false],
        "Move to Trash must trash the two items the dialog showed, whatever the grid has selected by then"
    );
}

#[core::prelude::v1::test]
fn move_to_trash_still_works_when_the_selection_was_cleared_under_the_dialog() {
    let (_dir, engine) = seed_library("del_cleared_selection", 3);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let rows = view.update(vcx, |app, cx| {
        let rows = app.get_active_slice(0..3);
        app.select_item_at(rows[0].clone(), 0, cx);
        app.selected_indices = [0, 1].into_iter().collect();
        app.prompt_delete_selected(cx);
        // A watcher batch clears a multi-selection while the dialog is open.
        app.clear_selection(cx);
        app.execute_confirmed_deletion(cx);
        rows
    });
    let trashed: Vec<bool> = rows
        .iter()
        .map(|row| engine.get_item_by_id(row.id).unwrap().is_trashed)
        .collect();
    assert_eq!(
        trashed,
        [true, true, false],
        "confirming must trash the items the dialog showed, not silently do nothing"
    );
}

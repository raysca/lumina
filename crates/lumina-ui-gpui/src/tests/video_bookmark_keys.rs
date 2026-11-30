//! Keyboard paths for video bookmarks: B, `[`/`]`, Shift+`[`/`]`, the
//! popover's keys, rename absorption, undo/redo and the palette commands.

use crate::app::command_palette::CommandId;
use crate::tests::helpers::{app_with_library, focus_app, keystrokes, render_ui, seed_library};
use lumina_core::{Bookmark, MediaId};

type Fixture = (
    super::helpers::TempLibrary,
    std::sync::Arc<lumina_core::LuminaEngine>,
    gpui::Entity<crate::LuminaApp>,
    &'static mut gpui::VisualTestContext,
    Vec<MediaId>,
);

/// The first of three items opened in the viewer, as a loaded 60 s video when
/// `video` is set, otherwise as the photo it is.
fn open(prefix: &str, video: bool) -> Fixture {
    let (dir, engine) = seed_library(prefix, 3);
    let items = engine.get_item_slice(0..3);
    let ids: Vec<MediaId> = items.iter().map(|i| i.id).collect();
    let mut item = items[0].clone();
    if video {
        item.media_type = lumina_core::MediaType::Video;
    }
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
    focus_app(vcx, &view);
    render_ui(vcx);
    (dir, engine, view, vcx, ids)
}

fn rows(engine: &lumina_core::LuminaEngine, id: MediaId) -> Vec<Bookmark> {
    engine.bookmarks_for(id).unwrap()
}

fn shown(view: &gpui::Entity<crate::LuminaApp>, vcx: &mut gpui::VisualTestContext) -> MediaId {
    view.update(vcx, |app, _| app.selected_item.as_ref().unwrap().id)
}

fn playhead(view: &gpui::Entity<crate::LuminaApp>, vcx: &mut gpui::VisualTestContext) -> f64 {
    view.update(vcx, |app, _| app.video.playback_time)
}

fn set_playhead(view: &gpui::Entity<crate::LuminaApp>, vcx: &mut gpui::VisualTestContext, s: f64) {
    view.update(vcx, |app, _| app.video.playback_time = s);
}

fn seed_marks(engine: &lumina_core::LuminaEngine, id: MediaId, secs: &[i64]) {
    for s in secs {
        engine.add_bookmark(id, s * 1000).unwrap();
    }
}

#[core::prelude::v1::test]
fn b_adds_once_per_millisecond_and_not_on_a_photo() {
    let (_dir, engine, view, vcx, ids) = open("bmk_b", true);
    set_playhead(&view, vcx, 10.0);
    keystrokes(vcx, "b");
    assert_eq!(rows(&engine, ids[0]).len(), 1);
    assert_eq!(rows(&engine, ids[0])[0].position_ms, 10_000);
    keystrokes(vcx, "b");
    assert_eq!(rows(&engine, ids[0]).len(), 1, "same time adds nothing");

    let (_dir, engine, _view, vcx, ids) = open("bmk_b_photo", false);
    keystrokes(vcx, "b");
    assert!(rows(&engine, ids[0]).is_empty(), "no bookmarks on a photo");
}

#[core::prelude::v1::test]
fn brackets_jump_bookmarks_and_stay_put_when_none() {
    let (_dir, engine, view, vcx, ids) = open("bmk_jump", true);
    seed_marks(&engine, ids[0], &[10, 20]);
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        cx.notify();
    });
    set_playhead(&view, vcx, 5.0);
    keystrokes(vcx, "]");
    assert_eq!(playhead(&view, vcx), 10.0);
    keystrokes(vcx, "]");
    assert_eq!(playhead(&view, vcx), 20.0);
    keystrokes(vcx, "]");
    assert_eq!(playhead(&view, vcx), 20.0, "none ahead: playhead stays");
    assert_eq!(shown(&view, vcx), ids[0], "and the item does not change");
    keystrokes(vcx, "[");
    assert_eq!(playhead(&view, vcx), 10.0);
    keystrokes(vcx, "[");
    assert_eq!(playhead(&view, vcx), 10.0, "none behind: playhead stays");
    assert_eq!(shown(&view, vcx), ids[0]);
}

#[core::prelude::v1::test]
fn option_arrows_still_jump_chapters() {
    let (_dir, _engine, view, vcx, _ids) = open("bmk_chapters", true);
    view.update(vcx, |app, _| {
        app.video.tracks.chapters = vec![(0.0, "A".into()), (20.0, "B".into()), (40.0, "C".into())];
    });
    set_playhead(&view, vcx, 5.0);
    keystrokes(vcx, "alt-right");
    assert_eq!(playhead(&view, vcx), 20.0);
    keystrokes(vcx, "alt-left");
    assert_eq!(playhead(&view, vcx), 0.0);
}

#[core::prelude::v1::test]
fn brackets_move_items_on_a_photo() {
    let (_dir, _engine, view, vcx, ids) = open("bmk_photo_nav", false);
    keystrokes(vcx, "]");
    assert_eq!(shown(&view, vcx), ids[1]);
    keystrokes(vcx, "[");
    assert_eq!(shown(&view, vcx), ids[0]);
}

#[core::prelude::v1::test]
fn shift_brackets_move_items_on_a_playable_video_in_both_key_forms() {
    let (_dir, _engine, view, vcx, ids) = open("bmk_shift_nav", true);
    keystrokes(vcx, "shift-]");
    assert_eq!(shown(&view, vcx), ids[1], "shift with the base key");
    keystrokes(vcx, "shift-[");
    assert_eq!(shown(&view, vcx), ids[0]);
    keystrokes(vcx, "}");
    assert_eq!(shown(&view, vcx), ids[1], "the shifted character");
    keystrokes(vcx, "{");
    assert_eq!(shown(&view, vcx), ids[0]);
}

#[core::prelude::v1::test]
fn popover_keys_move_focus_seek_and_close_only_the_popover() {
    let (_dir, engine, view, vcx, ids) = open("bmk_popover", true);
    seed_marks(&engine, ids[0], &[10, 20, 30]);
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        app.toggle_bookmarks_menu(cx);
    });
    render_ui(vcx);
    let volume = view.update(vcx, |app, _| app.video.volume);
    keystrokes(vcx, "down");
    keystrokes(vcx, "down");
    view.update(vcx, |app, _| {
        assert_eq!(app.video.bookmarks.focused, Some(1));
        assert_eq!(app.video.volume, volume, "↓ must not change the volume");
    });
    keystrokes(vcx, "up");
    view.update(vcx, |app, _| {
        assert_eq!(app.video.bookmarks.focused, Some(0))
    });
    keystrokes(vcx, "down");
    keystrokes(vcx, "enter");
    assert_eq!(playhead(&view, vcx), 20.0, "Enter seeks to the focused row");
    view.update(vcx, |app, _| {
        assert!(app.is_fullscreen_viewer, "Enter must not close the viewer");
        assert!(app.video.bookmarks.menu_open);
    });
    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| {
        assert!(!app.video.bookmarks.menu_open, "Esc closes the popover");
        assert!(app.is_fullscreen_viewer, "but not the viewer");
    });
}

#[core::prelude::v1::test]
fn delete_and_backspace_remove_only_the_focused_bookmark() {
    let (_dir, engine, view, vcx, ids) = open("bmk_delete", true);
    seed_marks(&engine, ids[0], &[10, 20, 30]);
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        app.toggle_bookmarks_menu(cx);
    });
    keystrokes(vcx, "down");
    keystrokes(vcx, "delete");
    let left: Vec<i64> = rows(&engine, ids[0])
        .iter()
        .map(|b| b.position_ms)
        .collect();
    assert_eq!(left, vec![20_000, 30_000]);
    keystrokes(vcx, "backspace");
    assert_eq!(rows(&engine, ids[0]).len(), 1, "Backspace deletes too");
    let item = engine.get_item_by_id(ids[0]).unwrap();
    assert!(!item.is_trashed, "the video must not move to the Trash");
    view.update(vcx, |app, _| assert!(app.is_fullscreen_viewer));
}

#[core::prelude::v1::test]
fn typing_in_the_rename_field_leaves_playback_and_selection_alone() {
    let (_dir, engine, view, vcx, ids) = open("bmk_rename_keys", true);
    seed_marks(&engine, ids[0], &[10]);
    set_playhead(&view, vcx, 3.0);
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        let id = app.video.bookmarks.list[0].id;
        app.toggle_bookmarks_menu(cx);
        app.begin_bookmark_rename(ids[0], id, false, cx);
    });
    render_ui(vcx);
    for k in ["k", "j", "[", "space"] {
        keystrokes(vcx, k);
    }
    assert_eq!(playhead(&view, vcx), 3.0, "no seek");
    assert_eq!(shown(&view, vcx), ids[0], "no item change");
    view.update(vcx, |app, _| {
        assert!(app.video.bookmarks.renaming.is_some());
        assert!(app.is_fullscreen_viewer);
    });
}

#[core::prelude::v1::test]
fn cmd_z_and_cmd_shift_z_undo_and_redo_an_add() {
    let (_dir, engine, view, vcx, ids) = open("bmk_undo_keys", true);
    set_playhead(&view, vcx, 8.0);
    keystrokes(vcx, "b");
    assert_eq!(rows(&engine, ids[0]).len(), 1);
    keystrokes(vcx, "cmd-z");
    assert!(rows(&engine, ids[0]).is_empty(), "⌘Z removes it");
    keystrokes(vcx, "cmd-shift-z");
    assert_eq!(rows(&engine, ids[0]).len(), 1, "⇧⌘Z restores it");
}

#[core::prelude::v1::test]
fn palette_commands_run_and_hide_when_not_applicable() {
    const BOOKMARK: [CommandId; 4] = [
        CommandId::AddBookmark,
        CommandId::ShowBookmarks,
        CommandId::PreviousBookmark,
        CommandId::NextBookmark,
    ];
    let (_dir, engine, view, vcx, ids) = open("bmk_palette", true);
    seed_marks(&engine, ids[0], &[10, 20]);
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        for id in BOOKMARK
            .into_iter()
            .chain([CommandId::PreviousItem, CommandId::NextItem])
        {
            assert!(
                app.command_applies(id),
                "{id:?} applies to a playable video"
            );
        }
        app.video.playback_time = 15.0;
        app.execute_command(CommandId::NextBookmark, cx);
        assert_eq!(app.video.playback_time, 20.0);
        app.execute_command(CommandId::PreviousBookmark, cx);
        assert_eq!(app.video.playback_time, 10.0);
        app.video.playback_time = 12.0;
        app.execute_command(CommandId::AddBookmark, cx);
        app.execute_command(CommandId::ShowBookmarks, cx);
        assert!(app.video.bookmarks.menu_open);
        app.close_bookmarks_menu();
        app.execute_command(CommandId::NextItem, cx);
    });
    assert_eq!(rows(&engine, ids[0]).len(), 3, "Add Bookmark wrote a row");
    assert_eq!(shown(&view, vcx), ids[1], "Next Item moved");
    view.update(vcx, |app, cx| {
        app.execute_command(CommandId::PreviousItem, cx);
    });
    assert_eq!(shown(&view, vcx), ids[0], "Previous Item moved back");

    // A photo: item commands only; and nothing with the viewer closed.
    let (_dir, _engine, view, vcx, _ids) = open("bmk_palette_photo", false);
    view.update(vcx, |app, cx| {
        for id in BOOKMARK {
            assert!(!app.command_applies(id), "{id:?} hidden on a photo");
        }
        assert!(app.command_applies(CommandId::NextItem));
        app.close_viewer(cx);
        for id in BOOKMARK
            .into_iter()
            .chain([CommandId::PreviousItem, CommandId::NextItem])
        {
            assert!(!app.command_applies(id), "{id:?} hidden outside the viewer");
        }
    });
}

#[core::prelude::v1::test]
fn immersive_info_drawer_does_not_overlap_transport() {
    let (_dir, engine, view, vcx, ids) = open("bmk_immersive_drawer", true);
    seed_marks(&engine, ids[0], &[5]);
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        app.inspector_open = true;
        app.enter_immersive_fullscreen(None, cx);
    });
    render_ui(vcx);

    let transport = vcx
        .debug_bounds("viewer-hud-transport")
        .expect("immersive video transport renders");
    let drawer = vcx
        .debug_bounds("viewer-info-drawer")
        .expect("immersive info drawer renders");
    assert!(
        transport.right() <= drawer.left(),
        "transport ({transport:?}) must stay left of info drawer ({drawer:?})"
    );

    crate::tests::helpers::click(vcx, "video-bookmarks-button");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(
            app.video.bookmarks.menu_open,
            "bookmarks button must remain clickable beside the immersive info drawer"
        );
    });
}

#[core::prelude::v1::test]
fn bookmarks_popover_absorbs_viewer_keys_and_stage_click_dismisses() {
    let (_dir, engine, view, vcx, ids) = open("bmk_popover_absorb", true);
    seed_marks(&engine, ids[0], &[5, 25]);
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        app.video.playback_time = 10.0;
        app.toggle_bookmarks_menu(cx);
    });
    render_ui(vcx);

    let inspector_before = view.update(vcx, |app, _| app.inspector_open);
    for k in [
        "space",
        "shift-enter",
        "right",
        "b",
        "0",
        "p",
        "l",
        "]",
        "i",
    ] {
        keystrokes(vcx, k);
    }
    view.update(vcx, |app, _| {
        assert!(app.is_fullscreen_viewer, "popover must absorb shift-enter");
        assert!(app.video.bookmarks.menu_open, "popover stays open");
        assert!(!app.video.is_playing, "popover must absorb space");
        assert_eq!(app.video.playback_time, 10.0, "popover must absorb ]");
        assert_eq!(
            app.inspector_open, inspector_before,
            "popover must absorb i"
        );
        assert_eq!(
            app.selected_item.as_ref().map(|i| i.id),
            Some(ids[0]),
            "popover must absorb right arrow"
        );
        assert_eq!(rows(&engine, ids[0]).len(), 2, "popover must absorb b");
        assert!(app.item_ratings.is_empty(), "popover must absorb 0");
        assert!(app.item_flags.is_empty(), "popover must absorb p");
    });

    // Clicking a button behind `viewer-menu-dismiss` (such as `viewer-back` in
    // `docked_top`) must dismiss the popover without activating the button.
    let back = vcx
        .debug_bounds("viewer-back")
        .expect("Back button renders");
    vcx.simulate_click(back.center(), gpui::Modifiers::default());
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(
            !app.video.bookmarks.menu_open,
            "clicking the stage outside the transport bar must dismiss the popover"
        );
        assert!(
            app.is_fullscreen_viewer,
            "dismissing click must be occluded and not click viewer-back beneath"
        );
    });
}

#[core::prelude::v1::test]
fn closing_viewer_clears_bookmark_rename_so_keys_are_not_trapped() {
    let (_dir, engine, view, vcx, ids) = open("bmk_close_rename", true);
    seed_marks(&engine, ids[0], &[5]);
    let bm_id = rows(&engine, ids[0])[0].id;
    view.update(vcx, |app, cx| {
        app.reload_bookmarks();
        app.toggle_bookmarks_menu(cx);
        app.begin_bookmark_rename(ids[0], bm_id, false, cx);
        assert!(app.video.bookmarks.renaming.is_some());
        app.close_viewer(cx);
    });
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(
            app.video.bookmarks.renaming.is_none() && !app.video.bookmarks.menu_open,
            "closing the viewer must clear bookmark rename and popover state"
        );
    });
    keystrokes(vcx, "right");
    assert_eq!(
        shown(&view, vcx),
        ids[1],
        "grid keyboard navigation must work after closing viewer"
    );
}

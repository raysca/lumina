//! Custom video thumbnail actions: transport button, ⇧⌘T shortcut, Command
//! Palette set/reset, grid cache eviction, and undo/redo.

use crate::app::command_palette::CommandId;
use crate::tests::helpers::{
    app_with_library, click, focus_app, keystrokes, render_ui, seed_library,
};
use lumina_core::{MediaId, MediaType};

type Fixture = (
    super::helpers::TempLibrary,
    std::sync::Arc<lumina_core::LuminaEngine>,
    gpui::Entity<crate::LuminaApp>,
    &'static mut gpui::VisualTestContext,
    Vec<MediaId>,
);

fn open_viewer_fixture(prefix: &str, video: bool) -> Fixture {
    let (dir, engine) = seed_library(prefix, 2);
    let items = engine.get_item_slice(0..2);
    let ids: Vec<MediaId> = items.iter().map(|i| i.id).collect();
    let mut item = items[0].clone();
    if video {
        item.media_type = MediaType::Video;
    }
    let cx = Box::leak(Box::new(crate::tests::TestApp::single()));
    let (view, vcx) = app_with_library(cx, engine.clone());
    view.update(vcx, |app, cx| {
        app.open_viewer(item, cx);
        app.video.load_error = None;
        app.video.duration = 60.0;
        cx.notify();
    });
    focus_app(vcx, &view);
    render_ui(vcx);
    (dir, engine, view, vcx, ids)
}

#[core::prelude::v1::test]
fn transport_button_sets_poster_evicts_grid_cache_and_shows_toast() {
    let (_dir, engine, view, vcx, ids) = open_viewer_fixture("poster_button", true);
    let id = ids[0];

    // Seed a cached grid texture AND an open viewer_image for `id` so we can
    // prove set_video_poster evicts the grid cache without blanking the viewer.
    let img = crate::bridge::frame_to_gpui_image(lumina_core::DecodedFrame {
        id,
        width: 2,
        height: 2,
        format: lumina_core::PixelFormat::Rgba8,
        data: vec![255; 16],
    })
    .expect("test frame converts");
    view.update(vcx, |app, _| {
        app.set_viewer_image(Some(img.clone()));
        app.grid_state
            .as_ref()
            .unwrap()
            .texture_cache
            .lock()
            .put(id, crate::views::grid::CachedThumb::new(320, img));
        app.video.playback_time = 14.25;
    });
    render_ui(vcx);

    assert!(
        vcx.debug_bounds("video-set-thumbnail").is_some(),
        "transport bar renders video-set-thumbnail button for playable video"
    );
    click(vcx, "video-set-thumbnail");

    assert_eq!(engine.video_poster_ms(id).unwrap(), Some(14_250));
    view.update(vcx, |app, _| {
        assert!(
            app.grid_state
                .as_ref()
                .unwrap()
                .texture_cache
                .lock()
                .peek(&id)
                .is_none(),
            "setting custom thumbnail must evict stale cached grid texture"
        );
        assert!(
            app.viewer_image.is_some(),
            "setting custom thumbnail must not blank the active viewer frame"
        );
        assert!(app.toast.is_visible(), "shows undo toast");
        assert_eq!(app.undo.undo_stack.len(), 1, "records undo entry");
    });
}

#[core::prelude::v1::test]
fn shortcut_and_palette_set_reset_and_undo_video_poster() {
    let (_dir, engine, view, vcx, ids) = open_viewer_fixture("poster_keys", true);
    let id = ids[0];

    view.update(vcx, |app, _| {
        app.video.playback_time = 5.0;
        assert!(app.command_applies(CommandId::SetVideoThumbnail));
        assert!(app.command_applies(CommandId::ResetVideoThumbnail));
    });

    // Cmd+Shift+T sets poster at 5s.
    keystrokes(vcx, "cmd-shift-t");
    assert_eq!(engine.video_poster_ms(id).unwrap(), Some(5_000));

    // Update to 22s, then undo back to 5s, undo back to None, redo to 5s.
    view.update(vcx, |app, _| app.video.playback_time = 22.0);
    keystrokes(vcx, "cmd-shift-t");
    assert_eq!(engine.video_poster_ms(id).unwrap(), Some(22_000));

    keystrokes(vcx, "cmd-z");
    assert_eq!(engine.video_poster_ms(id).unwrap(), Some(5_000));
    keystrokes(vcx, "cmd-z");
    assert_eq!(engine.video_poster_ms(id).unwrap(), None);
    keystrokes(vcx, "cmd-shift-z");
    assert_eq!(engine.video_poster_ms(id).unwrap(), Some(5_000));

    // Reset via Command Palette, then undo/redo the reset.
    view.update(vcx, |app, cx| {
        app.execute_command(CommandId::ResetVideoThumbnail, cx);
    });
    assert_eq!(engine.video_poster_ms(id).unwrap(), None);

    keystrokes(vcx, "cmd-z");
    assert_eq!(engine.video_poster_ms(id).unwrap(), Some(5_000));
    keystrokes(vcx, "cmd-shift-z");
    assert_eq!(engine.video_poster_ms(id).unwrap(), None);

    // Repeating reset when already default adds no undo entry and leaves None.
    let undo_len = view.update(vcx, |app, _| app.undo.undo_stack.len());
    view.update(vcx, |app, cx| {
        app.execute_command(CommandId::ResetVideoThumbnail, cx);
    });
    view.update(vcx, |app, _| {
        assert_eq!(app.undo.undo_stack.len(), undo_len);
    });
}

#[core::prelude::v1::test]
fn set_thumbnail_ignored_on_photo_pip_or_unplayable_video() {
    let (_dir, engine, view, vcx, ids) = open_viewer_fixture("poster_guards", false);
    view.update(vcx, |app, _| {
        assert!(!app.command_applies(CommandId::SetVideoThumbnail));
        assert!(!app.command_applies(CommandId::ResetVideoThumbnail));
    });
    keystrokes(vcx, "cmd-shift-t");
    assert_eq!(engine.video_poster_ms(ids[0]).unwrap(), None);

    // Unplayable video cannot set thumbnail and hides transport button.
    let (_dir2, engine2, view2, vcx2, ids2) = open_viewer_fixture("poster_unplayable", true);
    view2.update(vcx2, |app, cx| {
        app.video.load_error = Some("failed".to_string());
        cx.notify();
    });
    render_ui(vcx2);
    assert!(vcx2.debug_bounds("video-set-thumbnail").is_none());
    keystrokes(vcx2, "cmd-shift-t");
    assert_eq!(engine2.video_poster_ms(ids2[0]).unwrap(), None);

    // While PiP owns a video and a photo is open in the fullscreen viewer,
    // neither SetVideoThumbnail nor ResetVideoThumbnail applies or mutates the PiP video.
    let (_dir3, engine3, view3, vcx3, ids3) = open_viewer_fixture("poster_pip", false);
    let pip_item = engine3.get_item_slice(1..2).remove(0);
    let pip_id = pip_item.id;
    engine3.set_video_poster(pip_id, 3_000).unwrap();
    view3.update(vcx3, |app, cx| {
        let mut pip_video = pip_item;
        pip_video.media_type = MediaType::Video;
        app.video.item = Some(pip_video);
        app.video.in_pip = true;
        app.video.load_error = None;
        app.video.duration = 60.0;
        cx.notify();
    });
    render_ui(vcx3);
    view3.update(vcx3, |app, cx| {
        assert!(!app.command_applies(CommandId::SetVideoThumbnail));
        assert!(!app.command_applies(CommandId::ResetVideoThumbnail));
        app.set_video_thumbnail_at_playhead(cx);
        app.reset_video_thumbnail(cx);
    });
    keystrokes(vcx3, "cmd-shift-t");
    assert_eq!(engine3.video_poster_ms(ids3[0]).unwrap(), None);
    assert_eq!(engine3.video_poster_ms(pip_id).unwrap(), Some(3_000));
}

//! Motion: the touched mark pops, fresh thumbnails fade, fading-in
//! overlays stay fully usable, and closed ones fade out without taking
//! input.

use crate::tests::helpers::{
    app_with_library, click, keystrokes, render_ui, seed_library, seed_library_undecodable,
};

#[core::prelude::v1::test]
fn clicking_an_inspector_star_pops_that_star_only() {
    crate::motion::REDUCE_MOTION.with(|on| on.set(false));
    let (_dir, engine) = seed_library("motion_star", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    keystrokes(vcx, "home");
    view.update(vcx, |app, cx| {
        app.inspector_open = true;
        cx.notify();
    });
    render_ui(vcx);
    click(vcx, "inspector-star-4");
    // The popping star still renders and lays out.
    render_ui(vcx);
    assert!(vcx.debug_bounds("inspector-star-4").is_some());
    view.update(vcx, |app, _| {
        let id = app.selected_item.as_ref().map(|item| item.id);
        let (star, _) = app.mark_pop.star(id).expect("the clicked star pops");
        assert_eq!(star, 4, "only the star that was clicked");
    });
}

#[core::prelude::v1::test]
fn only_a_just_decoded_thumbnail_fades_in() {
    let (_dir, engine) = seed_library_undecodable("motion_thumb", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    let (fresh, cached) = (lumina_core::MediaId(1), lumina_core::MediaId(2));
    view.update(vcx, |app, cx| {
        app.handle_ui_message(
            crate::UiMessage::ThumbnailLoaded {
                id: fresh,
                generation: app.library_generation,
                frame: super::helpers::tiny_decoded_frame(fresh),
                requested_size: crate::views::grid::THUMBNAIL_SIZE_MAX,
            },
            cx,
        );
        let state = app.grid_state.as_ref().expect("a library is open");
        assert!(
            state.thumb_is_fresh(fresh),
            "a thumbnail that just arrived fades"
        );
        assert!(
            !state.thumb_is_fresh(cached),
            "a cached thumbnail scrolled back into view appears at once"
        );
        let decoded = crate::motion::THUMB_IN * 2;
        for at in state.fresh_thumbs.lock().values_mut() {
            *at -= decoded;
        }
        assert!(
            !state.thumb_is_fresh(fresh),
            "once its fade is over the thumbnail is no longer fresh"
        );
    });
}

#[core::prelude::v1::test]
fn a_fading_palette_and_toast_work_mid_animation() {
    crate::motion::REDUCE_MOTION.with(|on| on.set(false));
    let (_dir, engine) = seed_library("motion_overlays", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    keystrokes(vcx, "secondary-k");
    assert!(
        vcx.debug_bounds("command-palette").is_some(),
        "the palette lays out while it fades in"
    );
    keystrokes(vcx, "escape");
    view.update(vcx, |app, cx| app.show_toast("Saved", cx));
    render_ui(vcx);
    click(vcx, "toast-dismiss");
    view.update(vcx, |app, _| {
        assert!(app.toast.current().is_none(), "a rising toast takes clicks")
    });
}

#[core::prelude::v1::test]
fn closed_overlays_and_toasts_fade_out_and_take_no_clicks() {
    crate::motion::EXITS.with(|on| on.set(true));
    let (_dir, engine) = seed_library("motion_exits", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    view.update(vcx, |app, cx| app.show_undo_toast("Moved to Trash", cx));
    render_ui(vcx);
    click(vcx, "toast-dismiss");
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("toast").is_some(),
        "a dismissed toast fades out where it stood"
    );
    click(vcx, "toast-action");
    view.update(vcx, |app, _| {
        assert!(
            app.toast.current().is_none(),
            "the fading toast's Undo takes no click: {:?}",
            app.toast.current().map(|t| t.message.clone())
        )
    });

    // The palette closes last: while it fades, its layer swallows clicks.
    keystrokes(vcx, "secondary-k");
    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| assert!(!app.command_palette_open));
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("command-palette").is_some(),
        "a closed palette stays drawn while it fades out"
    );

    std::thread::sleep(crate::motion::EXIT + std::time::Duration::from_millis(30));
    vcx.executor()
        .advance_clock(crate::motion::EXIT + std::time::Duration::from_millis(30));
    view.update(vcx, |_, cx| cx.notify());
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("command-palette").is_none(),
        "gone after the fade"
    );
    assert!(vcx.debug_bounds("toast").is_none(), "gone after the fade");
    crate::motion::EXITS.with(|on| on.set(false));
}

#[core::prelude::v1::test]
fn viewer_fades_in_under_reduce_motion_too() {
    for reduce in [true, false] {
        crate::motion::REDUCE_MOTION.with(|on| on.set(reduce));
        let (_dir, engine) = seed_library("motion_viewer", 2);
        let mut cx = crate::tests::TestApp::single();
        let (view, vcx) = app_with_library(&mut cx, engine);
        keystrokes(vcx, "home enter");
        assert!(
            vcx.debug_bounds("viewer-back").is_some(),
            "the viewer lays out while it fades in (reduce motion {reduce})"
        );
        click(vcx, "viewer-back");
        view.update(vcx, |app, _| {
            assert!(
                !app.is_fullscreen_viewer,
                "a fading viewer takes clicks (reduce motion {reduce})"
            )
        });
        keystrokes(vcx, "enter");
        assert!(
            vcx.debug_bounds("viewer-viewport").is_some(),
            "the viewer paints again on reopen (reduce motion {reduce})"
        );
    }
    crate::motion::REDUCE_MOTION.with(|on| on.set(true));
}

#[core::prelude::v1::test]
fn the_grid_resizes_with_the_sliding_sidebar() {
    crate::motion::REDUCE_MOTION.with(|on| on.set(false));
    let (_dir, engine) = seed_library("motion_panels", 4);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    render_ui(vcx);
    let open = view.update(vcx, |app, cx| {
        let open = app.grid_metrics().photo_side;
        app.toggle_sidebar(cx);
        let mid = app.grid_metrics().photo_side;
        assert!(
            (mid - open).abs() < 2.0,
            "the grid starts at the old width and slides: {open} -> {mid}"
        );
        assert!(app.panel_slide.active(), "the sidebar slides shut");
        open
    });
    // A frame mid-slide lays out the clipped panels.
    render_ui(vcx);
    std::thread::sleep(crate::motion::MOTION_SLOW + std::time::Duration::from_millis(20));
    view.update(vcx, |app, _| {
        let settled = app.grid_metrics().photo_side;
        assert!(
            settled > open + 10.0,
            "the grid lands wider once the sidebar has collapsed: {open} -> {settled}"
        );
        assert!(!app.panel_slide.active());
    });

    crate::motion::REDUCE_MOTION.with(|on| on.set(true));
    view.update(vcx, |app, cx| {
        let before = app.grid_metrics().photo_side;
        app.toggle_sidebar(cx);
        assert!(
            app.grid_metrics().photo_side < before - 10.0,
            "under Reduce Motion the panel snaps"
        );
    });
}

#[core::prelude::v1::test]
fn a_segmented_controls_pill_glides_to_the_new_choice() {
    crate::motion::REDUCE_MOTION.with(|on| on.set(false));
    let (_dir, engine) = seed_library("motion_segment_pill", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    vcx.simulate_resize(gpui::size(gpui::px(1280.0), gpui::px(800.0)));
    view.update(vcx, |app, cx| {
        app.open_preferences_at(crate::app::preferences::PreferencesTab::Downloads, cx)
    });
    render_ui(vcx);
    let control = vcx
        .debug_bounds("settings-concurrency")
        .expect("the concurrency control shows");
    // The pill measures from inside the control's 1px border.
    let relative = |b: gpui::Bounds<gpui::Pixels>| b.origin.x - control.origin.x - gpui::px(1.0);
    let three = vcx.debug_bounds("settings-concurrency-3").expect("3 shows");
    let pill = crate::motion::pill("settings-concurrency").expect("the selected 3 has a pill");
    let (_, rest, _) = pill.ends();
    assert_eq!(rest.origin.x, relative(three), "the pill rests under 3");
    assert_eq!(rest.size.width, three.size.width);

    click(vcx, "settings-concurrency-1");
    render_ui(vcx);
    let one = vcx.debug_bounds("settings-concurrency-1").expect("1 shows");
    let pill = crate::motion::pill("settings-concurrency").expect("1 has the pill");
    let (from, to, animated) = pill.ends();
    assert!(animated, "the pill slides");
    assert_eq!(from.origin.x, relative(three), "from 3");
    assert_eq!(to.origin.x, relative(one), "to 1");
    assert_eq!(to.size.width, one.size.width);

    // Under Reduce Motion it jumps.
    crate::motion::REDUCE_MOTION.with(|on| on.set(true));
    click(vcx, "settings-concurrency-5");
    render_ui(vcx);
    let five = vcx.debug_bounds("settings-concurrency-5").expect("5 shows");
    let pill = crate::motion::pill("settings-concurrency").expect("5 has the pill");
    let (_, to, animated) = pill.ends();
    assert!(!animated, "Reduce Motion snaps the pill");
    assert_eq!(to.origin.x, relative(five));
}

/// Closing the viewer puts back the selection's grid thumbnail, which the
/// detached Inspector draws, rather than the viewer's full image.
#[core::prelude::v1::test]
fn closing_the_viewer_shows_the_selections_thumbnail_again() {
    let (_dir, engine) = seed_library("motion_viewer_close_thumb", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    view.update(vcx, |app, cx| {
        for id in [lumina_core::MediaId(1), lumina_core::MediaId(2)] {
            app.handle_ui_message(
                crate::UiMessage::ThumbnailLoaded {
                    id,
                    generation: app.library_generation,
                    frame: super::helpers::tiny_decoded_frame(id),
                    requested_size: crate::views::grid::THUMBNAIL_SIZE_MAX,
                },
                cx,
            );
        }
    });
    keystrokes(vcx, "home");
    render_ui(vcx);
    view.update(vcx, |app, cx| {
        let item = app.selected_item.clone().expect("home selects");
        let thumb_of = |app: &crate::LuminaApp, id| {
            let state = app.grid_state.as_ref().unwrap();
            let cache = state.texture_cache.lock();
            cache.peek(&id).map(|t| t.image.id)
        };
        let other = if item.id.0 == 1 { 2 } else { 1 };
        app.open_viewer(item.clone(), cx);
        // The full decode lands: some image other than the tile.
        let full = {
            let state = app.grid_state.as_ref().unwrap();
            let cache = state.texture_cache.lock();
            cache
                .peek(&lumina_core::MediaId(other))
                .map(|t| t.image.clone())
        };
        app.set_viewer_image(full);
        app.close_viewer(cx);
        assert_eq!(
            app.viewer_image.as_ref().map(|image| image.id),
            thumb_of(app, item.id),
            "the detached Inspector shows the selection's thumbnail after the viewer closes"
        );
    });
}

#[core::prelude::v1::test]
fn the_viewer_grows_out_of_the_tile_it_opens_from() {
    crate::motion::REDUCE_MOTION.with(|on| on.set(false));
    let (_dir, engine) = seed_library("motion_viewer_zoom", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    view.update(vcx, |app, cx| {
        for id in [lumina_core::MediaId(1), lumina_core::MediaId(2)] {
            app.handle_ui_message(
                crate::UiMessage::ThumbnailLoaded {
                    id,
                    generation: app.library_generation,
                    frame: super::helpers::tiny_decoded_frame(id),
                    requested_size: crate::views::grid::THUMBNAIL_SIZE_MAX,
                },
                cx,
            );
        }
    });
    keystrokes(vcx, "home");
    render_ui(vcx);
    let item = view.update(vcx, |app, _| {
        app.selected_item.clone().expect("home selects")
    });
    let selector: &'static str = format!("media-card-photo-{}", item.id.0).leak();
    let tile = vcx.debug_bounds(selector).expect("the selected tile shows");

    view.update(vcx, |app, cx| app.open_viewer(item.clone(), cx));
    view.update(vcx, |app, _| {
        let zoom = app.viewer_zoom.as_ref().expect("opening from a tile zooms");
        assert_eq!(zoom.from(), tile, "out of that tile");
        assert!(
            app.viewer_zooming(),
            "and the viewer holds its picture back"
        );
    });
    // The viewer lays out and paints under the flying thumbnail.
    render_ui(vcx);
    assert!(vcx.debug_bounds("viewer-viewport").is_some());

    // Stepping inside the viewer does not zoom again; closing drops it and
    // retires its GPU texture if the grid cache already evicted it.
    view.update(vcx, |app, cx| {
        let thumb = app
            .grid_state
            .as_ref()
            .and_then(|s| s.texture_cache.lock().pop(&item.id))
            .expect("opened tile is in texture_cache");
        let zoom_image_id = thumb.image.id;
        // Regression (flaky on CI): the full decode has not landed, so the
        // viewer still shows the tile's thumbnail, a second holder that
        // close_viewer kept. Set here so the slow case runs every time.
        app.set_viewer_image(Some(thumb.image.clone()));
        drop(thumb);
        app.retired_images.clear();
        app.close_viewer(cx);
        assert!(
            app.retired_images.iter().any(|img| img.id == zoom_image_id),
            "closing the viewer must retire viewer_zoom's RenderImage when no other holder remains"
        );
        app.open_viewer(item.clone(), cx);
        app.set_viewer_zoom_in(None);
        app.open_viewer(item.clone(), cx);
        assert!(app.viewer_zoom.is_none(), "a step does not zoom");
        app.close_viewer(cx);
    });

    // Under Reduce Motion the viewer only fades.
    crate::motion::REDUCE_MOTION.with(|on| on.set(true));
    render_ui(vcx);
    view.update(vcx, |app, cx| {
        app.open_viewer(item.clone(), cx);
        assert!(app.viewer_zoom.is_none(), "Reduce Motion drops the zoom");
        assert!(!app.viewer_zooming());
    });
}

/// The grid's tile marks outlived the grid: on a page without one, the
/// viewer zoomed from where a grid tile used to be.
#[core::prelude::v1::test]
fn a_page_without_a_grid_does_not_zoom_from_an_old_tile() {
    crate::motion::REDUCE_MOTION.with(|on| on.set(false));
    let (_dir, engine) = seed_library("motion_stale_tile", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    view.update(vcx, |app, cx| {
        for id in [lumina_core::MediaId(1), lumina_core::MediaId(2)] {
            app.handle_ui_message(
                crate::UiMessage::ThumbnailLoaded {
                    id,
                    generation: app.library_generation,
                    frame: super::helpers::tiny_decoded_frame(id),
                    requested_size: crate::views::grid::THUMBNAIL_SIZE_MAX,
                },
                cx,
            );
        }
    });
    keystrokes(vcx, "home");
    render_ui(vcx);
    let item = view.update(vcx, |app, _| {
        app.selected_item.clone().expect("home selects")
    });

    view.update(vcx, |app, cx| {
        app.select_album(crate::views::sidebar::AlbumSelection::Tags, cx)
    });
    render_ui(vcx);
    view.update(vcx, |app, cx| {
        app.open_viewer(item.clone(), cx);
        assert!(
            app.viewer_zoom.is_none(),
            "no grid tile is on screen, so the viewer only fades in"
        );
    });
    crate::motion::REDUCE_MOTION.with(|on| on.set(true));
}

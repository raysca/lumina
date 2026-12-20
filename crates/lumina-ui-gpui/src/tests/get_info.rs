//! Get Info window: title bar, header, General, Camera,
//! Location and Tags tabs, driven in a real floating-inspector window.

use crate::tests::helpers::{click, keystrokes, leak, render_ui, seed_library_undecodable};
use crate::views::floating_inspector::FloatingInspectorView;
use crate::LuminaApp;
use gpui::{Entity, TestAppContext, VisualTestContext};

/// Main app over a seeded library with the first item selected, plus a Get
/// Info window bound to it.
fn get_info<'a>(
    cx: &'a mut TestAppContext,
    prefix: &str,
) -> (
    crate::tests::helpers::TempLibrary,
    Entity<LuminaApp>,
    &'a mut VisualTestContext,
) {
    let (temp_dir, engine) = seed_library_undecodable(prefix, 3);
    let (view, _) = cx.add_window_view(|_window, cx| LuminaApp::new(cx));
    let tx = cx.update(|cx| {
        view.update(cx, |app, cx| {
            app.grid_state = Some(crate::views::grid::GridState::new(engine));
            app.refresh_album_counts();
            app.select_index(0, cx);
            app.ui_tx.clone()
        })
    });
    let (inspector, icx) = cx
        .add_window_view(|window, cx| FloatingInspectorView::new(view.downgrade(), tx, window, cx));
    icx.update(|window, cx| {
        let handle = inspector.read(cx).focus_handle.clone();
        window.focus(&handle, cx);
    });
    render_ui(icx);
    (temp_dir, view, icx)
}

fn bounds(icx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<gpui::Pixels> {
    icx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} must render"))
}

#[core::prelude::v1::test]
fn title_bar_and_header_follow_v3() {
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_header");

    let bar = bounds(icx, "floating-inspector-titlebar");
    let title = bounds(icx, "floating-inspector-title");
    assert!(
        (f32::from(title.center().x) - f32::from(bar.center().x)).abs() < 2.0,
        "the title is centred on the bar: title={title:?} bar={bar:?}"
    );
    let dock = bounds(icx, "floating-inspector-redock-btn");
    assert_eq!(
        (f32::from(dock.size.width), f32::from(dock.size.height)),
        (24.0, 24.0),
        "Dock is icon-only"
    );
    assert!(
        icx.debug_bounds("floating-inspector-close-btn").is_none(),
        "no extra close button: the traffic lights close the window"
    );

    // Unknown dimensions fill the 132×99 box; a portrait keeps its aspect.
    let thumb = bounds(icx, "info-thumbnail");
    assert_eq!(
        (f32::from(thumb.size.width), f32::from(thumb.size.height)),
        (132.0, 99.0)
    );
    view.update(icx, |app, cx| {
        if let Some(item) = app.selected_item.as_mut() {
            item.width = 3000;
            item.height = 4000;
        }
        cx.notify();
    });
    render_ui(icx);
    let thumb = bounds(icx, "info-thumbnail");
    assert_eq!(f32::from(thumb.size.height), 99.0);
    assert!(
        (f32::from(thumb.size.width) - 74.25).abs() < 0.5,
        "got {thumb:?}"
    );

    let id = view.update(icx, |app, _| app.selected_item.as_ref().unwrap().id);
    click(icx, "info-quick-fav-btn");
    view.update(icx, |app, _| {
        let engine = &app.grid_state.as_ref().unwrap().engine;
        assert!(
            engine.get_item_by_id(id).unwrap().is_favorite,
            "Favorite must persist to the catalog"
        );
    });
    for gone in [
        "info-quick-reveal-btn",
        "info-quick-copy-path-btn",
        "info-quick-open-with-btn",
    ] {
        assert!(
            icx.debug_bounds(gone).is_none(),
            "the header keeps only Favorite; {gone} lives in the context menu"
        );
    }
}

#[core::prelude::v1::test]
fn general_tab_shows_dates_and_adjusts_date_taken() {
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_general");

    view.update(icx, |app, _| {
        let details = app
            .info_details
            .as_ref()
            .expect("opening Get Info loads the details");
        assert!(
            details.added_epoch_ms.is_some(),
            "a freshly scanned item has an added date"
        );
    });
    for selector in [
        "info-row-kind",
        "info-row-created",
        "info-row-modified",
        "info-row-added-to-lumina",
    ] {
        let row = bounds(icx, selector);
        assert!(
            f32::from(row.size.height) >= 32.0,
            "{selector} is at least 32px tall"
        );
    }
    assert!(
        icx.debug_bounds("info-row-dimensions").is_none(),
        "an undecodable file has no Dimensions row, not \"Unknown\""
    );
    assert!(
        icx.debug_bounds("info-row-color-profile").is_none(),
        "no color profile row without one in the file (no guessing)"
    );

    click(icx, "inspector-date-adjust");
    view.update(icx, |app, _| {
        assert!(
            app.caption.date_input_active,
            "Adjust… opens the date editor"
        );
    });
    assert!(icx.debug_bounds("inspector-date-box").is_some());
}

#[core::prelude::v1::test]
fn general_tab_shows_set_rights_read_only() {
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_rights");
    assert!(
        icx.debug_bounds("info-rights-creator").is_none(),
        "no rights rows for an item without rights"
    );
    let rights = lumina_core::Rights {
        creator: Some("Ada".into()),
        contact_url: Some("https://ada.example".into()),
        ..Default::default()
    };
    view.update(icx, |app, cx| {
        let id = app.selected_item.as_ref().unwrap().id;
        let engine = &app.grid_state.as_ref().unwrap().engine;
        engine
            .catalog()
            .set_rights(&[(id, rights.clone())])
            .unwrap();
        // Reload, as selecting the item again would.
        app.info_details = None;
        cx.notify();
    });
    render_ui(icx);
    render_ui(icx);
    view.update(icx, |app, _| {
        assert_eq!(
            app.info_details.as_ref().map(|d| &d.rights),
            Some(&rights),
            "Get Info reads the item's rights from the catalog"
        );
    });
    for selector in ["info-rights-creator", "info-rights-contact-url"] {
        assert!(
            f32::from(bounds(icx, selector).size.height) >= 32.0,
            "{selector} renders as a full row"
        );
    }
    for selector in [
        "info-rights-copyright",
        "info-rights-usage-terms",
        "info-rights-contact-email",
    ] {
        assert!(
            icx.debug_bounds(selector).is_none(),
            "{selector}: only rights that are set get a row"
        );
    }
}

#[core::prelude::v1::test]
fn camera_tab_has_summary_strip_and_only_known_rows() {
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_camera");
    view.update(icx, |app, cx| {
        if let Some(item) = app.selected_item.as_mut() {
            item.make = Some("FUJIFILM".into());
            item.model = Some("X100V".into());
            item.f_number = Some(2.0);
            item.exposure_time = Some("1/250".into());
            item.iso = Some(160);
            item.focal_length = Some(23.0);
        }
        if let Some(details) = app.info_details.as_mut() {
            details.file.exposure_bias_ev = Some(-0.7);
            details.file.focal_length_35mm = Some(35);
            details.file.white_balance = Some("Auto white balance".into());
        }
        cx.notify();
    });
    click(icx, "inspector-tab-Camera");

    assert!(icx.debug_bounds("camera-summary-strip").is_some());
    for selector in [
        "info-row-make",
        "info-row-model",
        "info-row-focal-length",
        "info-row-exposure",
        "info-row-exposure-bias",
        "info-row-white-balance",
    ] {
        assert!(
            icx.debug_bounds(selector).is_some(),
            "{selector} must render"
        );
    }
    for absent in ["info-row-metering", "info-row-flash", "info-row-software"] {
        assert!(
            icx.debug_bounds(absent).is_none(),
            "{absent} is hidden when the file does not record it"
        );
    }
}

#[core::prelude::v1::test]
fn camera_tab_hides_the_strip_without_optics_and_says_so_when_empty() {
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_camera_empty");
    let clear = |item: &mut lumina_core::MediaItem| {
        item.make = None;
        item.model = None;
        item.lens = None;
        item.f_number = None;
        item.exposure_time = None;
        item.iso = None;
        item.focal_length = None;
    };
    // A body but no optics: rows, but no empty strip of dashes.
    view.update(icx, |app, cx| {
        if let Some(item) = app.selected_item.as_mut() {
            clear(item);
            item.make = Some("FUJIFILM".into());
        }
        cx.notify();
    });
    click(icx, "inspector-tab-Camera");
    assert!(
        icx.debug_bounds("camera-summary-strip").is_none(),
        "with no aperture, shutter, ISO or focal length the strip is hidden"
    );
    assert!(
        icx.debug_bounds("info-row-make").is_some(),
        "the make still shows"
    );
    assert!(icx.debug_bounds("camera-empty").is_none());

    // Nothing at all: one plain sentence instead of an empty tab.
    view.update(icx, |app, cx| {
        if let Some(item) = app.selected_item.as_mut() {
            clear(item);
        }
        cx.notify();
    });
    render_ui(icx);
    assert!(
        icx.debug_bounds("camera-empty").is_some(),
        "a file with no camera data says so"
    );
    assert!(icx.debug_bounds("info-row-make").is_none());
}

#[core::prelude::v1::test]
fn location_tab_formats_and_removes_the_location() {
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_location");
    let id = view.update(icx, |app, cx| {
        let id = app.selected_item.as_ref().unwrap().id;
        let engine = app.grid_state.as_ref().unwrap().engine.clone();
        engine
            .set_location(id, Some(38.7101), Some(-9.1366))
            .expect("seeding a location");
        let mut item = engine.get_item_by_id(id).unwrap();
        item.city = Some("Lisbon".into());
        item.altitude = Some(12.0);
        app.selected_item = Some(item);
        cx.notify();
        id
    });
    click(icx, "inspector-tab-Location");
    for selector in [
        "info-row-place",
        "info-row-coordinates",
        "info-row-altitude",
    ] {
        assert!(
            icx.debug_bounds(selector).is_some(),
            "{selector} must render"
        );
    }
    assert!(icx.debug_bounds("inspector-location-nearby").is_some());

    click(icx, "inspector-location-edit");
    view.update(icx, |app, _| {
        assert!(
            app.caption.location_input_active,
            "Edit location… opens the editor"
        );
    });
    keystrokes(icx, "escape");

    click(icx, "inspector-location-remove");
    view.update(icx, |app, _| {
        let engine = &app.grid_state.as_ref().unwrap().engine;
        let stored = engine.get_item_by_id(id).unwrap();
        assert_eq!(
            (stored.latitude, stored.longitude),
            (None, None),
            "Remove location must clear the stored coordinates"
        );
        assert_eq!(
            (stored.city, stored.country_code),
            (None, None),
            "…and the place derived from them"
        );
        assert!(app.error_message.is_none(), "removal must not error");
    });
}

#[core::prelude::v1::test]
fn tags_tab_adds_with_enter_and_suggests_library_tags() {
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_tags");
    view.update(icx, |app, cx| {
        app.library_tag_counts = vec![("travel".into(), 3), ("trees".into(), 1)];
        app.selected_item_tags = vec!["travel".into()];
        cx.notify();
    });
    click(icx, "inspector-tab-Tags");

    assert!(
        icx.debug_bounds("tag-input").is_some(),
        "the ADD field is always visible"
    );
    assert!(icx.debug_bounds("tag-suggestion-trees").is_some());
    assert!(
        icx.debug_bounds("tag-suggestion-travel").is_none(),
        "tags already on the item are not suggested"
    );

    click(icx, "tag-input");
    keystrokes(icx, "s u n s e t enter");
    let id = view.update(icx, |app, _| app.selected_item.as_ref().unwrap().id);
    view.update(icx, |app, _| {
        let tags = app
            .grid_state
            .as_ref()
            .unwrap()
            .engine
            .get_tags_for_item(id);
        assert!(
            tags.iter().any(|t| t == "sunset"),
            "Enter in the ADD field must add the tag, got {tags:?}"
        );
    });

    click(icx, "open-tag-manager-link");
    view.update(icx, |app, _| {
        assert!(app.tags_page_shown(), "the link opens the Tag Manager");
    });
}

#[core::prelude::v1::test]
fn get_info_actions_have_a_keyboard_path() {
    use crate::app::command_palette::CommandId;
    use crate::views::inspector::InspectorTab;

    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_palette");
    let id = view.update(icx, |app, cx| {
        app.execute_command(CommandId::AdjustDate, cx);
        assert!(
            app.caption.date_input_active,
            "⌘K Adjust Date Taken… opens the editor"
        );
        assert_eq!(app.inspector_tab, InspectorTab::Info);
        app.cancel_date_input(cx);

        app.execute_command(CommandId::EditLocation, cx);
        assert!(app.caption.location_input_active);
        assert_eq!(app.inspector_tab, InspectorTab::Location);
        app.cancel_location_input(cx);

        let id = app.selected_item.as_ref().unwrap().id;
        let engine = app.grid_state.as_ref().unwrap().engine.clone();
        engine
            .set_location(id, Some(48.8566), Some(2.3522))
            .unwrap();
        app.selected_item = engine.get_item_by_id(id);
        app.execute_command(CommandId::RemoveLocation, cx);

        app.execute_command(CommandId::OpenTagManager, cx);
        assert!(app.tags_page_shown());
        id
    });
    view.update(icx, |app, _| {
        let stored = app
            .grid_state
            .as_ref()
            .unwrap()
            .engine
            .get_item_by_id(id)
            .unwrap();
        assert_eq!(stored.latitude, None, "⌘K Remove Location clears it");
    });
}

#[core::prelude::v1::test]
fn cached_details_never_cross_libraries() {
    use crate::app::info_details::InfoDetails;
    let item = crate::app::types::get_sample_items()[0].clone();
    let details = InfoDetails {
        id: item.id,
        path: item.path.clone(),
        added_epoch_ms: Some(1),
        file: Default::default(),
        source: None,
        rights: Default::default(),
    };
    assert!(details.is_for(&item));
    let mut same_id_other_library = item.clone();
    same_id_other_library.path = "/other/library/photo.jpg".into();
    assert!(
        !details.is_for(&same_id_other_library),
        "ids restart per catalog: the path must match too"
    );
}

#[core::prelude::v1::test]
fn get_info_stars_match_the_inspector_and_pop() {
    crate::motion::REDUCE_MOTION.with(|on| on.set(false));
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_stars");

    for star in 1..=5u8 {
        let b = bounds(icx, leak(format!("inspector-star-{star}")));
        assert_eq!(
            (f32::from(b.size.width), f32::from(b.size.height)),
            (22.0, 22.0),
            "Get Info star {star} is the inspector's 22px star"
        );
    }

    let id = view.update(icx, |app, _| app.selected_item.as_ref().unwrap().id);
    click(icx, "inspector-star-4");
    // Mid-pop the star and the Favorite button still lay out.
    render_ui(icx);
    assert!(icx.debug_bounds("inspector-star-4").is_some());
    view.update(icx, |app, _| {
        assert_eq!(
            app.mark_pop.star(Some(id)).map(|(star, _)| star),
            Some(4),
            "the clicked star pops"
        );
        let engine = &app.grid_state.as_ref().unwrap().engine;
        assert_eq!(engine.get_ratings_map().get(&id).copied(), Some(4));
    });

    // ponytail: GPUI exposes no transform to assert on, so the heart's pop
    // is checked by eye; this only proves the button still lays out mid-pop.
    click(icx, "info-quick-fav-btn");
    render_ui(icx);
    assert!(icx.debug_bounds("info-quick-fav-btn").is_some());
}

#[core::prelude::v1::test]
fn dock_button_redocks_without_starting_a_window_drag_and_text_scale_syncs() {
    use crate::views::floating_inspector::TEST_WINDOW_MOVES;
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_dock_and_scale");

    // Changing ui_text_scale updates the floating Get Info window's rem size.
    view.update(icx, |app, cx| {
        app.config.ui_text_scale = 1.25;
        cx.notify();
    });
    render_ui(icx);
    let rem = icx.update(|window, _| f32::from(window.rem_size()));
    assert!(
        (rem - 20.0).abs() < 0.01,
        "floating Info window must apply ui_text_scale (expected 20px rem, got {rem})"
    );

    // Control: pressing the empty titlebar starts a window move.
    let bar = bounds(icx, "floating-inspector-titlebar");
    let drag_point = gpui::point(bar.origin.x + gpui::px(8.0), bar.center().y);
    let moves_initial = TEST_WINDOW_MOVES.with(|n| n.get());
    icx.simulate_click(drag_point, gpui::Modifiers::none());
    icx.run_until_parked();
    assert_eq!(
        TEST_WINDOW_MOVES.with(|n| n.get()),
        moves_initial + 1,
        "control: pressing the titlebar starts a window move"
    );

    // Clicking Dock must stop mouse-down propagation (no drag) and redock
    // while removing the floating window.
    let dock_center = bounds(icx, "floating-inspector-redock-btn").center();
    let moves_before = TEST_WINDOW_MOVES.with(|n| n.get());
    icx.simulate_click(dock_center, gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        TEST_WINDOW_MOVES.with(|n| n.get()),
        moves_before,
        "clicking Dock must stop mouse-down propagation so the titlebar never starts a drag"
    );
    cx.update(|cx| {
        assert!(
            view.read(cx).inspector_open,
            "clicking Dock must reopen the docked inspector"
        );
        assert_eq!(
            cx.windows().len(),
            1,
            "clicking Dock must close the floating Info window"
        );
    });
}

#[core::prelude::v1::test]
fn quit_action_in_floating_info_window_requests_quit() {
    let mut cx = crate::tests::TestApp::single();
    let (_temp_dir, view, icx) = get_info(&mut cx, "get_info_quit");

    assert!(
        !view.read_with(icx, |app, _| app.downloads.quit_requested),
        "control: quit has not been requested yet"
    );

    icx.dispatch_action(crate::actions::QuitApp);
    cx.run_until_parked();

    assert!(
        cx.update(|cx| view.read(cx).downloads.quit_requested),
        "QuitApp from the focused Info window must invoke request_quit"
    );
}

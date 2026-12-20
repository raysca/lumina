//! Smart album builder: the Photos-style sheet driven by real clicks and keys.

use gpui::{Entity, VisualTestContext};
use lumina_core::{
    LuminaEngine, MatchMode, MediaId, RuleField, RuleOperator, RuleValue, SmartAlbumRule,
};

use crate::app::smart_draft::DraftFocus;
use crate::tests::helpers::{
    app_with_library, click, focus_app, keystrokes, leak, render_ui, seed_library, type_text,
};
use crate::views::sidebar::AlbumSelection;
use crate::LuminaApp;

/// Four photos: 00 and 01 are favourites, 01 is tagged "beach".
fn library(
    prefix: &str,
) -> (
    crate::tests::helpers::TempLibrary,
    std::sync::Arc<LuminaEngine>,
    Vec<MediaId>,
) {
    let (dir, engine) = seed_library(prefix, 4);
    let mut items = engine.get_item_slice(0..4);
    items.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    let ids: Vec<MediaId> = items.iter().map(|item| item.id).collect();
    engine.toggle_favorite(ids[0], true).unwrap();
    engine.toggle_favorite(ids[1], true).unwrap();
    engine
        .add_tags_batch(&[ids[1]], &["beach".to_string()])
        .unwrap();
    (dir, engine, ids)
}

fn open_sheet(vcx: &mut VisualTestContext, view: &Entity<LuminaApp>) {
    focus_app(vcx, view);
    keystrokes(vcx, "alt-secondary-n");
    view.update(vcx, |app, _| {
        assert!(app.album_draft.modal_open, "⌥⌘N opens the builder");
        assert_eq!(app.album_draft.focus, DraftFocus::Title);
    });
}

#[core::prelude::v1::test]
fn builder_creates_album_from_clicks_and_shows_a_live_preview() {
    let (_dir, engine, ids) = library("sab_clicks");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);

    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_count, Some(2), "Favorite is Yes");
        let preview: Vec<MediaId> = app.album_draft.preview.iter().map(|i| i.id).collect();
        assert_eq!(preview.len(), 2, "the preview shows the real matches");
        assert!(preview.contains(&ids[0]) && preview.contains(&ids[1]));
    });
    assert!(
        vcx.debug_bounds(leak(format!("album-builder-preview-{}", ids[1].0)))
            .is_some(),
        "matching items render in the preview strip"
    );

    // Capitals come from key_char, so Shift works in the name field.
    keystrokes(vcx, "shift-b e a c h space shift-f a v s");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.album_title, "Beach Favs")
    });

    click(vcx, "album-rule-add-0");
    click(vcx, "album-rule-field-1");
    assert!(vcx.debug_bounds("album-builder-popup").is_some());
    click(vcx, "album-builder-option-3"); // Tag
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows[1].field, RuleField::Tag);
        assert_eq!(
            app.album_draft.match_count, None,
            "a tag row with no tag is invalid"
        );
    });

    // OK is disabled while a row is invalid.
    click(vcx, "album-builder-save");
    view.update(vcx, |app, _| {
        assert!(app.album_draft.modal_open, "OK must not save invalid rules");
        assert!(app.user_smart_albums.is_empty());
    });

    click(vcx, "album-rule-value-1");
    click(vcx, "album-builder-option-0"); // the library's only tag: beach
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows[1].text, "beach");
        assert_eq!(app.album_draft.match_count, Some(1));
    });

    click(vcx, "album-builder-save");
    view.update(vcx, |app, _| {
        assert!(!app.album_draft.modal_open);
        let album = app.user_smart_albums.first().expect("album saved");
        assert_eq!(album.title, "Beach Favs");
        assert_eq!(album.rules.len(), 2);
        assert_eq!(
            app.selection,
            AlbumSelection::User(album.id),
            "OK shows the new album"
        );
        assert_eq!(app.get_active_count(), 1);
    });
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1, "the album is persisted in the catalog");
    assert_eq!(
        saved[0].rules[1],
        SmartAlbumRule {
            field: RuleField::Tag,
            operator: RuleOperator::Equals,
            value: RuleValue::Text("beach".into()),
        }
    );
}

#[core::prelude::v1::test]
fn builder_is_fully_keyboard_driven() {
    let (_dir, engine, _ids) = library("sab_keys");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());

    // ⌘K → "New Smart Album…"
    keystrokes(vcx, "secondary-k n e w space s m a r t enter");
    view.update(vcx, |app, _| assert!(app.album_draft.modal_open));

    // Match: Tab past Pin and 4 Presets, Space opens, Down, Enter picks "any".
    keystrokes(vcx, "tab tab tab tab tab tab space down enter");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_mode, MatchMode::Any);
        assert_eq!(app.album_draft.popup, None);
    });

    // Field: Tab past Add Sub-group to row 0's Field, Favourite → Date (one down).
    keystrokes(vcx, "tab tab enter down enter");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows[0].field, RuleField::Date)
    });

    // Escape inside a popup closes only the popup.
    keystrokes(vcx, "tab down escape");
    view.update(vcx, |app, _| {
        assert!(app.album_draft.modal_open);
        assert_eq!(app.album_draft.popup, None);
        assert_eq!(app.album_draft.focus, DraftFocus::Operator(0));
    });

    // Operator: is → is in the last (four down), value 30 → 7, unit weeks.
    keystrokes(
        vcx,
        "down down down down down enter tab backspace backspace 7 tab space down enter",
    );
    view.update(vcx, |app, _| {
        let rules = app.draft_rules().expect("rows are valid");
        assert_eq!(
            rules[0],
            SmartAlbumRule {
                field: RuleField::Date,
                operator: RuleOperator::InTheLast,
                value: RuleValue::Text("7w".into()),
            }
        );
    });

    // Past −, + adds a row and focuses its field; Space on − removes it again.
    keystrokes(vcx, "tab tab space");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows.len(), 2);
        assert_eq!(app.album_draft.focus, DraftFocus::Field(1));
    });
    keystrokes(vcx, "tab tab tab space");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows.len(), 1, "Space on − removes the row");
    });

    // ⌘Enter is OK.
    keystrokes(vcx, "secondary-enter");
    view.update(vcx, |app, _| {
        assert!(!app.album_draft.modal_open);
        assert_eq!(app.user_smart_albums.len(), 1);
        assert_eq!(app.user_smart_albums[0].title, "Untitled Smart Album");
    });

    // Esc is Cancel: nothing new is saved.
    keystrokes(vcx, "alt-secondary-n escape");
    view.update(vcx, |app, _| {
        assert!(!app.album_draft.modal_open);
        assert_eq!(engine.list_smart_albums().len(), 1);
    });
}

#[core::prelude::v1::test]
fn invalid_typed_value_blocks_enter_and_says_why() {
    let (_dir, engine, _ids) = library("sab_invalid");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());

    // Edit Smart Album… with no smart album shown says why instead of nothing.
    keystrokes(vcx, "secondary-k e d i t space s m a r t enter");
    view.update(vcx, |app, _| {
        assert!(!app.album_draft.modal_open);
        assert!(app.toast.current().is_some(), "the no-op must be explained");
    });

    open_sheet(vcx, &view);

    view.update(vcx, |app, cx| {
        app.album_draft.rows[0] = crate::app::smart_draft::DraftRow::new(RuleField::Date);
        app.set_draft_focus(DraftFocus::Value(0), cx);
    });
    keystrokes(vcx, "backspace backspace");
    view.update(vcx, |app, _| assert_eq!(app.album_draft.match_count, None));
    render_ui(vcx);
    assert!(vcx.debug_bounds("album-builder-count").is_some());

    keystrokes(vcx, "enter");
    view.update(vcx, |app, _| {
        assert!(app.album_draft.modal_open, "Enter must not save a bad date");
        assert!(engine.list_smart_albums().is_empty());
    });
}

#[core::prelude::v1::test]
fn editing_restores_rows_and_updates_the_album() {
    let (_dir, engine, ids) = library("sab_edit");
    engine.set_ratings(&[(ids[2], 5)]).unwrap();
    let album = engine
        .create_smart_album(
            "Best",
            "folder",
            MatchMode::Any,
            &[SmartAlbumRule {
                field: RuleField::Rating,
                operator: RuleOperator::AtLeast,
                value: RuleValue::Integer(4),
            }],
        )
        .unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());

    view.update(vcx, |app, cx| {
        app.select_album(AlbumSelection::User(album.id), cx);
    });
    keystrokes(vcx, "secondary-k e d i t space s m a r t enter");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.editing_album_id, Some(album.id));
        assert_eq!(app.album_draft.album_title, "Best");
        assert_eq!(app.album_draft.match_mode, MatchMode::Any);
        assert_eq!(app.album_draft.rows[0].display_value(), "★★★★");
        assert_eq!(app.album_draft.match_count, Some(1));
    });

    // Stars: four → one (click the first star), then OK.
    click(vcx, "album-rule-star-0-1");
    click(vcx, "album-builder-save");
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1, "editing updates, never duplicates");
    // The catalog stores values as JSON, so 1 may come back as 1.0.
    assert_eq!(
        crate::app::smart_draft::DraftRow::from_rule(&saved[0].rules[0]).text,
        "1"
    );
    view.update(vcx, |app, _| {
        assert_eq!(app.selection, AlbumSelection::User(album.id));
        assert_eq!(app.get_active_count(), 1, "the grid reloads the new rules");
    });
}

#[core::prelude::v1::test]
fn a_saved_rule_the_engine_rejects_is_reported_not_counted_as_zero() {
    let (_dir, engine, _ids) = library("sab_rejected");
    // Valid as a row (a well-formed date) but not as a query: the old
    // builder could save "Date is not <text>", which no longer compiles.
    let album = engine
        .create_smart_album(
            "Legacy",
            "folder",
            MatchMode::All,
            &[SmartAlbumRule {
                field: RuleField::Date,
                operator: RuleOperator::NotEquals,
                value: RuleValue::Text("2024-05-01".into()),
            }],
        )
        .unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    view.update(vcx, |app, cx| {
        app.open_album_builder_for_edit(album.clone(), cx)
    });
    render_ui(vcx);

    view.update(vcx, |app, _| {
        assert!(app.draft_rules().is_some(), "the row itself is well formed");
        assert_eq!(app.album_draft.match_count, None, "not \"No items match\"");
        assert!(
            app.album_draft.problem.is_some(),
            "the engine's error is kept for the footer"
        );
    });
    keystrokes(vcx, "secondary-enter");
    view.update(vcx, |app, _| {
        assert!(
            app.album_draft.modal_open,
            "OK must not save a rule that cannot run"
        );
    });
}

#[core::prelude::v1::test]
fn focused_text_fields_give_the_input_the_whole_field() {
    let (_dir, engine, _ids) = library("sab_caret");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    open_sheet(vcx, &view);
    keystrokes(vcx, "b e a c h");

    // The text box must span the field, not just its own text, so the
    // input has room to show its caret and scroll a long title.
    let field = vcx
        .debug_bounds("album-builder-title")
        .expect("title field");
    let text = vcx
        .debug_bounds("album-builder-title-text")
        .expect("title text");
    // Only the field's 13px padding and 1px border on each side are spare.
    let spare = field.size.width - text.size.width;
    assert!(
        spare <= gpui::px(28.0),
        "title text box is {:?} wide in a {:?} field; it must fill the field",
        text.size.width,
        field.size.width
    );
}

#[core::prelude::v1::test]
fn builder_sheet_is_centred_and_close_discards_the_draft() {
    let (_dir, engine, ids) = library("sab_layout");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);

    let card = vcx.debug_bounds("album-builder-card").unwrap();
    let window = vcx.update(|window, _| window.viewport_size());
    let above = f32::from(card.origin.y);
    let below = f32::from(window.height - card.origin.y - card.size.height);
    assert!(
        (above - below).abs() <= 1.0,
        "the dialog is centred vertically: {above} above, {below} below"
    );
    assert!(
        vcx.debug_bounds(leak(format!("album-builder-preview-{}", ids[0].0)))
            .is_some(),
        "the preview shows a matching item"
    );
    for selector in [
        "album-builder-badge",
        "album-builder-title",
        "album-builder-close",
        "album-builder-match",
        "album-rule-op-0",
        "album-builder-conditions",
        "album-rule-remove-0",
    ] {
        assert!(
            vcx.debug_bounds(selector).is_some(),
            "{selector} must render"
        );
    }
    let rows = vcx.debug_bounds("album-builder-conditions").unwrap();
    let field = vcx.debug_bounds("album-rule-field-0").unwrap();
    assert!(
        rows.contains(&field.origin),
        "rows sit inside one container"
    );

    // × closes like Cancel: nothing is saved.
    keystrokes(vcx, "b e a c h");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.album_title, "beach",
            "the name took the typing"
        )
    });
    click(vcx, "album-builder-close");
    view.update(vcx, |app, _| {
        assert!(!app.album_draft.modal_open, "× closes the builder");
        assert!(app.user_smart_albums.is_empty(), "× must not save");
    });
    assert!(engine.list_smart_albums().is_empty(), "× must not save");
}

/// Clicks the open popup's option labelled `label`.
fn pick_option(
    vcx: &mut VisualTestContext,
    view: &Entity<LuminaApp>,
    target: DraftFocus,
    label: &str,
) {
    let i = view
        .update(vcx, |app, _| app.draft_popup_options(target))
        .iter()
        .position(|l| l == label)
        .unwrap_or_else(|| panic!("the popup offers {label}"));
    click(vcx, leak(format!("album-builder-option-{i}")));
}

#[core::prelude::v1::test]
fn condition_rows_offer_fields_and_a_number_with_unit_for_in_the_last() {
    let (_dir, engine, _ids) = library("sab_rows");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    open_sheet(vcx, &view);
    render_ui(vcx);

    let labels = view.update(vcx, |app, _| app.draft_popup_options(DraftFocus::Field(0)));
    for label in ["Date Captured", "Keywords", "Rating"] {
        assert!(
            labels.iter().any(|l| l == label),
            "the field popup lists {label}: {labels:?}"
        );
    }

    // A second row: Date Captured is in the last N <unit>.
    click(vcx, "album-rule-add-0");
    click(vcx, "album-rule-field-1");
    pick_option(vcx, &view, DraftFocus::Field(1), "Date Captured");
    click(vcx, "album-rule-op-1");
    pick_option(vcx, &view, DraftFocus::Operator(1), "is in the last");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows[1].field, RuleField::Date);
        assert_eq!(app.album_draft.rows[1].operator, RuleOperator::InTheLast);
    });
    let value = vcx.debug_bounds("album-rule-value-1").expect("number box");
    let unit = vcx.debug_bounds("album-rule-unit-1").expect("unit picker");
    assert!(
        unit.left() >= value.right(),
        "the unit picker follows the number box: {value:?} {unit:?}"
    );

    let first = vcx.debug_bounds("album-rule-field-0").unwrap();
    let second = vcx.debug_bounds("album-rule-field-1").unwrap();
    assert!(
        second.top() >= first.bottom(),
        "condition rows stack without overlapping: {first:?} {second:?}"
    );
}

#[core::prelude::v1::test]
fn rating_stars_click_and_arrow_keys() {
    let (_dir, engine, _ids) = library("sab_rating_stars");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);
    click(vcx, "album-rule-field-0");
    pick_option(vcx, &view, DraftFocus::Field(0), "Rating");
    click(vcx, "album-rule-op-0");
    pick_option(vcx, &view, DraftFocus::Operator(0), "is at least");
    render_ui(vcx);
    for n in 1..=5 {
        assert!(
            vcx.debug_bounds(leak(format!("album-rule-star-0-{n}")))
                .is_some(),
            "the Rating row shows star {n}"
        );
    }

    click(vcx, "album-rule-star-0-4");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows[0].text, "4", "star 4 sets the value");
        assert_eq!(
            app.album_draft.focus,
            DraftFocus::Value(0),
            "the stars take focus"
        );
    });
    assert!(
        vcx.debug_bounds("album-rule-stars-label-0").is_some(),
        "the stars are followed by their label"
    );
    assert_eq!(
        crate::app::smart_draft::rating_value_label(&RuleOperator::AtLeast, "4"),
        "4 stars & up"
    );
    // The AccessKit tree is not visible to the harness, so the star buttons'
    // aria label is checked through the function that builds it.
    assert_eq!(crate::i18n::plural("smart_album.stars", 4), "4 stars");
    assert_eq!(crate::i18n::plural("smart_album.stars", 1), "1 star");

    keystrokes(vcx, "space enter down");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.popup, None, "a Rating value opens no popup");
        assert_eq!(app.album_draft.rows[0].text, "4");
    });
    keystrokes(vcx, "left");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows[0].text, "3", "← lowers the rating")
    });
    keystrokes(vcx, "right right right right");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows[0].text, "5", "→ stops at 5")
    });
    keystrokes(vcx, "left left");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.draft_rules().unwrap()[0],
            SmartAlbumRule {
                field: RuleField::Rating,
                operator: RuleOperator::AtLeast,
                value: RuleValue::Integer(3),
            },
            "the rule the builder saves is unchanged"
        )
    });
    keystrokes(vcx, "secondary-enter");
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1, "⌘↵ saves the album");
    // The catalog's untagged JSON reads a whole number back as Number.
    assert_eq!(
        saved[0].rules[0],
        SmartAlbumRule {
            field: RuleField::Rating,
            operator: RuleOperator::AtLeast,
            value: RuleValue::Number(3.0),
        },
        "the catalog holds Rating at least 3"
    );
}

#[core::prelude::v1::test]
fn footer_preview_and_pin_option() {
    use crate::views::album_builder::footer::{footer_status, more_label};
    let (_dir, engine) = seed_library("sab_footer", 10);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);

    // Zero matches (no favourites): one empty line, no More tile.
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_count, Some(0));
        assert_eq!(footer_status(&app.album_draft).0, "No items match");
    });
    assert!(
        vcx.debug_bounds("album-builder-preview-empty").is_some(),
        "zero matches show one empty-state line"
    );
    assert!(
        vcx.debug_bounds("album-builder-more").is_none(),
        "zero matches hide the More tile"
    );

    // Favorite is No: all 10 match; 7 tiles and "+3 more" fit cleanly in 8 slots.
    click(vcx, "album-rule-value-0");
    pick_option(vcx, &view, DraftFocus::Value(0), "No");
    render_ui(vcx);
    let preview = view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_count, Some(10));
        assert_eq!(footer_status(&app.album_draft).0, "10 items match");
        app.album_draft.preview.clone()
    });
    assert_eq!(preview.len(), 8);
    assert!(
        vcx.debug_bounds("album-builder-more").is_some(),
        "10 > 8 shows More"
    );
    assert!(
        vcx.debug_bounds("album-builder-more-text:+3").is_some(),
        "7 shown + More tile reads +3"
    );
    let card = vcx.debug_bounds("album-builder-card").unwrap();
    let more_bounds = vcx.debug_bounds("album-builder-more").unwrap();
    assert!(
        more_bounds.bottom_right().x <= card.bottom_right().x,
        "the +N more tile fits inside the modal without clipping: {more_bounds:?} in {card:?}"
    );
    assert_eq!(
        more_label(Some(1248), 7).as_deref(),
        Some("+1,241"),
        "grouped digits"
    );
    assert_eq!(more_label(Some(3), 3), None, "never \"+0\" or negative");
    let tile = vcx
        .debug_bounds(leak(format!("album-builder-preview-{}", preview[0].id.0)))
        .unwrap();
    assert!(
        f32::from(tile.size.width) >= 68.0,
        "tile width {:?} is at least 68px",
        tile.size.width
    );

    // Three favourites, Favorite is Yes: no More tile.
    let ids: Vec<_> = engine.get_item_slice(0..3).iter().map(|i| i.id).collect();
    for id in ids {
        engine.toggle_favorite(id, true).unwrap();
    }
    click(vcx, "album-rule-value-0");
    pick_option(vcx, &view, DraftFocus::Value(0), "Yes");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_count, Some(3))
    });
    assert!(
        vcx.debug_bounds("album-builder-more").is_none(),
        "3 ≤ 8: no More"
    );

    assert!(
        vcx.debug_bounds("album-builder-save-text:Create Smart Album")
            .is_some(),
        "a new album's button reads Create Smart Album"
    );

    // Pin: Space on the focused checkbox, a click toggles it too.
    view.update(vcx, |app, cx| app.set_draft_focus(DraftFocus::Pin, cx));
    keystrokes(vcx, "space");
    view.update(vcx, |app, _| {
        assert!(app.album_draft.pin, "Space checks Pin")
    });
    click(vcx, "album-builder-pin");
    view.update(vcx, |app, _| {
        assert!(!app.album_draft.pin, "a click unchecks it")
    });
    click(vcx, "album-builder-pin");
    click(vcx, "album-builder-save");
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1);
    assert!(saved[0].pinned, "Pin to sidebar creates the album pinned");
}

#[core::prelude::v1::test]
fn editing_a_pinned_album_keeps_or_clears_the_pin() {
    let (dir, engine, _ids) = library("sab_edit_pin");
    let rule = SmartAlbumRule {
        field: RuleField::IsFavorite,
        operator: RuleOperator::Equals,
        value: RuleValue::Bool(true),
    };
    let id = engine
        .create_smart_album("Pinned", "folder", MatchMode::All, &[rule])
        .unwrap()
        .id;
    engine.set_smart_album_pinned(id, true).unwrap();
    let saved = || engine.list_smart_albums().into_iter().next().unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let db = rusqlite::Connection::open(dir.join("catalog.db")).unwrap();
    // Any pin write now fails, so an unchanged save must not write one.
    db.execute_batch(
        "CREATE TRIGGER fail_pin BEFORE UPDATE OF pinned ON smart_albums
         BEGIN SELECT RAISE(ABORT, 'injected'); END;",
    )
    .unwrap();

    let album = saved();
    view.update(vcx, |app, cx| app.open_album_builder_for_edit(album, cx));
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(app.album_draft.pin, "Edit starts checked")
    });
    assert!(
        vcx.debug_bounds("album-builder-pin-text:on").is_some(),
        "the Pin checkbox renders checked"
    );
    assert!(
        vcx.debug_bounds("album-builder-save-text:Save Smart Album")
            .is_some(),
        "editing reads Save Smart Album"
    );
    click(vcx, "album-builder-save");
    view.update(vcx, |app, _| {
        assert_eq!(app.error_message, None, "an unchanged pin is not written");
        assert!(!app.album_draft.modal_open);
    });
    assert!(saved().pinned, "still pinned");

    db.execute_batch("DROP TRIGGER fail_pin;").unwrap();
    let album = saved();
    view.update(vcx, |app, cx| app.open_album_builder_for_edit(album, cx));
    render_ui(vcx);
    click(vcx, "album-builder-pin");
    click(vcx, "album-builder-save");
    assert!(!saved().pinned, "unchecking Pin unpins the album");
}

#[core::prelude::v1::test]
fn pin_failure_shows_the_error_and_keeps_the_album() {
    let (dir, engine, _ids) = library("sab_pin_fail");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    rusqlite::Connection::open(dir.join("catalog.db"))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail_pin BEFORE UPDATE OF pinned ON smart_albums
             BEGIN SELECT RAISE(ABORT, 'injected'); END;",
        )
        .unwrap();
    open_sheet(vcx, &view);
    render_ui(vcx);
    click(vcx, "album-builder-pin");
    click(vcx, "album-builder-save");

    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1, "a failed pin keeps the album");
    assert!(!saved[0].pinned);
    view.update(vcx, |app, _| {
        let error = app.error_message.clone().unwrap_or_default();
        assert!(
            error.contains("injected"),
            "the banner names the cause: {error:?}"
        );
        assert!(!app.album_draft.modal_open, "the album was created");
        assert!(
            app.toast.current().is_none(),
            "a failed pin shows only the error, no Created toast beside it: {:?}",
            app.toast.current().map(|toast| toast.message.clone())
        );
        assert_eq!(
            app.user_smart_albums
                .iter()
                .find(|a| a.id == saved[0].id)
                .map(|a| a.pinned),
            Some(false),
            "the sidebar lists the saved album unpinned, as the catalog has it"
        );
    });
}

#[core::prelude::v1::test]
fn keywords_tokens_add_and_remove() {
    let (_dir, engine, ids) = library("sab_tokens");
    engine
        .add_tags_batch(&[ids[2]], &["sunset".to_string()])
        .unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);
    click(vcx, "album-rule-field-0");
    pick_option(vcx, &view, DraftFocus::Field(0), "Keywords");
    click(vcx, "album-rule-op-0");
    pick_option(vcx, &view, DraftFocus::Operator(0), "include any of");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.match_count, None,
            "an empty list is invalid"
        )
    });

    let add = |vcx: &mut VisualTestContext, tag: &str| {
        click(vcx, "album-rule-value-0");
        pick_option(vcx, &view, DraftFocus::Value(0), tag);
        render_ui(vcx);
    };
    add(vcx, "beach");
    let offered = view.update(vcx, |app, _| app.draft_popup_options(DraftFocus::Value(0)));
    assert_eq!(
        offered,
        vec!["sunset".to_string()],
        "a chosen keyword is not offered again"
    );
    add(vcx, "sunset");
    for tag in ["beach", "sunset"] {
        assert!(
            vcx.debug_bounds(leak(format!("album-rule-token-0-{tag}")))
                .is_some(),
            "{tag} shows as a chip"
        );
    }
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_count, Some(2), "beach or sunset")
    });

    click(vcx, "album-rule-token-remove-0-beach");
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("album-rule-token-0-beach").is_none(),
        "× removes the chip"
    );
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows[0].list, vec!["sunset".to_string()]);
        assert_eq!(app.album_draft.focus, DraftFocus::Value(0));
    });

    add(vcx, "beach");
    keystrokes(vcx, "backspace");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.rows[0].list,
            vec!["sunset".to_string()],
            "⌫ drops the last chip"
        )
    });
    add(vcx, "beach");
    keystrokes(vcx, "secondary-enter");
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0].rules[0],
        SmartAlbumRule {
            field: RuleField::Tag,
            operator: RuleOperator::AnyOf,
            value: RuleValue::List(vec!["sunset".into(), "beach".into()]),
        }
    );
}

/// Sets photo `i`'s camera straight in the catalog file, as a scan would.
fn set_camera(dir: &std::path::Path, id: MediaId, make: Option<&str>, model: Option<&str>) {
    rusqlite::Connection::open(dir.join("catalog.db"))
        .unwrap()
        .execute(
            "UPDATE media_items SET make = ?1, model = ?2 WHERE id = ?3",
            rusqlite::params![make, model, id.0 as i64],
        )
        .unwrap();
}

fn camera_is_row(vcx: &mut VisualTestContext, view: &Entity<LuminaApp>) {
    click(vcx, "album-rule-field-0");
    pick_option(vcx, view, DraftFocus::Field(0), "Camera");
    click(vcx, "album-rule-op-0");
    let ops = view.update(vcx, |app, _| {
        app.draft_popup_options(DraftFocus::Operator(0))
    });
    assert_eq!(
        ops,
        ["is", "is not", "contains", "does not contain"],
        "Camera offers is / is not and keeps contains"
    );
    pick_option(vcx, view, DraftFocus::Operator(0), "is");
    click(vcx, "album-rule-value-0");
    render_ui(vcx);
}

#[core::prelude::v1::test]
fn camera_is_offers_library_cameras() {
    let (dir, engine, ids) = library("sab_camera");
    set_camera(&dir, ids[0], Some("Canon"), Some("Canon EOS R5"));
    set_camera(&dir, ids[1], Some("FUJIFILM"), Some("X-T5"));
    set_camera(&dir, ids[2], None, None);
    set_camera(&dir, ids[3], None, None);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);
    // Loaded once when the builder opens, not per frame: a camera added
    // now shows the next time the builder opens.
    set_camera(&dir, ids[2], Some("Sony"), Some("ILCE-7M4"));
    camera_is_row(vcx, &view);
    let offered = view.update(vcx, |app, _| app.draft_popup_options(DraftFocus::Value(0)));
    assert_eq!(
        offered,
        ["Canon EOS R5", "FUJIFILM X-T5"],
        "the library's cameras, named as the inspector names them"
    );

    pick_option(vcx, &view, DraftFocus::Value(0), "Canon EOS R5");
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("album-rule-value-text:Canon EOS R5")
            .is_some(),
        "the value picker shows the chosen camera"
    );
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_count, Some(1), "one Canon photo")
    });
    keystrokes(vcx, "secondary-enter");
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0].rules[0],
        SmartAlbumRule {
            field: RuleField::Camera,
            operator: RuleOperator::Equals,
            value: RuleValue::List(vec!["Canon".into(), "Canon EOS R5".into()]),
        },
        "the rule keeps the stored make and model"
    );
}

#[core::prelude::v1::test]
fn camera_is_lists_each_name_once_and_matches_every_spelling() {
    let (dir, engine, ids) = library("sab_camera_case");
    set_camera(&dir, ids[0], Some("Canon"), Some("Canon EOS R5"));
    set_camera(&dir, ids[1], Some("canon"), Some("Canon EOS R5"));
    set_camera(&dir, ids[2], None, Some("iPhone 15"));
    set_camera(&dir, ids[3], Some(""), Some("iPhone 15"));
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);
    camera_is_row(vcx, &view);
    let offered = view.update(vcx, |app, _| app.draft_popup_options(DraftFocus::Value(0)));
    assert_eq!(
        offered,
        ["iPhone 15", "Canon EOS R5"],
        "spellings that differ only in case, or a missing vs empty make, list once"
    );

    pick_option(vcx, &view, DraftFocus::Value(0), "Canon EOS R5");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.match_count,
            Some(2),
            "the chosen name matches both spellings"
        )
    });
    click(vcx, "album-rule-value-0");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let popup = app
            .album_draft
            .popup
            .as_ref()
            .expect("the camera popup reopens");
        assert_eq!(popup.highlight, 1, "the chosen camera is highlighted");
    });
    pick_option(vcx, &view, DraftFocus::Value(0), "iPhone 15");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.match_count,
            Some(2),
            "a missing make and an empty make are the same camera"
        )
    });
}

#[core::prelude::v1::test]
fn editing_an_old_camera_rule_keeps_every_spelling() {
    let (dir, engine, ids) = library("sab_camera_old_rule");
    set_camera(&dir, ids[0], Some("Canon"), Some("Canon EOS R5"));
    set_camera(&dir, ids[1], Some("canon"), Some("Canon EOS R5"));
    // Saved before spellings were grouped: one stored pair.
    let old = SmartAlbumRule {
        field: RuleField::Camera,
        operator: RuleOperator::Equals,
        value: RuleValue::List(vec!["Canon".into(), "Canon EOS R5".into()]),
    };
    let album = engine
        .create_smart_album("R5", "camera", MatchMode::All, &[old])
        .unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    view.update(vcx, |app, cx| app.open_album_builder_for_edit(album, cx));
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.match_count,
            Some(2),
            "the builder shows one name, so the rule matches both spellings"
        )
    });
    view.update(vcx, |app, cx| app.save_draft_smart_album(cx));
    render_ui(vcx);
    let saved = engine.list_smart_albums();
    let RuleValue::List(parts) = &saved[0].rules[0].value else {
        panic!("a camera rule keeps a list");
    };
    let mut pairs: Vec<_> = parts.chunks(2).map(|p| p.to_vec()).collect();
    pairs.sort();
    assert_eq!(
        pairs,
        [
            vec!["Canon".to_string(), "Canon EOS R5".to_string()],
            vec!["canon".to_string(), "Canon EOS R5".to_string()],
        ],
        "saving keeps every spelling of the camera"
    );
}

#[core::prelude::v1::test]
fn camera_is_with_no_cameras_says_so() {
    let (dir, engine, ids) = library("sab_no_camera");
    for id in ids {
        set_camera(&dir, id, None, None);
    }
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);
    camera_is_row(vcx, &view);
    assert!(
        vcx.debug_bounds("album-builder-popup-text:No cameras in this library yet")
            .is_some(),
        "an empty camera list says so instead of a blank popup"
    );

    for key in ["enter", "space", "down"] {
        keystrokes(vcx, "escape");
        render_ui(vcx);
        assert!(
            vcx.debug_bounds("album-builder-popup").is_none(),
            "Esc closes the popup"
        );
        view.update(vcx, |app, _| {
            assert_eq!(app.album_draft.focus, DraftFocus::Value(0))
        });
        keystrokes(vcx, key);
        render_ui(vcx);
        assert!(
            vcx.debug_bounds("album-builder-popup-text:No cameras in this library yet")
                .is_some(),
            "{key} opens the same empty popup a click does"
        );
    }
}

#[core::prelude::v1::test]
fn keyword_chips_remove_from_the_keyboard() {
    let (_dir, engine, ids) = library("sab_token_keys");
    engine
        .add_tags_batch(&[ids[2]], &["sunset".to_string()])
        .unwrap();
    engine
        .add_tags_batch(&[ids[3]], &["city".to_string()])
        .unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    open_sheet(vcx, &view);
    render_ui(vcx);
    click(vcx, "album-rule-field-0");
    pick_option(vcx, &view, DraftFocus::Field(0), "Keywords");
    click(vcx, "album-rule-op-0");
    pick_option(vcx, &view, DraftFocus::Operator(0), "include any of");
    for tag in ["beach", "sunset", "city"] {
        // Enter opens the popup on the focused list; picking adds a chip.
        view.update(vcx, |app, cx| app.set_draft_focus(DraftFocus::Value(0), cx));
        keystrokes(vcx, "enter");
        let i = view
            .update(vcx, |app, _| app.draft_popup_options(DraftFocus::Value(0)))
            .iter()
            .position(|t| t == tag)
            .unwrap();
        for _ in 0..i {
            keystrokes(vcx, "down");
        }
        keystrokes(vcx, "enter");
    }
    let list = |vcx: &mut VisualTestContext| {
        view.update(vcx, |app, _| app.album_draft.rows[0].list.clone())
    };
    assert_eq!(list(vcx), vec!["beach", "sunset", "city"]);

    // ← ← highlights the middle chip; ⌫ removes it, not the last.
    keystrokes(vcx, "left left");
    view.update(vcx, |app, _| assert_eq!(app.album_draft.token, Some(1)));
    keystrokes(vcx, "backspace");
    assert_eq!(
        list(vcx),
        vec!["beach", "city"],
        "⌫ removes the highlighted chip"
    );
    // ← once more highlights the last; → past it clears the highlight.
    keystrokes(vcx, "left right");
    view.update(vcx, |app, _| assert_eq!(app.album_draft.token, None));
    keystrokes(vcx, "left left left backspace");
    assert_eq!(list(vcx), vec!["city"], "← stops at the first chip");
}

#[core::prelude::v1::test]
fn chip_highlight_does_not_follow_focus_to_another_row() {
    let (_dir, engine, _ids) = library("sab_token_stale");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    open_sheet(vcx, &view);
    view.update(vcx, |app, cx| {
        let keywords = |list: &[&str]| {
            let mut row = crate::app::smart_draft::DraftRow::new(RuleField::Tag);
            row.set_operator(RuleOperator::AnyOf);
            row.list = list.iter().map(|t| t.to_string()).collect();
            row
        };
        app.album_draft.rows = vec![keywords(&["a", "b"]), keywords(&["c", "d"])];
        app.refresh_draft_preview(cx);
        app.set_draft_focus(DraftFocus::Value(0), cx);
    });
    render_ui(vcx);
    keystrokes(vcx, "left left");
    view.update(vcx, |app, _| assert_eq!(app.album_draft.token, Some(0)));

    // A click on row 1's box moves focus there; row 0's highlight must not.
    click(vcx, "album-rule-value-1");
    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.focus, DraftFocus::Value(1));
        assert_eq!(
            app.album_draft.token, None,
            "the highlight stays with its row"
        );
    });
    keystrokes(vcx, "backspace");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.rows[1].list,
            vec!["c".to_string()],
            "⌫ removes row 1's last chip, not one the user never chose"
        )
    });

    // Closing and reopening starts without a highlight.
    view.update(vcx, |app, cx| {
        app.set_draft_focus(DraftFocus::Value(0), cx);
    });
    keystrokes(vcx, "left");
    view.update(vcx, |app, cx| {
        app.close_album_builder(cx);
        app.open_album_builder(cx);
        assert_eq!(
            app.album_draft.token, None,
            "a new session has no highlight"
        );
    });
}

#[core::prelude::v1::test]
fn too_many_keywords_block_save() {
    let (_dir, engine, _ids) = library("sab_too_many_keywords");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    view.update(vcx, |app, cx| {
        let mut row = crate::app::smart_draft::DraftRow::new(RuleField::Tag);
        row.set_operator(RuleOperator::AnyOf);
        row.list = (0..1_001).map(|i| format!("k{i}")).collect();
        app.album_draft.rows = vec![row];
        app.refresh_draft_preview(cx);
        app.save_draft_smart_album(cx);
        assert_eq!(
            app.album_draft.problem.as_deref(),
            Some("Too many keywords in this album"),
            "the footer says why"
        );
        assert!(app.album_draft.modal_open, "OK refuses to save it");
    });
    assert!(engine.list_smart_albums().is_empty());
}

/// Opens the builder at 1200x900 with `rows` conditions.
fn sheet_with_rows(vcx: &mut VisualTestContext, view: &Entity<LuminaApp>, rows: usize) {
    vcx.simulate_resize(gpui::size(gpui::px(1200.0), gpui::px(900.0)));
    open_sheet(vcx, view);
    view.update(vcx, |app, cx| {
        while app.album_draft.rows.len() < rows {
            let last = app.album_draft.rows.len() - 1;
            app.add_draft_row_after(last, cx);
        }
        // Back to the top: adding rows scrolled to the last one.
        app.set_draft_focus(DraftFocus::Field(0), cx);
    });
    render_ui(vcx);
}

#[core::prelude::v1::test]
fn many_conditions_scroll_inside_a_dialog_that_fits_the_window() {
    let (_dir, engine, _ids) = library("sab_many_rows");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    sheet_with_rows(vcx, &view, 15);

    let card = vcx.debug_bounds("album-builder-card").unwrap();
    assert!(
        f32::from(card.size.height) <= 900.0 - 80.0,
        "the dialog is at most the window height − 80: {:?}",
        card.size.height
    );
    for selector in ["album-builder-close", "album-builder-save"] {
        let b = vcx.debug_bounds(selector).unwrap();
        assert!(
            card.contains(&b.origin) && card.contains(&b.bottom_right()),
            "{selector} stays visible inside the dialog: {b:?} in {card:?}"
        );
    }
    let overflow = view.update(vcx, |app, _| app.album_draft.scroll.max_offset().y);
    assert!(
        overflow > gpui::px(0.0),
        "15 conditions overflow the conditions box, which scrolls"
    );
}

#[core::prelude::v1::test]
fn tab_to_a_row_below_the_fold_scrolls_it_into_view() {
    let (_dir, engine, _ids) = library("sab_tab_scroll");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    sheet_with_rows(vcx, &view, 15);

    // Shift-Tab from row 0: AddGroup, Match, 4 Presets, Pin, Title, Icon, wrap to Save, Cancel, row 14's Add.
    let rows = vcx.debug_bounds("album-builder-conditions").unwrap();
    let add = vcx.debug_bounds("album-rule-add-14").unwrap();
    assert!(add.top() > rows.bottom(), "row 14 starts below the fold");
    keystrokes(
        vcx,
        "shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab",
    );
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.focus, DraftFocus::Add(14))
    });
    render_ui(vcx);
    render_ui(vcx);
    let rows = vcx.debug_bounds("album-builder-conditions").unwrap();
    let add = vcx.debug_bounds("album-rule-add-14").unwrap();
    assert!(
        add.top() >= rows.top() && add.bottom() <= rows.bottom(),
        "the focused control is scrolled into the conditions box: {add:?} in {rows:?}"
    );
}

#[core::prelude::v1::test]
fn a_popup_on_the_bottom_row_scrolls_into_view() {
    let (_dir, engine, _ids) = library("sab_popup_scroll");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    sheet_with_rows(vcx, &view, 15);

    // Open it from state: the row-14 picker is below the fold, so a click cannot reach it.
    view.update(vcx, |app, cx| {
        app.toggle_draft_popup(DraftFocus::Field(14), cx)
    });
    render_ui(vcx);
    render_ui(vcx);
    let rows = vcx.debug_bounds("album-builder-conditions").unwrap();
    let popup = vcx.debug_bounds("album-builder-popup").expect("popup");
    assert!(
        popup.top() >= rows.top() && popup.bottom() <= rows.bottom(),
        "the bottom row's popup is scrolled into the conditions box: {popup:?} in {rows:?}"
    );
}

#[core::prelude::v1::test]
fn removing_the_last_condition_matches_everything() {
    let (_dir, engine, _ids) = library("sab_v3_empty");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);

    click(vcx, "album-rule-remove-0");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(app.album_draft.rows.is_empty(), "− works on the last row");
        assert_eq!(app.album_draft.match_count, Some(4), "every item matches");
        assert_eq!(app.album_draft.focus, DraftFocus::Add(0));
    });
    assert!(vcx.debug_bounds("album-builder-empty").is_some());

    // Keyboard: Space on the focused Add brings a condition back.
    keystrokes(vcx, "space");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.rows.len(), 1);
        assert_eq!(app.album_draft.match_count, Some(2));
    });
    click(vcx, "album-rule-remove-0");
    keystrokes(vcx, "secondary-enter");
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1, "a no-condition album saves");
    assert!(saved[0].rules.is_empty());
    view.update(vcx, |app, _| assert_eq!(app.get_active_count(), 4));

    // Reopening for edit keeps it empty; OK (e.g. a rename) must not add a rule.
    view.update(vcx, |app, cx| app.edit_selected_smart_album(cx));
    view.update(vcx, |app, _| {
        assert!(app.album_draft.rows.is_empty(), "no default row on edit")
    });
    keystrokes(vcx, "x secondary-enter");
    let saved = engine.list_smart_albums();
    assert!(saved[0].rules.is_empty(), "the edit kept every item");
}

#[core::prelude::v1::test]
fn a_top_level_condition_can_be_added_back_beside_a_sub_group() {
    let (_dir, engine, _ids) = library("sab_add_beside_group");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);
    render_ui(vcx);
    click(vcx, "album-builder-add-group");
    render_ui(vcx);
    while view.read_with(vcx, |app, _| !app.album_draft.rows.is_empty()) {
        click(vcx, "album-rule-remove-0");
        render_ui(vcx);
    }
    view.update(vcx, |app, _| {
        assert!(app.album_draft.sub_group.is_some(), "the sub-group stays");
        assert_eq!(app.album_draft.focus, DraftFocus::Add(0));
    });
    assert!(
        vcx.debug_bounds("album-rule-add-empty").is_some(),
        "with no top-level rows left beside a sub-group, a visible + must still add one"
    );

    // Mouse: the + brings a top-level condition back.
    click(vcx, "album-rule-add-empty");
    render_ui(vcx);
    view.update(vcx, |app, _| assert_eq!(app.album_draft.rows.len(), 1));

    // Keyboard: remove it again, then Space on the focused + adds it back.
    click(vcx, "album-rule-remove-0");
    render_ui(vcx);
    keystrokes(vcx, "space");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.rows.len(),
            1,
            "the focused + is reachable from the keyboard"
        )
    });
}

#[core::prelude::v1::test]
fn save_search_opens_prefilled_builder_and_creates_album() {
    let (_dir, engine, _ids) = library("sab_save_search");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let query = "photo is:favorite";
    let listed = |app: &LuminaApp| {
        use crate::app::command_palette::{CommandId, PaletteTarget};
        app.palette_rows()
            .iter()
            .any(|row| row.target == PaletteTarget::Command(CommandId::SaveSearch))
    };
    view.update(vcx, |app, _| {
        app.command_query = "save search".into();
        assert!(!listed(app), "no search to save: the command is hidden");
        app.search_query = "   ".into();
        assert!(!listed(app), "a blank search is not saveable either");
        app.search_query.clear();
        app.command_query.clear();
    });

    click(vcx, "search-input");
    type_text(vcx, query);
    let search_count = view.update(vcx, |app, _| {
        assert_eq!(app.search_query, query);
        app.get_active_count()
    });
    assert_eq!(search_count, 2, "the two favourites match the search");
    for _ in 0..2 {
        if view.update(vcx, |app, _| app.search_focused) {
            keystrokes(vcx, "escape");
        }
    }
    focus_app(vcx, &view);

    keystrokes(vcx, "secondary-k s a v e space s e a r c h enter");
    view.update(vcx, |app, _| {
        assert!(
            app.album_draft.modal_open,
            "⌘K Save Search opens the builder"
        );
        assert_eq!(app.album_draft.editing_album_id, None, "a new album");
        assert_eq!(app.album_draft.album_title, query, "the query is the title");
        assert_eq!(
            app.draft_rules(),
            Some(vec![SmartAlbumRule {
                field: RuleField::Query,
                operator: RuleOperator::Equals,
                value: RuleValue::Text(query.into()),
            }]),
            "one Query rule holding the raw search text"
        );
        assert_eq!(
            app.album_draft.match_count,
            Some(search_count),
            "the preview counts what the search showed"
        );
    });

    keystrokes(vcx, "secondary-enter");
    view.update(vcx, |app, _| {
        assert!(!app.album_draft.modal_open, "OK saves and closes the sheet");
        let album = app.user_smart_albums.first().expect("album saved");
        assert_eq!(app.selection, AlbumSelection::User(album.id));
        assert_eq!(
            app.user_album_counts.get(&album.id).copied(),
            Some(search_count),
            "the sidebar row shows the search's count"
        );
        assert_eq!(app.get_active_count(), search_count);
    });
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1, "the album is persisted in the catalog");
    assert_eq!(
        saved[0].rules[0].value,
        RuleValue::Text(query.into()),
        "the raw query text is stored"
    );
}

#[core::prelude::v1::test]
fn save_search_title_is_cut_on_a_char_boundary() {
    assert_eq!(
        crate::app::album_builder_actions::saved_search_title(&"é".repeat(70)),
        "é".repeat(60),
        "at most 60 characters, never a split character"
    );
    assert_eq!(
        crate::app::album_builder_actions::saved_search_title("  sunset  "),
        "sunset"
    );
}

#[core::prelude::v1::test]
fn saved_search_counts_follow_caption_and_location_edits() {
    let (_dir, engine, ids) = library("sab_saved_counts");
    let saved = |text: &str| {
        engine
            .create_smart_album(
                text,
                "sparkles",
                MatchMode::All,
                &[SmartAlbumRule {
                    field: RuleField::Query,
                    operator: RuleOperator::Equals,
                    value: RuleValue::Text(text.into()),
                }],
            )
            .expect("create saved search")
            .id
    };
    let sunset = saved("sunset");
    let located = saved("has:location");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    let counts = |vcx: &mut VisualTestContext| {
        view.update(vcx, |app, _| {
            (
                app.user_album_counts.get(&sunset).copied(),
                app.user_album_counts.get(&located).copied(),
            )
        })
    };
    assert_eq!(counts(vcx), (Some(0), Some(0)), "nothing matches yet");

    view.update(vcx, |app, cx| {
        app.selected_item = engine.get_item_by_id(ids[2]);
        app.start_caption_input(cx);
        app.caption.input_buffer = "Sunset over the bay".into();
        app.commit_caption_input(cx);
    });
    assert_eq!(
        counts(vcx),
        (Some(1), Some(0)),
        "a caption edit alone refreshes saved-search counts"
    );
    view.update(vcx, |app, cx| {
        app.start_location_input(cx);
        app.caption.location_input_buffer = "48.8566, 2.3522".into();
        app.commit_location_input(cx);
    });
    assert_eq!(
        counts(vcx),
        (Some(1), Some(1)),
        "a location edit alone refreshes saved-search counts"
    );

    view.update(vcx, |app, cx| {
        app.select_all(cx);
        app.apply_batch_caption(Some("sunset glow".into()), cx);
    });
    assert_eq!(
        counts(vcx),
        (Some(4), Some(1)),
        "a batch caption edit refreshes saved-search counts"
    );
    view.update(vcx, |app, cx| {
        app.apply_batch_location("35.6762, 139.6503", cx);
    });
    assert_eq!(
        counts(vcx),
        (Some(4), Some(4)),
        "a batch location edit refreshes saved-search counts"
    );
}

/// The placeholder the smart-album input shows while it is empty.
fn draft_placeholder(vcx: &mut VisualTestContext, view: &Entity<LuminaApp>) -> String {
    view.update(vcx, |app, cx| {
        match app.field_input_for(crate::app::text_input::TextTarget::AlbumDraft) {
            Some(crate::app::text_input::FieldEditor::Line(state)) => {
                state.read(cx).presentation().placeholder().to_string()
            }
            _ => panic!("a smart-album field takes typing"),
        }
    })
}

#[core::prelude::v1::test]
fn focused_empty_name_field_shows_the_untitled_placeholder() {
    let (_dir, engine, _ids) = library("sab_placeholder");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    open_sheet(vcx, &view);
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(
            app.album_draft.album_title.is_empty(),
            "a new album has no name"
        )
    });
    assert_eq!(
        draft_placeholder(vcx, &view),
        "Untitled Smart Album",
        "the name field is focused on open and must still show its placeholder"
    );

    // A condition's value is the same input target: it gets no name hint.
    view.update(vcx, |app, cx| {
        app.album_draft.rows[0] = crate::app::smart_draft::DraftRow::new(RuleField::Date);
        app.set_draft_focus(DraftFocus::Value(0), cx);
    });
    render_ui(vcx);
    assert_eq!(
        draft_placeholder(vcx, &view),
        "",
        "a condition value field does not show the album-name placeholder"
    );

    view.update(vcx, |app, cx| app.set_draft_focus(DraftFocus::Title, cx));
    render_ui(vcx);
    assert_eq!(
        draft_placeholder(vcx, &view),
        "Untitled Smart Album",
        "back on the name field the placeholder returns"
    );
}

#[core::prelude::v1::test]
fn preview_queries_run_off_the_ui_thread_and_stale_results_are_dropped() {
    use crate::app::smart_draft::DraftRow;
    let beach = || {
        let mut row = DraftRow::new(RuleField::Tag);
        row.set_operator(RuleOperator::AnyOf);
        row.list = vec!["beach".to_string()];
        row
    };
    let (_dir, engine, _ids) = library("sab_background_preview");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    open_sheet(vcx, &view);
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_count, Some(2))
    });

    // The edit returns before the query runs; the previous result stays
    // on screen until the new one lands.
    view.update(vcx, |app, cx| {
        app.album_draft.rows = vec![beach()];
        app.refresh_draft_preview(cx);
        assert_eq!(
            app.album_draft.match_count,
            Some(2),
            "an edit must not query on the UI thread; the old count stays meanwhile"
        );
        assert_eq!(app.album_draft.preview.len(), 2, "the old preview stays");
    });
    vcx.run_until_parked();
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.match_count, Some(1), "the new result lands");
        assert_eq!(app.album_draft.preview.len(), 1);
    });

    // Back to "Favorite is Yes", then an invalid row before that query
    // lands: the older edit's result must not overwrite the newer state.
    view.update(vcx, |app, cx| {
        app.album_draft.rows = vec![DraftRow::new(RuleField::IsFavorite)];
        app.refresh_draft_preview(cx);
        let mut empty = beach();
        empty.list.clear();
        app.album_draft.rows = vec![empty];
        app.refresh_draft_preview(cx);
    });
    vcx.run_until_parked();
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.match_count, None,
            "a result for an older edit is dropped (latest edit wins)"
        );
        assert!(app.album_draft.preview.is_empty());
    });
}

#[core::prelude::v1::test]
fn icon_picker_selects_and_persists_icon() {
    let (_dir, engine, _ids) = library("sab_icon_picker");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);

    click(vcx, "album-builder-badge");
    assert!(
        vcx.debug_bounds("album-builder-icon-popover").is_some(),
        "clicking badge opens the icon picker popover"
    );
    click(vcx, "album-builder-icon-camera");
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.icon_name, "camera");
        assert_eq!(app.album_draft.popup, None, "picking closes the popover");
    });

    click(vcx, "album-builder-save");
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].icon_name, "camera");

    // Reopening for edit restores the saved icon.
    view.update(vcx, |app, cx| {
        app.open_album_builder_for_edit(saved[0].clone(), cx)
    });
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.icon_name, "camera");
    });
}

#[core::prelude::v1::test]
fn presets_bar_shows_for_new_albums_only() {
    let (_dir, engine, _ids) = library("sab_presets");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);

    // Preset 0: "5★ Favorites"
    click(vcx, "album-builder-preset-0");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(app.album_draft.album_title, "5★ Favorites");
        assert_eq!(app.album_draft.icon_name, "star");
        assert_eq!(app.album_draft.rows.len(), 2);
    });

    // Editing a saved album shows no presets: its rules are the point.
    let created = engine
        .create_smart_album(
            "Custom Title",
            "sparkles",
            MatchMode::All,
            &[SmartAlbumRule {
                field: RuleField::IsFavorite,
                operator: RuleOperator::Equals,
                value: RuleValue::Bool(true),
            }],
        )
        .unwrap();
    view.update(vcx, |app, cx| {
        app.close_album_builder(cx);
        app.open_album_builder_for_edit(created, cx);
    });
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("album-builder-presets").is_none(),
        "editing an existing smart album shows no presets"
    );
    // Tab never stops on a hidden preset.
    view.update(vcx, |app, cx| app.set_draft_focus(DraftFocus::Pin, cx));
    keystrokes(vcx, "tab");
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.focus,
            DraftFocus::Match,
            "Tab goes from Pin straight to Match while editing"
        );
    });
}

#[core::prelude::v1::test]
fn nested_sub_group_saves_and_reopens() {
    let (_dir, engine, ids) = library("sab_subgroup");
    engine.set_ratings(&[(ids[0], 5)]).unwrap();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    open_sheet(vcx, &view);

    assert!(
        vcx.debug_bounds("album-rule-count-0").is_none(),
        "rules carry no per-rule count; the footer has the one total"
    );

    // Add the single nested sub-group.
    click(vcx, "album-builder-add-group");
    render_ui(vcx);
    assert!(
        vcx.debug_bounds("album-builder-sub-group").is_some(),
        "nested sub-group renders"
    );
    assert!(
        vcx.debug_bounds("album-builder-add-group").is_none(),
        "at most 1 sub-group can be added"
    );

    // Change the sub-group's rule to Rating >= 5, then add a second rule in the group.
    click(vcx, "album-group-rule-field-0");
    click(vcx, "album-builder-option-4"); // Rating
    click(vcx, "album-group-rule-star-0-5");
    click(vcx, "album-group-add");
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let group = app.album_draft.sub_group.as_ref().expect("sub-group");
        assert_eq!(group.match_mode, MatchMode::Any);
        assert_eq!(group.rows.len(), 2);
        assert_eq!(app.album_draft.match_count, Some(2));
    });

    click(vcx, "album-builder-save");
    let saved = engine.list_smart_albums();
    assert_eq!(saved.len(), 1);
    assert!(saved[0].sub_group.is_some());
    assert_eq!(saved[0].sub_group.as_ref().unwrap().rules.len(), 2);

    // Reopen and verify the nested sub-group restores intact.
    view.update(vcx, |app, cx| {
        app.open_album_builder_for_edit(saved[0].clone(), cx)
    });
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let group = app
            .album_draft
            .sub_group
            .as_ref()
            .expect("reopened sub-group");
        assert_eq!(group.match_mode, MatchMode::Any);
        assert_eq!(group.rows.len(), 2);
    });
}

/// Picking an icon from the keyboard clears the preset highlight, as a click
/// does: the draft no longer matches the preset.
#[core::prelude::v1::test]
fn keyboard_icon_pick_clears_the_active_preset() {
    let (_dir, engine, _ids) = library("sab_icon_keys_preset");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    open_sheet(vcx, &view);
    click(vcx, "album-builder-preset-0");
    let before = view.update(vcx, |app, cx| {
        assert!(app.album_draft.active_preset.is_some(), "test premise");
        app.set_draft_focus(DraftFocus::Icon, cx);
        app.album_draft.icon_name.clone()
    });
    keystrokes(vcx, "enter");
    view.update(vcx, |app, _| {
        assert!(app.album_draft.popup.is_some(), "↵ opens the icon picker")
    });
    keystrokes(vcx, "down enter");
    view.update(vcx, |app, _| {
        assert_ne!(
            app.album_draft.icon_name, before,
            "the keys pick another icon"
        );
        assert_eq!(
            app.album_draft.active_preset, None,
            "an icon picked from the keyboard must clear the preset highlight"
        );
    });
}

/// Tabbing into the nested sub-group below the fold scrolls it into the
/// conditions box, as it does for top-level rows.
#[core::prelude::v1::test]
fn tab_into_a_nested_row_below_the_fold_scrolls_it_into_view() {
    let (_dir, engine, _ids) = library("sab_group_scroll");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    sheet_with_rows(vcx, &view, 15);
    view.update(vcx, |app, cx| {
        app.add_draft_sub_group(cx);
        app.set_draft_focus(DraftFocus::Field(0), cx);
    });
    render_ui(vcx);
    render_ui(vcx);
    let rows = vcx.debug_bounds("album-builder-conditions").unwrap();
    let field = vcx.debug_bounds("album-group-rule-field-0").unwrap();
    assert!(
        field.top() > rows.bottom(),
        "test premise: the group starts below the fold"
    );

    // Shift-Tab from row 0: Match, 4 Presets, Pin, Title, Icon, wrap to
    // Save, Cancel, then the group's last control (its row's remove).
    keystrokes(
        vcx,
        "shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab",
    );
    view.update(vcx, |app, _| {
        assert!(
            matches!(app.album_draft.focus, DraftFocus::GroupRowRemove(0)),
            "focus is on the nested row: {:?}",
            app.album_draft.focus
        )
    });
    render_ui(vcx);
    render_ui(vcx);
    let rows = vcx.debug_bounds("album-builder-conditions").unwrap();
    let field = vcx.debug_bounds("album-group-rule-field-0").unwrap();
    assert!(
        field.top() >= rows.top() && field.bottom() <= rows.bottom(),
        "the focused nested row must be scrolled into the conditions box: {field:?} in {rows:?}"
    );
}

/// The icon picker overlaps the presets bar, which comes later in the card:
/// a click on an icon over a preset chip picks the icon, not the preset.
/// (The picker is also deferred so it paints above them; headless tests
/// cannot see paint order, so only the click is checked here.)
#[core::prelude::v1::test]
fn a_click_on_an_icon_over_a_preset_picks_the_icon() {
    let (_dir, engine, _ids) = library("sab_icon_layer");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    open_sheet(vcx, &view);
    click(vcx, "album-builder-badge");
    render_ui(vcx);
    let chips: Vec<_> = (0..8)
        .filter_map(|i| vcx.debug_bounds(leak(format!("album-builder-preset-{i}"))))
        .collect();
    let over = crate::app::smart_draft::SMART_ALBUM_ICONS
        .iter()
        .map(|(id, _, _)| *id)
        .find(|id| {
            vcx.debug_bounds(leak(format!("album-builder-icon-{id}")))
                .is_some_and(|b| chips.iter().any(|chip| chip.contains(&b.center())))
        })
        .expect("test premise: an icon sits over a preset chip");
    click(vcx, leak(format!("album-builder-icon-{over}")));
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.icon_name, over,
            "a click on the icon picks it, not what is painted under it"
        );
        assert_eq!(app.album_draft.active_preset, None, "no preset was applied");
    });
}

/// In a sub-group taller than the conditions box, Tab scrolls to the
/// focused nested row itself, not to the top of the group.
#[core::prelude::v1::test]
fn tab_through_a_tall_sub_group_keeps_the_focused_row_in_view() {
    let (_dir, engine, _ids) = library("sab_tall_group");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    sheet_with_rows(vcx, &view, 1);
    vcx.simulate_resize(gpui::size(gpui::px(1200.0), gpui::px(700.0)));
    view.update(vcx, |app, cx| {
        app.add_draft_sub_group(cx);
        while app.album_draft.sub_group.as_ref().unwrap().rows.len() < 14 {
            app.add_draft_group_row(cx);
        }
        app.set_draft_focus(DraftFocus::GroupField(0), cx);
    });
    render_ui(vcx);
    render_ui(vcx);
    let rows = vcx.debug_bounds("album-builder-conditions").unwrap();
    let group = vcx.debug_bounds("album-builder-sub-group").unwrap();
    assert!(
        group.size.height > rows.size.height,
        "test premise: the sub-group is taller than the conditions box"
    );

    for _ in 0..200 {
        let focus = view.update(vcx, |app, _| app.album_draft.focus);
        if focus == DraftFocus::GroupField(12) {
            break;
        }
        keystrokes(vcx, "tab");
        render_ui(vcx);
    }
    view.update(vcx, |app, _| {
        assert_eq!(
            app.album_draft.focus,
            DraftFocus::GroupField(12),
            "Tab reaches row 12"
        )
    });
    render_ui(vcx);
    let rows = vcx.debug_bounds("album-builder-conditions").unwrap();
    let field = vcx.debug_bounds("album-group-rule-field-12").unwrap();
    assert!(
        field.top() >= rows.top() && field.bottom() <= rows.bottom(),
        "the focused nested row must be in view, not the group's top: {field:?} in {rows:?}"
    );
}

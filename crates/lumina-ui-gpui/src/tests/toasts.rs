//! UI automation for the bottom-right toast: rendering, undo, dismissal, and
//! stale-timer handling.

use super::helpers::{app_with_library, click, focus_app, keystrokes, render_ui, seed_library};
use crate::*;
use std::time::Duration;

#[core::prelude::v1::test]
fn toast_renders_with_message_and_dismiss_control() {
    let (_temp_dir, engine) = seed_library("render", 4);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);

    view.update(vcx, |app, cx| app.show_toast("Exported 4 items", cx));
    render_ui(vcx);

    assert!(vcx.debug_bounds("toast").is_some(), "toast must be painted");
    assert!(
        vcx.debug_bounds("toast-message").is_some(),
        "toast must render its message"
    );
    assert!(
        vcx.debug_bounds("toast-dismiss").is_some(),
        "toast must expose a dismiss control"
    );
    assert!(
        vcx.debug_bounds("toast-action").is_none(),
        "a non-reversible action must not offer Undo"
    );
    view.update(vcx, |app, _| {
        let toast = app.toast.current().expect("toast state must be visible");
        assert_eq!(toast.message, "Exported 4 items");
        assert!(toast.action.is_none());
    });

    click(vcx, "toast-dismiss");
    view.update(vcx, |app, _| {
        assert!(
            app.toast.current().is_none(),
            "dismiss must clear the toast"
        );
    });
    render_ui(vcx);

    assert!(
        vcx.debug_bounds("toast").is_none(),
        "a dismissed toast is no longer painted"
    );

    // A later toast renders with only its own message.
    view.update(vcx, |app, cx| app.show_toast("Second action", cx));
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(
            app.toast.current().map(|toast| toast.message.as_str()),
            Some("Second action"),
            "a new toast must replace the dismissed one"
        );
    });
    assert!(vcx.debug_bounds("toast").is_some());
}

#[core::prelude::v1::test]
fn toast_undo_invokes_undo_last() {
    let (_temp_dir, engine) = seed_library("undo", 3);
    let item = engine.get_item_slice(0..1)[0].clone();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);

    view.update(vcx, |app, cx| {
        app.selected_item = Some(item.clone());
        app.selected_indices.insert(0);
        app.batch_add_tag("travel".to_string(), cx);
        // Reversible actions call this immediately after pushing their undo entry.
        app.show_undo_toast("Added tag \"travel\"", cx);
    });
    render_ui(vcx);

    assert!(
        vcx.debug_bounds("toast-action").is_some(),
        "a toast for an undoable action must offer Undo"
    );
    view.update(vcx, |app, _| {
        assert!(
            app.selected_item_tags.contains(&"travel".to_string()),
            "tag should be applied before Undo"
        );
    });

    click(vcx, "toast-action");
    view.update(vcx, |app, _| {
        assert!(
            !app.selected_item_tags.contains(&"travel".to_string()),
            "toast Undo must run undo_last and restore the previous tags"
        );
        let toast = app
            .toast
            .current()
            .expect("undo should confirm with a fresh toast");
        assert!(
            toast.message.starts_with("Undid"),
            "got {:?}",
            toast.message
        );
        assert!(
            toast.action.is_none(),
            "an undo does not push another undo entry"
        );
    });
}

#[core::prelude::v1::test]
fn toast_rating_and_tag_hooks_offer_undo() {
    let (_temp_dir, engine) = seed_library("hooks", 3);
    let item = engine.get_item_slice(0..1)[0].clone();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);

    view.update(vcx, |app, cx| {
        app.selected_item = Some(item.clone());
        app.selected_indices.insert(0);
        app.set_rating_selected(4, cx);
    });
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let toast = app
            .toast
            .current()
            .expect("rating must confirm with a toast");
        assert_eq!(toast.message, "Rated 1 item", "one item, not \"item(s)\"");
        assert!(toast.action.is_some(), "rating must offer Undo");
        assert_eq!(app.get_item_rating(&item), 4);
    });

    view.update(vcx, |app, cx| app.batch_add_tag("travel".to_string(), cx));
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let toast = app
            .toast
            .current()
            .expect("adding a tag must confirm with a toast");
        assert_eq!(toast.message, "Added tag \"travel\"");
        assert!(toast.action.is_some(), "tag add must offer Undo");
        assert!(
            app.selected_item_tags.contains(&"travel".to_string()),
            "the tag must be applied before Undo"
        );
    });

    // The toast's Undo reverses the most recent reversible action.
    click(vcx, "toast-action");
    view.update(vcx, |app, _| {
        assert!(
            !app.selected_item_tags.contains(&"travel".to_string()),
            "toast Undo must remove the tag"
        );
        assert!(
            app.toast
                .current()
                .is_some_and(|toast| toast.message.starts_with("Undid")),
            "undo must confirm with a fresh toast"
        );
    });
}

#[core::prelude::v1::test]
fn escape_dismisses_toast_without_stealing_modal_or_viewer_escape() {
    let (_temp_dir, engine) = seed_library("escape_toast", 2);
    let item = engine.get_item_slice(0..1)[0].clone();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);

    // Grid: Escape dismisses the toast before the grid's own Escape chain.
    view.update(vcx, |app, cx| {
        app.select_item(item.clone(), cx);
        app.show_toast("Saved", cx);
    });
    render_ui(vcx);
    focus_app(vcx, &view);
    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| {
        assert!(
            app.toast.current().is_none(),
            "Escape must dismiss a visible toast"
        );
        assert!(
            app.selected_item.is_some(),
            "toast dismissal must consume Escape before grid selection clearing"
        );
    });

    // Modal: Escape still closes the dialog first and leaves the toast alone.
    view.update(vcx, |app, cx| {
        app.show_toast("Saved", cx);
        app.open_album_builder(cx);
    });
    render_ui(vcx);
    focus_app(vcx, &view);
    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| {
        assert!(
            !app.album_draft.modal_open,
            "Escape must close the modal first"
        );
        assert!(
            app.toast.current().is_some(),
            "modal Escape must not dismiss the toast beneath it"
        );
    });
    focus_app(vcx, &view);
    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| {
        assert!(
            app.toast.current().is_none(),
            "a later Escape must dismiss the toast"
        );
    });

    // Viewer: Escape still closes the viewer and the toast survives it.
    view.update(vcx, |app, cx| {
        app.show_toast("Saved", cx);
        app.open_viewer(item.clone(), cx);
    });
    render_ui(vcx);
    focus_app(vcx, &view);
    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| {
        assert!(
            !app.is_fullscreen_viewer,
            "Escape must still close the viewer"
        );
        assert!(
            app.toast.current().is_some(),
            "viewer Escape must not dismiss the toast"
        );
    });
    focus_app(vcx, &view);
    keystrokes(vcx, "escape");
    view.update(vcx, |app, _| {
        assert!(
            app.toast.current().is_none(),
            "the grid Escape after the viewer must dismiss the toast"
        );
    });
}

#[core::prelude::v1::test]
fn toast_auto_dismisses_and_a_replaced_timer_is_stale() {
    let (_temp_dir, engine) = seed_library("timer", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);

    view.update(vcx, |app, cx| app.show_toast("First", cx));
    render_ui(vcx);
    // Advance most of the way through the first toast's lifetime.
    vcx.executor().advance_clock(Duration::from_secs(3));
    view.update(vcx, |app, cx| app.show_toast("Second", cx));
    render_ui(vcx);

    // The first toast's timer fires here; it must not clear its replacement.
    vcx.executor().advance_clock(Duration::from_secs(2));
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(
            app.toast.current().map(|toast| toast.message.as_str()),
            Some("Second"),
            "a stale timer must not dismiss a newer toast"
        );
    });
    assert!(
        vcx.debug_bounds("toast").is_some(),
        "replacement toast must stay painted"
    );

    // The replacement then expires on its own clock.
    vcx.executor()
        .advance_clock(crate::views::toast::TOAST_DURATION);
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(
            app.toast.current().is_none(),
            "toast must auto-dismiss after its timeout"
        );
    });
}

#[core::prelude::v1::test]
fn toast_export_and_import_success_are_hooked() {
    let (temp_dir, engine) = seed_library("actions", 3);
    let item = engine.get_item_slice(0..1)[0].clone();
    let destination = temp_dir.join("exported");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);

    view.update(vcx, |app, cx| {
        app.selected_item = Some(item.clone());
        app.export_to_folder(
            destination.clone(),
            lumina_core::ExportPreset::Originals,
            cx,
        );
    });
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let toast = app
            .toast
            .current()
            .expect("export must confirm with a toast");
        assert!(
            toast.message.contains("Exported"),
            "got {:?}",
            toast.message
        );
        assert!(toast.action.is_none(), "export is not reversible");
        assert!(
            app.last_action
                .as_deref()
                .unwrap_or("")
                .contains("Exported"),
            "status-bar feedback must be preserved"
        );
    });
    assert!(vcx.debug_bounds("toast").is_some());

    lumina_core::write_sidecar(
        &item.path,
        &lumina_core::SidecarMetadata {
            title: Some("Imported title".to_string()),
            caption: None,
            rating: Some(4),
            color_label: 0,
            tags: vec!["imported".to_string()],
            ..Default::default()
        },
    )
    .unwrap();
    view.update(vcx, |app, cx| {
        app.import_sidecars_selected(cx);
    });
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let toast = app
            .toast
            .current()
            .expect("import must confirm with a toast");
        assert!(
            toast.message.contains("Imported"),
            "got {:?}",
            toast.message
        );
        assert!(
            toast.action.is_none(),
            "import is informational, not undoable"
        );
    });
}

#[core::prelude::v1::test]
fn toast_kinds_show_accent_title_subtitle_and_action() {
    use crate::views::toast::{ToastAction, ToastKind};

    let (_temp_dir, engine) = seed_library("kinds", 3);
    let item = engine.get_item_slice(0..1)[0].clone();
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    // Room for the toast inside the window, so the pointer can rest on it.
    vcx.simulate_resize(gpui::size(gpui::px(1440.0), gpui::px(900.0)));

    view.update(vcx, |app, cx| {
        app.selected_item = Some(item.clone());
        app.selected_indices.insert(0);
        app.batch_add_tag("travel".to_string(), cx);
        app.show_toast_kind(
            ToastKind::Positive,
            "Added tag \"travel\"",
            Some("1 item"),
            Some(ToastAction::Undo),
            cx,
        );
    });
    render_ui(vcx);

    for selector in [
        "toast-accent",
        "toast-message",
        "toast-subtitle",
        "toast-action",
        "toast-action-text:Undo",
        "toast-icon-positive",
    ] {
        assert!(
            vcx.debug_bounds(selector).is_some(),
            "a toast with a subtitle and an action must render {selector:?}"
        );
    }
    let toast = vcx.debug_bounds("toast").expect("toast renders");
    // The 3 px kind accent is the left border of a quad the size of the
    // card, so its corners follow the card's 9 px inner curve. A 3 px wide
    // quad would clamp them to 1.5 px and run straight past the curve.
    let accent = vcx.debug_bounds("toast-accent").unwrap();
    assert!(
        f32::from(accent.size.width) >= f32::from(toast.size.width) - 2.0
            && f32::from(accent.size.height) >= f32::from(toast.size.height) - 2.0,
        "the accent spans the card inside its 1 px border, got {accent:?} in {toast:?}"
    );
    view.update(vcx, |app, _| {
        let toast = app.toast.current().unwrap();
        assert_eq!(toast.kind, ToastKind::Positive);
        assert_eq!(toast.subtitle.as_deref(), Some("1 item"));
    });

    // The action runs its handler: Undo reverses the tag.
    click(vcx, "toast-action");
    view.update(vcx, |app, _| {
        assert!(
            !app.selected_item_tags.contains(&"travel".to_string()),
            "the Undo action must run undo_last"
        );
    });

    // A refusal shows a warning toast: warning kind and icon, accent, no
    // action or subtitle row.
    view.update(vcx, |app, cx| {
        // An open sort menu refuses the template editor.
        app.sort_menu_open = true;
        app.open_template_editor(cx);
        app.sort_menu_open = false;
    });
    render_ui(vcx);
    view.update(vcx, |app, _| {
        let toast = app.toast.current().unwrap();
        assert_eq!(
            toast.kind,
            ToastKind::Warning,
            "a refused template editor is a warning, not a success"
        );
        assert!(toast.action.is_none());
    });
    assert!(vcx.debug_bounds("toast-accent").is_some());
    assert!(
        vcx.debug_bounds("toast-icon-warning").is_some(),
        "a warning toast shows the warning icon"
    );
    assert!(vcx.debug_bounds("toast-icon-positive").is_none());
    assert!(vcx.debug_bounds("toast-subtitle").is_none());
    assert!(vcx.debug_bounds("toast-action").is_none());

    // A toast replacing one under the resting pointer keeps the hover hold.
    // The Undo click left the pointer over the toast without a move event,
    // so step off and back on.
    let toast = vcx.debug_bounds("toast").unwrap();
    let away = gpui::point(gpui::px(5.0), gpui::px(5.0));
    vcx.simulate_mouse_move(away, None, gpui::Modifiers::none());
    vcx.simulate_mouse_move(toast.center(), None, gpui::Modifiers::none());
    view.update(vcx, |app, cx| {
        app.show_toast_kind(ToastKind::Warning, "Replaced", Some("held"), None, cx)
    });
    render_ui(vcx);
    vcx.executor()
        .advance_clock(crate::views::toast::TOAST_DURATION * 2);
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(
            app.toast
                .current()
                .is_some_and(|t| t.hovered && t.message == "Replaced"),
            "a replaced toast under the pointer must stay held"
        );
    });
}

#[core::prelude::v1::test]
fn refusals_show_warning_toast_not_success() {
    use crate::views::toast::ToastKind;

    let (_temp_dir, engine) = seed_library("refusals", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);

    // Nothing is selected, no smart album is open, no search is typed and
    // no import runs, so each action refuses and changes nothing.
    type Refusal = fn(&mut LuminaApp, &mut Context<LuminaApp>);
    let refusals: [(&str, Refusal); 7] = [
        ("new album", |app, cx| app.new_album_with_selection(cx)),
        ("album picker", |app, cx| app.open_album_picker(cx)),
        ("edit smart album", |app, cx| {
            app.edit_selected_smart_album(cx)
        }),
        ("delete smart album", |app, cx| {
            app.delete_selected_smart_album(cx)
        }),
        ("save search", |app, cx| {
            app.save_current_search_as_album(cx)
        }),
        ("cancel import", |app, cx| app.cancel_running_import(cx)),
        ("compare", |app, cx| app.open_compare(cx)),
    ];
    for (name, refuse) in refusals {
        view.update(vcx, |app, cx| {
            app.dismiss_toast(cx);
            refuse(app, cx);
        });
        render_ui(vcx);
        view.update(vcx, |app, _| {
            let toast = app
                .toast
                .current()
                .unwrap_or_else(|| panic!("{name}: a refusal must say why"));
            assert_eq!(
                toast.kind,
                ToastKind::Warning,
                "{name}: a refusal ({:?}) must not show the success check",
                toast.message
            );
        });
        assert!(
            vcx.debug_bounds("toast-icon-warning").is_some(),
            "{name}: a refusal shows the warning icon"
        );
    }
}

#[core::prelude::v1::test]
fn actionable_toast_does_not_auto_dismiss() {
    let (_temp_dir, engine) = seed_library("actionable_toast", 1);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);

    view.update(vcx, |app, cx| {
        app.show_undo_toast("Rotated 1 item", cx);
    });
    render_ui(vcx);
    vcx.executor()
        .advance_clock(crate::views::toast::TOAST_DURATION * 2);
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert!(
            app.toast.current().is_some(),
            "actionable toasts must stay until acted on or dismissed"
        );
    });
}

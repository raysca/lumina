//! Export presets: File > Export as JPEG… asks for a folder and
//! writes clean JPEGs there.

use lumina_core::ExportPreset;

use crate::app::library::EXPORT_PICKS;
use crate::app::types::UiMessage;
use crate::tests::helpers::*;
use crate::tests::helpers::{app_with_library, render_ui, seed_library_undecodable};
use crate::*;

#[core::prelude::v1::test]
fn export_as_jpeg_uses_picked_folder() {
    let (dir, engine) = seed_library_undecodable("export_jpeg", 1);
    // The seeded file is a stand-in; the JPEG preset decodes, so make it real.
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut bytes)
        .encode_image(&image::RgbImage::from_pixel(
            24,
            12,
            image::Rgb([200, 0, 0]),
        ))
        .unwrap();
    std::fs::write(dir.join("photo_00.jpg"), bytes).unwrap();
    // A quarter turn tells a converted JPEG (12x24) from a copied original (24x12).
    let id = engine.get_item_slice(0..1)[0].id;
    engine.set_rotations(&[(id, 1)]).unwrap();
    let destination = dir.join("picked");
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    view.update(vcx, |app, cx| app.select_all(cx));

    view.update(vcx, |app, _| {
        app.command_query = "jpeg".to_string();
        assert!(
            app.palette_rows()
                .iter()
                .any(|row| row.selector == "command-item-command.export_jpeg"),
            "the palette lists Export as JPEG…"
        );
        app.command_query.clear();
    });
    EXPORT_PICKS.with(|picks| picks.borrow_mut().clear());
    vcx.dispatch_action(crate::actions::ExportAsJpeg);
    vcx.dispatch_action(crate::actions::ExportOriginals);
    let picks = EXPORT_PICKS.with(|picks| picks.borrow().clone());
    assert_eq!(
        picks.iter().map(|pick| pick.preset).collect::<Vec<_>>(),
        vec![ExportPreset::Jpeg2048, ExportPreset::Originals],
        "each File menu item asks for a folder with its own preset"
    );

    // The folder dialog answers with the folder and what it was opened for.
    view.update(vcx, |app, cx| {
        app.handle_ui_message(
            UiMessage::ExportFolderPicked(destination.clone(), picks[0].clone()),
            cx,
        )
    });
    render_ui(vcx);
    view.update(vcx, |app, _| {
        assert_eq!(app.jobs.export, None, "the export finished");
        assert!(
            app.toast
                .current()
                .is_some_and(|t| t.message.starts_with("Exported 1")),
            "the existing export toast reports the result, got {:?}",
            app.toast.current().map(|t| &t.message)
        );
    });
    let written: Vec<String> = std::fs::read_dir(&destination)
        .expect("the export writes into the picked folder")
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        written,
        vec!["photo_00.jpg".to_string()],
        "one JPEG, no sidecar"
    );
    let exported = image::open(destination.join("photo_00.jpg")).expect("a real JPEG");
    assert_eq!(
        (exported.width(), exported.height()),
        (12, 24),
        "the picked preset is the one that runs: a rotated JPEG, not the original"
    );
}

#[core::prelude::v1::test]
fn jpeg_export_says_when_a_video_loses_its_rotation() {
    let dir = std::env::temp_dir().join(format!(
        "lumina_uitest_export_video_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = crate::tests::helpers::TempLibrary(dir);
    std::fs::write(dir.join("clip.mp4"), b"not really a movie").unwrap();
    let (engine, rx) = lumina_core::LuminaEngine::open_with_paths(
        dir.clone(),
        dir.join("catalog.db"),
        Some(dir.join("cache")),
    )
    .unwrap();
    let scanned = std::iter::from_fn(|| rx.recv_timeout(std::time::Duration::from_secs(10)).ok())
        .any(|event| matches!(event, lumina_core::EngineEvent::ScanComplete { .. }));
    assert!(scanned, "the initial scan must finish");
    let id = engine.get_item_slice(0..1)[0].id;
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine.clone());
    view.update(vcx, |app, cx| app.select_all(cx));

    let toast = |vcx: &mut gpui::VisualTestContext, folder: &str| {
        let destination = dir.join(folder);
        view.update(vcx, |app, cx| {
            app.toast.dismiss();
            app.export_to_folder(destination, ExportPreset::Jpeg2048, cx)
        });
        render_ui(vcx);
        view.update(vcx, |app, _| {
            app.toast
                .current()
                .map(|t| t.message.clone())
                .unwrap_or_default()
        })
    };
    let plain = toast(vcx, "plain");
    assert!(
        plain.contains("1 video exported as the original") && !plain.contains("rotation"),
        "an unrotated video is just counted: {plain:?}"
    );
    engine.set_rotations(&[(id, 1)]).unwrap();
    let turned = toast(vcx, "turned");
    assert!(
        turned.contains("1 video exported as the original (1 without Lumina's rotation)"),
        "a rotated video copied as the original says its rotation stays behind: {turned:?}"
    );
}

#[core::prelude::v1::test]
fn ui_automation_export_writes_originals_and_sidecars() {
    let (temp_dir, engine) = seed_library("export", 3);
    let item = engine.get_item_slice(0..1)[0].clone();
    engine.catalog().set_rating(item.id, 5).unwrap();
    engine
        .catalog()
        .set_caption(item.id, "Export caption")
        .unwrap();
    engine
        .catalog()
        .add_tags_batch(&[item.id], &["exported".to_string()])
        .unwrap();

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
    // The copy runs in the background.
    render_ui(vcx);

    let copied = destination.join(&item.file_name);
    assert!(copied.exists(), "export must copy the original file");
    let sidecar = lumina_core::read_sidecar(&copied)
        .unwrap()
        .expect("export should write a sidecar for annotated items");
    assert_eq!(sidecar.rating, Some(5));
    assert_eq!(sidecar.caption.as_deref(), Some("Export caption"));
    assert!(sidecar.tags.contains(&"exported".to_string()));
    view.update(vcx, |app, _| {
        assert!(
            app.last_action
                .as_deref()
                .unwrap_or("")
                .contains("Exported"),
            "got {:?}",
            app.last_action
        );
    });
}

/// Regression: the folder picker is not modal, and its answer exported the
/// selection at that later moment (or, after a library switch, the new
/// library's rows with the same ids).
#[core::prelude::v1::test]
fn an_export_picker_exports_what_it_was_opened_for() {
    let (dir, engine) = seed_library_undecodable("export_opened_for", 2);
    let mut cx = crate::tests::TestApp::single();
    let (view, vcx) = app_with_library(&mut cx, engine);
    keystrokes(vcx, "home");
    EXPORT_PICKS.with(|picks| picks.borrow_mut().clear());
    vcx.dispatch_action(crate::actions::ExportOriginals);
    let pick = EXPORT_PICKS.with(|picks| picks.borrow()[0].clone());
    // The user moves on while the picker is up.
    keystrokes(vcx, "right");
    let (expected, now) = view.update(vcx, |app, _| {
        let engine = &app.grid_state.as_ref().unwrap().engine;
        let name = engine.get_item_by_id(pick.ids[0]).unwrap().file_name;
        (name, app.get_selected_ids())
    });
    assert_ne!(
        pick.ids, now,
        "the selection changed while the picker was up"
    );

    let picked = dir.join("picked");
    view.update(vcx, |app, cx| {
        app.handle_ui_message(
            UiMessage::ExportFolderPicked(picked.clone(), pick.clone()),
            cx,
        )
    });
    render_ui(vcx);
    let names = |folder: &std::path::Path| -> Vec<String> {
        std::fs::read_dir(folder)
            .map(|dir| {
                dir.map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    };
    assert_eq!(
        names(&picked),
        vec![expected],
        "the item selected when the picker opened is exported, not the one selected now"
    );

    // Another library opened while the picker was up: nothing is exported.
    let stale = dir.join("stale");
    view.update(vcx, |app, cx| {
        app.library_generation += 1;
        app.handle_ui_message(UiMessage::ExportFolderPicked(stale.clone(), pick), cx)
    });
    render_ui(vcx);
    assert!(
        names(&stale).is_empty(),
        "a picker from the previous library exports nothing"
    );
}

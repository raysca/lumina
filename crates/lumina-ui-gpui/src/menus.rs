//! macOS application menu bar.

use gpui::{Menu, MenuItem};

use crate::actions::*;

/// `sidebar_collapsed` picks the View menu's Show/Hide Sidebar title; the
/// app rebuilds the menus when it changes. `update_ready` enables the
/// Restart to Update item, which is only useful with an update waiting.
pub fn build_menus(sidebar_collapsed: bool, update_ready: bool) -> Vec<Menu> {
    use crate::i18n::t;
    vec![
        Menu::new(t("menu.app")).items([
            MenuItem::action(t("command.about"), ShowAbout),
            MenuItem::separator(),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            MenuItem::action(t("command.check_for_updates"), CheckForUpdates),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            MenuItem::action(t("command.restart_to_update"), RestartToUpdate)
                .disabled(!update_ready),
            MenuItem::separator(),
            MenuItem::action(t("command.preferences"), OpenPreferences),
            MenuItem::separator(),
            MenuItem::action(t("command.quit"), QuitApp),
        ]),
        Menu::new(t("menu.file")).items([
            MenuItem::action(t("command.open_library"), OpenLibrary),
            MenuItem::action(t("command.import_media"), ImportMedia),
            MenuItem::action(t("command.import_network_video"), ImportNetworkVideo),
            MenuItem::action(t("command.rescan"), RescanLibrary),
            MenuItem::separator(),
            MenuItem::action(t("command.new_album"), NewAlbum),
            MenuItem::action(t("command.add_to_album"), AddToAlbum),
            MenuItem::action(t("command.new_smart_album"), NewSmartAlbum),
            MenuItem::action(t("command.import_smart_album_rules"), ImportSmartAlbumRules),
            MenuItem::separator(),
            MenuItem::action(t("command.export"), ExportOriginals),
            MenuItem::action(t("command.export_jpeg"), ExportAsJpeg),
            #[cfg(target_os = "macos")]
            MenuItem::action(t("command.share"), ShareSelection),
            MenuItem::action(t("command.import_xmp"), ImportXmp),
            MenuItem::action(t("command.manage_templates"), ManageTemplates),
        ]),
        Menu::new(t("menu.edit")).items([
            MenuItem::action(t("command.undo"), UndoAction),
            MenuItem::action(t("command.redo"), RedoAction),
            MenuItem::separator(),
            MenuItem::action(t("command.select_all"), SelectAllAction),
            MenuItem::action(t("command.find"), FindInLibrary),
            MenuItem::separator(),
            MenuItem::action(t("command.delete_rejected"), DeleteRejected),
        ]),
        Menu::new(t("menu.view")).items([
            MenuItem::action(t("command.command_palette"), ShowCommandPalette),
            MenuItem::separator(),
            MenuItem::action(
                crate::app::panels::sidebar_toggle_title(sidebar_collapsed),
                ToggleSidebar,
            ),
            MenuItem::action(t("command.toggle_inspector"), ToggleInspector),
            MenuItem::action(t("command.toggle_album_panel"), ToggleAlbumPanel),
            MenuItem::action(t("command.show_downloads"), ToggleDownloads),
            MenuItem::action(t("command.show_all_downloads"), ShowAllDownloads),
            MenuItem::action(t("command.compare"), Compare),
            MenuItem::action(t("command.slideshow"), Slideshow),
            MenuItem::action(t("command.show_map"), ShowMap),
        ]),
        Menu::new(t("menu.image")).items([
            MenuItem::action(t("command.rotate_left"), RotateLeft),
            MenuItem::action(t("command.rotate_right"), RotateRight),
            MenuItem::separator(),
            MenuItem::action(t("command.edit_photo"), EditPhoto),
            MenuItem::action(t("command.revert_to_original"), RevertToOriginal),
            MenuItem::separator(),
            MenuItem::action(t("command.edit_external"), EditInExternalEditor),
            MenuItem::action(t("command.edit_copy_external"), EditCopyInExternalEditor),
        ]),
        Menu::new(t("menu.go")).items([
            MenuItem::action(t("command.back"), GoBack),
            MenuItem::action(t("command.forward"), GoForward),
            MenuItem::separator(),
            MenuItem::action(t("albums.title"), ShowAlbums),
        ]),
        Menu::new(t("menu.window")).items([
            MenuItem::action(t("command.minimize"), MinimizeWindow),
            MenuItem::action(t("command.zoom_window"), ZoomWindow),
            MenuItem::separator(),
            MenuItem::action(t("command.bring_all_to_front"), BringAllToFront),
        ]),
        Menu::new(t("menu.help")).items([MenuItem::action(t("command.shortcuts"), ShowShortcuts)]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_bar_has_core_commands() {
        let menus = build_menus(false, false);
        let names: Vec<&str> = menus.iter().map(|menu| menu.name.as_ref()).collect();
        assert_eq!(
            names,
            vec!["Lumina", "File", "Edit", "View", "Image", "Go", "Window", "Help"]
        );

        let app_items = &menus[0].items;
        assert!(
            matches!(app_items[0], MenuItem::Action { ref name, .. } if name == "About Lumina")
        );
        assert!(
            matches!(app_items[1], MenuItem::Separator),
            "About Lumina is followed by a separator"
        );
        assert!(app_items
            .iter()
            .any(|item| matches!(item, MenuItem::Action { name, .. } if name == "Settings…")));
        assert!(menus[1]
            .items
            .iter()
            .any(|item| matches!(item, MenuItem::Action { name, .. } if name == "Open Library…")));
        assert!(
            menus[1].items.iter().any(
                |item| matches!(item, MenuItem::Action { name, .. } if name == "Metadata Templates…")
            ),
            "File offers the template editor"
        );
        for edit_item in ["Undo", "Redo", "Select All", "Find…", "Delete Rejected…"] {
            assert!(
                menus[2]
                    .items
                    .iter()
                    .any(|item| matches!(item, MenuItem::Action { name, .. } if name == edit_item)),
                "Edit offers {edit_item}"
            );
        }
        for export in ["Export Originals…", "Export as JPEG…"] {
            assert!(
                menus[1]
                    .items
                    .iter()
                    .any(|item| matches!(item, MenuItem::Action { name, .. } if name == export)),
                "File offers {export}"
            );
        }
        for window_item in ["Minimize", "Zoom", "Bring All to Front"] {
            assert!(
                menus[6].items.iter().any(
                    |item| matches!(item, MenuItem::Action { name, .. } if name == window_item)
                ),
                "Window offers {window_item}"
            );
        }
        #[cfg(target_os = "macos")]
        assert!(
            menus[1]
                .items
                .iter()
                .any(|item| matches!(item, MenuItem::Action { name, .. } if name == "Share…")),
            "File offers Share… on macOS"
        );
        #[cfg(target_os = "macos")]
        assert!(
            app_items.iter().any(
                |item| matches!(item, MenuItem::Action { name, .. } if name == "Check for Updates…")
            ),
            "the Lumina menu offers Check for Updates… on macOS"
        );
    }

    #[test]
    fn go_menu_has_back_forward_and_albums() {
        let menus = build_menus(false, false);
        let go = menus
            .iter()
            .find(|menu| menu.name.as_ref() == "Go")
            .expect("the menu bar has a Go menu");
        let names: Vec<&str> = go
            .items
            .iter()
            .filter_map(|item| match item {
                MenuItem::Action { name, .. } => Some(name.as_ref()),
                _ => None,
            })
            .collect();
        assert_eq!(
            names,
            vec!["Back", "Forward", "Albums"],
            "Go lists Back, Forward, then the Albums overview"
        );
    }
}

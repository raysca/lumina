use gpui::*;

use crate::app::LuminaApp;

mod grid;
mod modals;
mod tags_page;
mod viewer;

/// True when only the platform's primary shortcut modifier is held (⌘ on
/// macOS, Ctrl on Linux). Fn is ignored, as macOS always did: fn+⌘0 zooms.
pub(crate) fn secondary_only(modifiers: &Modifiers, cx: &App) -> bool {
    let extra_modifier = if cx.platform_info().is_mac() {
        modifiers.control
    } else {
        modifiers.platform
    };
    modifiers.secondary(cx) && !extra_modifier && !modifiers.shift && !modifiers.alt
}

impl LuminaApp {
    pub fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        // The platform's shortcut modifier only: ⌘ on macOS (where ⌃ keys
        // are the system's and text fields'), Ctrl on Linux.
        let cmd_or_ctrl = keystroke.modifiers.secondary(cx);
        // ⌃⌘ chords (⌃⌘F full screen) must not fall into the ⌘ handlers.
        let ctrl_cmd = keystroke.modifiers.platform && keystroke.modifiers.control;

        // Typed text for the active field goes to its input (Shift, ⌥
        // characters, dead keys, IME); see app/text_input.rs.
        if self.leaves_key_for_text_input(keystroke) {
            return;
        }

        // On macOS Lumina's only Control shortcuts are ⌃⌘ chords. A bare
        // ⌃ chord is not ⌘ and must not reach the plain-key handlers either
        // (⌃R would rotate, ⌃F favorite).
        if cx.platform_info().is_mac()
            && keystroke.modifiers.control
            && !keystroke.modifiers.platform
        {
            return;
        }

        // ⌘Q (Ctrl+Q on Linux) quits through the normal quit path. Handled
        // here on both platforms: the menu bar has no key equivalents (GPUI
        // takes them from key bindings, and the app's keys are handled in
        // this function), so on macOS nothing else catches ⌘Q. Before the
        // dialogs: a dialog must not swallow it.
        if cmd_or_ctrl
            && !keystroke.modifiers.alt
            && !keystroke.modifiers.shift
            && key.eq_ignore_ascii_case("q")
        {
            self.request_quit(cx);
            return;
        }

        // Shield modal dialogs: absorb keystrokes so background shortcuts don't mutate or delete files
        if self.handle_modal_key_down(key, cmd_or_ctrl, keystroke, cx) {
            return;
        }

        // A running slideshow takes every key but ⌘Q and ⌘, before the
        // global, culling and viewer shortcuts (app/slideshow.rs).
        if self.handle_slideshow_key(keystroke, cx) {
            return;
        }

        // "Building your library": ↵/Esc open the library, ⌘. stops the
        // scan; nothing else reaches the grid hidden behind it.
        if self.first_scan.is_some() {
            if key == "enter" || key == "escape" {
                self.dismiss_first_scan(cx);
            } else if cmd_or_ctrl && key == "." {
                self.stop_first_scan(cx);
            }
            return;
        }
        if cmd_or_ctrl && key == "." && self.grid_state.as_ref().is_some_and(|s| s.is_scanning) {
            self.stop_first_scan(cx);
            return;
        }
        // Welcome: ↑/↓ focus a recent library and ↵ opens it; with none
        // focused ↵ chooses a folder. ⇧↵ uses Pictures (when offered), ⌥↵
        // explores the sample library, ⌫
        // forgets the focused recent, Esc clears the focus (then the error
        // banner). ⌘O opens a library, ⇧⌘I imports into a new one (before
        // the global ⇧⌘I, which needs an open library) and ⌘, Preferences.
        // Every other key stops here: the palette, shortcut sheet and grid are not painted
        // on this screen, and an invisible overlay would swallow every key.
        if self.grid_state.is_none() {
            let plain = !cmd_or_ctrl && !keystroke.modifiers.alt && !keystroke.modifiers.shift;
            let focused = self.welcome.focused_recent;
            // The unreachable-library state replaces the welcome content: Tab
            // moves between Retry and Choose, ↵ presses the focused one (Retry
            // by default), Esc goes Back, and hidden controls take no keys.
            let missing = self.welcome.missing.is_some();
            match key {
                "tab" if missing && !cmd_or_ctrl && !keystroke.modifiers.alt => {
                    // Two buttons: either direction toggles.
                    self.welcome.missing_focus = Some(match self.welcome.missing_focus {
                        Some(index) => 1 - index,
                        None if keystroke.modifiers.shift => 1,
                        None => 0,
                    });
                    cx.notify();
                }
                "enter" if missing && plain => match self.welcome.missing_focus {
                    Some(1) => self.pick_folder_dialog(cx),
                    _ => self.retry_missing_library(cx),
                },
                // Pictures (⇧↵), the sample (⌥↵) and the recents' keys
                // belong to controls this state hides.
                "enter" | "up" | "down" | "backspace" | "delete" if missing => {}
                k if missing && k.eq_ignore_ascii_case("i") && cmd_or_ctrl => {}
                // Esc always goes Back to the welcome screen (and its recents).
                "escape" if missing && self.error_message.is_none() => {
                    self.leave_missing_library(cx)
                }
                "enter"
                    if keystroke.modifiers.shift && !cmd_or_ctrl && !keystroke.modifiers.alt =>
                {
                    if self.has_desktop_pics {
                        self.open_pictures_library(cx);
                    }
                }
                "enter"
                    if keystroke.modifiers.alt && !cmd_or_ctrl && !keystroke.modifiers.shift =>
                {
                    self.open_sample_library(cx)
                }
                "enter" if plain => match focused {
                    Some(index) => self.open_recent_at(index, cx),
                    None => self.pick_folder_dialog(cx),
                },
                "up" | "down" if plain => {
                    self.move_recent_focus(if key == "up" { -1 } else { 1 }, cx);
                }
                "backspace" | "delete" if plain => {
                    if let Some(index) = focused {
                        self.remove_recent_at(index, cx);
                    }
                }
                "escape" if focused.is_some() => {
                    self.welcome.focused_recent = None;
                    cx.notify();
                }
                "escape" if self.error_message.is_some() => self.dismiss_error(cx),
                "o" if cmd_or_ctrl && !keystroke.modifiers.shift => self.pick_folder_dialog(cx),
                k if k.eq_ignore_ascii_case("i")
                    && cmd_or_ctrl
                    && keystroke.modifiers.shift
                    && !keystroke.modifiers.alt =>
                {
                    self.pick_new_library_for_import(cx)
                }
                "," if cmd_or_ctrl && !keystroke.modifiers.shift && !keystroke.modifiers.alt => {
                    self.open_preferences(cx)
                }
                _ => {}
            }
            return;
        }

        // A right-click menu (grid or viewer) is modal: Escape closes it and
        // every other key (⌫, arrows, ⌘A, ⌘Z…) is absorbed so nothing
        // changes or deletes what it acts on.
        if self.context_menu_state.is_some() {
            if key == "escape" {
                self.close_context_menu(cx);
            }
            return;
        }

        // Any key that reaches the viewer brings the immersive HUD back
        // (I, ⌘K, arrows…), except H, which toggles it.
        if self.viewer_shown() && !key.eq_ignore_ascii_case("h") {
            self.wake_immersive_hud(cx);
        }

        // Esc dismisses the error banner before it reaches the grid or viewer.
        if key == "escape" && self.error_message.is_some() {
            self.dismiss_error(cx);
            return;
        }

        // ⌘[ / ⌘]: browsing Back / Forward. Secondary modifier only, so the
        // viewer's plain [ / ] previous/next shortcuts keep working.
        if cmd_or_ctrl && !keystroke.modifiers.shift && !keystroke.modifiers.alt && key == "[" {
            self.navigate_back(cx);
            return;
        }
        if cmd_or_ctrl && !keystroke.modifiers.shift && !keystroke.modifiers.alt && key == "]" {
            self.navigate_forward(cx);
            return;
        }

        // The Tags page owns ⌘A, ⌘M, ⌘Z, arrows, Space, ↵ and Esc, and
        // absorbs the grid's keys (it shows no grid).
        if self.handle_tags_page_key(keystroke, cmd_or_ctrl, cx) {
            return;
        }

        // ⌘A: Select All; ⇧⌘A: Add to Album…
        if cmd_or_ctrl && key.eq_ignore_ascii_case("a") {
            // Similar shots holds no selection to select or add.
            if self.similar_shots_shown() {
                return;
            }
            if keystroke.modifiers.shift {
                if !keystroke.modifiers.alt {
                    self.open_album_picker(cx);
                }
            } else {
                self.select_all(cx);
            }
            return;
        }

        // Cmd+/: keyboard shortcut cheat sheet
        if cmd_or_ctrl && !keystroke.modifiers.alt && key == "/" {
            self.toggle_shortcuts_overlay(cx);
            return;
        }

        // Cmd+K: command palette
        if cmd_or_ctrl
            && !keystroke.modifiers.shift
            && !keystroke.modifiers.alt
            && key.eq_ignore_ascii_case("k")
        {
            if self.command_palette_open {
                self.close_command_palette(cx);
            } else {
                self.open_command_palette(cx);
            }
            return;
        }

        // ⌃⌘S (and Ctrl+B on Linux): Show/Hide Sidebar. After the modal shield
        // above, so a sheet, the palette or a focused field keeps it.
        let linux_sidebar = !cx.platform_info().is_mac()
            && cmd_or_ctrl
            && !keystroke.modifiers.shift
            && !keystroke.modifiers.alt
            && key.eq_ignore_ascii_case("b");
        if (ctrl_cmd
            && !keystroke.modifiers.shift
            && !keystroke.modifiers.alt
            && key.eq_ignore_ascii_case("s"))
            || linux_sidebar
        {
            self.toggle_sidebar(cx);
            return;
        }

        // ⌥⌘S: Slideshow (⌃⌘S, the sidebar, is above).
        if cmd_or_ctrl
            && keystroke.modifiers.alt
            && !keystroke.modifiers.shift
            && key.eq_ignore_ascii_case("s")
        {
            self.start_slideshow(window, cx);
            return;
        }

        // ⌥⌘N: New Smart Album…
        if cmd_or_ctrl && keystroke.modifiers.alt && key.eq_ignore_ascii_case("n") {
            self.open_album_builder(cx);
            return;
        }

        // ⌘N: New Album (always empty, in rename mode)
        if cmd_or_ctrl
            && !ctrl_cmd
            && !keystroke.modifiers.alt
            && !keystroke.modifiers.shift
            && key.eq_ignore_ascii_case("n")
        {
            self.new_album(cx);
            return;
        }

        // ⌥⌘U: Import Video from URL…
        if cmd_or_ctrl && keystroke.modifiers.alt && key.eq_ignore_ascii_case("u") {
            self.open_network_import_dialog(cx);
            return;
        }

        // ⌥⌘L: show or hide the downloads list
        if cmd_or_ctrl && keystroke.modifiers.alt && key.eq_ignore_ascii_case("l") {
            self.toggle_downloads_panel(cx);
            return;
        }

        // ⌘O: Open Library… (also File menu and the sidebar LIBRARY header)
        if cmd_or_ctrl && !keystroke.modifiers.shift && key.eq_ignore_ascii_case("o") {
            self.pick_folder_dialog(cx);
            return;
        }

        // Cmd+,: preferences
        if cmd_or_ctrl && key == "," {
            self.open_preferences(cx);
            return;
        }

        // Cmd+Z / Cmd+Shift+Z: undo / redo reversible catalog edits
        if cmd_or_ctrl && key.eq_ignore_ascii_case("z") {
            if keystroke.modifiers.shift {
                self.redo_last(cx);
            } else {
                self.undo_last(cx);
            }
            return;
        }

        // The viewer's bookmarks popover takes ↑/↓/↵/⌫/⌦/Esc and absorbs other
        // shortcuts (including I, ⌘F, ⌘R, ↵) until closed.
        if self.handle_bookmarks_popover_key(key, keystroke, cx) {
            return;
        }

        if cmd_or_ctrl
            && !ctrl_cmd
            && !keystroke.modifiers.shift
            && !keystroke.modifiers.alt
            && key.eq_ignore_ascii_case("f")
        {
            self.focus_search_field(cx);
            return;
        }

        // ⇧⌘R: Reveal in Finder (the context menu's shortcut)
        if cmd_or_ctrl && keystroke.modifiers.shift && key.eq_ignore_ascii_case("r") {
            if let Some(path) = self.selected_item.as_ref().map(|item| item.path.clone()) {
                self.reveal_item_in_finder(&path, cx);
            }
            return;
        }

        // ⌥⌘C: Copy File Path
        if cmd_or_ctrl && keystroke.modifiers.alt && key.eq_ignore_ascii_case("c") {
            if let Some(item) = self.selected_item.as_ref() {
                let path = item.path.to_string_lossy().to_string();
                self.copy_to_clipboard(&path, cx);
            }
            return;
        }

        // ⌘E: Edit in External Editor; ⌥⌘E: Edit a Copy. Text fields, sheets
        // and edit mode took the key in `handle_modal_key_down` above.
        if cmd_or_ctrl && !ctrl_cmd && !keystroke.modifiers.shift && key.eq_ignore_ascii_case("e") {
            self.edit_selected_externally(keystroke.modifiers.alt, cx);
            return;
        }

        // Cmd+R: rescan the active library (filesystem watcher is best-effort)
        if cmd_or_ctrl && key.eq_ignore_ascii_case("r") {
            self.rescan_library(cx);
            return;
        }

        // ⇧⌘I imports; ⌘I opens the Get Info window, as in Finder; I toggles
        // the inspector. Plain ⌥I is the viewer's loop start.
        if key.eq_ignore_ascii_case("i") && (cmd_or_ctrl || !keystroke.modifiers.alt) {
            if cmd_or_ctrl && keystroke.modifiers.shift {
                self.pick_import_folders(cx);
            } else if cmd_or_ctrl {
                self.get_info(cx);
            } else {
                self.toggle_inspector(cx);
            }
            return;
        }

        // Review Duplicates takes ↑/↓, ←/→, 1–9, S, ↵ and ⌘↓.
        if self.handle_duplicates_review_key(keystroke, cx) {
            return;
        }

        // Similar shots takes ↑/↓/↵ and absorbs the grid's keys.
        if self.handle_stacks_key(keystroke, cx) {
            return;
        }

        // The map takes Tab/arrows/↵/Esc and ⌘= / ⌘- (which would otherwise
        // resize the hidden grid) and absorbs the grid's keys.
        if self.handle_map_key(keystroke, cx) {
            return;
        }

        // The Albums overview takes Tab/arrows/↵/Esc and absorbs the grid's
        // keys (it shows no grid).
        if self.handle_albums_overview_key(keystroke, cx) {
            return;
        }

        // The Downloads screen: ←/→ chips, ↑/↓ rows, ↵, ⌘↵, ⌫, ⌥⌘↑ and Esc.
        if self.handle_downloads_screen_key(keystroke, cx) {
            return;
        }

        // Mosaic's Years and Months take arrows/↵/Esc and absorb the grid's
        // keys (the selection is not on screen).
        if self.handle_bucket_cards_key(keystroke, cx) {
            return;
        }

        // The viewer's "Original not available" card: Tab and a focused ↵.
        if self.handle_missing_card_key(keystroke, cx) {
            return;
        }

        // The viewer's "Can't play this clip" card: Tab and a focused ↵.
        if self.handle_playback_failed_key(keystroke, cx) {
            return;
        }

        // An empty view's buttons: Tab, a focused ↵ and Esc (before the
        // grid's ↵, which would otherwise open nothing or the wrong thing).
        if self.handle_empty_state_key(keystroke, cx) {
            return;
        }

        // Enter/Return: Close viewer if open, or open selected item
        if key == "enter" || key == "return" {
            if self.viewer_shown() {
                self.close_viewer(cx);
            } else if let Some(ref item) = self.selected_item {
                self.open_viewer(item.clone(), cx);
            } else if self.get_active_count() > 0 {
                self.select_index(0, cx);
                if let Some(ref item) = self.selected_item {
                    self.open_viewer(item.clone(), cx);
                }
            }
            return;
        }

        // P / X / U flag and 0-5 rate, in the grid and the viewer (plain
        // keys only: ⌥P stays PiP).
        if self.handle_culling_key(keystroke, cx) {
            return;
        }

        // Fullscreen Viewer Shortcuts
        if self.viewer_shown() {
            if self.handle_viewer_key_down(key, cmd_or_ctrl, keystroke, window, cx) {
                return;
            }
            return;
        }

        if key.eq_ignore_ascii_case("p") && keystroke.modifiers.alt && !cmd_or_ctrl {
            self.toggle_pip(cx);
            return;
        }

        // Grid & Browser Shortcuts
        self.handle_grid_key_down(
            key,
            cmd_or_ctrl,
            keystroke.modifiers.shift,
            keystroke.modifiers.alt,
            cx,
        );
    }
}

pub mod batch;
pub mod batch_template;
pub mod body;
pub mod capture;
pub mod location_card;
pub mod summary;
pub mod summary_bookmarks;
pub mod summary_video;
pub mod tabs;

pub use body::{format_bytes, render_inspector_body, InspectorBody, InspectorTab};

use crate::theme;
use crate::views::sidebar::AlbumSelection;
use crate::LuminaApp;
use gpui::*;

pub struct InspectorView;

impl InspectorView {
    pub fn render(this: &LuminaApp, cx: &mut Context<LuminaApp>) -> AnyElement {
        let weak_app = cx.entity().downgrade();
        // The caller sizes and borders the panel: the docked inspector at
        // its saved width, the viewer's info drawer at 340.
        let panel = div().size_full();

        // v3: a single item gets the one-column summary with no header strip;
        // Info / I closes it; ⌘I or Get Info… opens the full tabbed window.
        if this.selected_indices.len() > 1 {
            return panel
                .child(batch::render_batch(this, weak_app))
                .into_any_element();
        }
        let Some(item) = this.selected_item.as_ref() else {
            return panel
                .debug_selector(|| "inspector-empty".to_string())
                .bg(theme::bg_1())
                .p_6()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(crate::icons::render_icon(
                    crate::icons::Icon::Info,
                    theme::ICON_LG,
                    theme::t3(),
                ))
                .child(
                    div()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme::t2())
                        .text_center()
                        .child(crate::i18n::t("inspector.nothing_selected")),
                )
                .into_any_element();
        };
        // Capture's 35 mm equivalent lives in InfoDetails, read off the UI
        // thread; ask for it (once the selection rests) when it is not for this item.
        let details = this.info_details.as_ref().filter(|d| d.is_for(item));
        if details.is_none() {
            let app = cx.entity();
            cx.defer(move |cx| app.update(cx, |this, cx| this.ensure_info_details_settled(cx)));
        }
        // A selected video's bookmarks come from the catalog, off the UI thread.
        if item.media_type == lumina_core::MediaType::Video
            && !this
                .panel_bookmarks
                .as_ref()
                .is_some_and(|b| b.id == item.id && b.path == item.path)
        {
            let app = cx.entity();
            cx.defer(move |cx| app.update(cx, |this, cx| this.ensure_panel_bookmarks_settled(cx)));
        }
        let focal_35mm = details.and_then(|d| d.file.focal_length_35mm);
        let suggestions = this.tag_input_suggestions();
        panel
            .child(summary::render_summary_body(
                weak_app,
                item,
                &this.selected_item_tags,
                this.tag_input_active,
                this.field_input_for(crate::app::text_input::TextTarget::Tag),
                (&suggestions, this.keywords.suggestion_focus),
                this.selection == AlbumSelection::Trash,
                this.get_item_rating(item),
                this.mark_pop.star(Some(item.id)),
                this.item_color_labels.get(&item.id).copied(),
                this.item_flag(item.id),
                focal_35mm,
                summary_video::video_panel(this, item),
            ))
            .into_any_element()
    }
}

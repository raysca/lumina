//! Smart album icon registry and curated preset recipes for the builder.

use lumina_core::{MatchMode, RuleField, RuleOperator, RuleValue, SmartAlbumRule};

use super::DraftRow;
use crate::icons::Icon;

/// Curated icons offered in the builder's icon picker (5×2 grid).
pub const SMART_ALBUM_ICONS: &[(&str, &str, Icon)] = &[
    ("sparkles", "Sparkles", Icon::Sparkles),
    ("star", "Star", Icon::Star),
    ("camera", "Camera", Icon::Camera),
    ("tag", "Tag", Icon::Tag),
    ("heart", "Heart", Icon::Heart),
    ("map_pin", "Location", Icon::MapPin),
    ("video", "Video", Icon::Video),
    ("aperture", "Aperture", Icon::Aperture),
    ("clock", "Recent", Icon::Clock),
    ("layers", "Collection", Icon::Layers),
];

/// Resolves a stored `icon_name` to a UI [`Icon`]. Legacy `"folder"` and
/// unknown values render as [`Icon::Sparkles`].
pub fn smart_album_icon(name: &str) -> Icon {
    SMART_ALBUM_ICONS
        .iter()
        .find(|(id, _, _)| *id == name)
        .map_or(Icon::Sparkles, |(_, _, icon)| *icon)
}

/// Normalizes a stored `icon_name` for editing in the builder's icon picker.
pub fn normalize_smart_album_icon(name: &str) -> String {
    SMART_ALBUM_ICONS
        .iter()
        .find(|(id, _, _)| *id == name)
        .map_or_else(|| "sparkles".to_string(), |(id, _, _)| (*id).to_string())
}

/// A starter recipe in the builder's Presets strip.
#[derive(Debug, Clone)]
pub struct SmartAlbumPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub default_title: &'static str,
    pub icon_name: &'static str,
    pub match_mode: MatchMode,
    pub rules: Vec<SmartAlbumRule>,
}

/// Curated starter presets shown in the builder's header strip.
pub fn smart_album_presets() -> Vec<SmartAlbumPreset> {
    vec![
        SmartAlbumPreset {
            id: "five-star",
            label: "5★ Favorites",
            default_title: "5★ Favorites",
            icon_name: "star",
            match_mode: MatchMode::All,
            rules: vec![
                SmartAlbumRule {
                    field: RuleField::Rating,
                    operator: RuleOperator::Equals,
                    value: RuleValue::Integer(5),
                },
                SmartAlbumRule {
                    field: RuleField::IsFavorite,
                    operator: RuleOperator::Equals,
                    value: RuleValue::Bool(true),
                },
            ],
        },
        SmartAlbumPreset {
            id: "recent-30d",
            label: "Last 30 Days",
            default_title: "Recent 30 Days",
            icon_name: "clock",
            match_mode: MatchMode::All,
            rules: vec![SmartAlbumRule {
                field: RuleField::Date,
                operator: RuleOperator::InTheLast,
                value: RuleValue::Text("30d".into()),
            }],
        },
        SmartAlbumPreset {
            id: "top-videos",
            label: "4★+ Videos",
            default_title: "Top Videos",
            icon_name: "video",
            match_mode: MatchMode::All,
            rules: vec![
                SmartAlbumRule {
                    field: RuleField::MediaType,
                    operator: RuleOperator::Equals,
                    value: RuleValue::Text("video".into()),
                },
                SmartAlbumRule {
                    field: RuleField::Rating,
                    operator: RuleOperator::AtLeast,
                    value: RuleValue::Integer(4),
                },
            ],
        },
        SmartAlbumPreset {
            id: "untagged",
            label: "Untagged",
            default_title: "Untagged",
            icon_name: "tag",
            match_mode: MatchMode::All,
            rules: vec![SmartAlbumRule {
                field: RuleField::Tag,
                operator: RuleOperator::IsEmpty,
                value: RuleValue::Text(String::new()),
            }],
        },
    ]
}

/// Converts a preset's core rules into editable [`DraftRow`]s.
pub fn preset_rows(preset: &SmartAlbumPreset) -> Vec<DraftRow> {
    preset.rules.iter().map(DraftRow::from_rule).collect()
}

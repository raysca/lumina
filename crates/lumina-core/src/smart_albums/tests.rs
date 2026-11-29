//! Tests for smart-album evaluation, kept beside the module.

use super::rules::{MAX_KEYWORDS, MAX_PORTABLE_BYTES, MAX_PORTABLE_RULES, MAX_PORTABLE_TEXT_CHARS};
use super::*;

#[test]
fn test_smart_album_in_the_last_operator() {
    let rule = SmartAlbumRule {
        field: RuleField::Date,
        operator: RuleOperator::InTheLast,
        value: RuleValue::Text("30d".to_string()),
    };

    let album = SmartAlbum::new(
        "Recent 30 Days".to_string(),
        "clock".to_string(),
        MatchMode::All,
        vec![rule],
    );

    let (where_clause, params) = album.build_sql().unwrap();
    assert!(where_clause.contains("m.timestamp_epoch_ms >= ?"));
    assert_eq!(params.len(), 1);
}

#[test]
fn in_the_last_accepts_weeks_and_months() {
    let cutoff = |text: &str| {
        let album = SmartAlbum::new(
            String::new(),
            String::new(),
            MatchMode::All,
            vec![SmartAlbumRule {
                field: RuleField::Date,
                operator: RuleOperator::InTheLast,
                value: RuleValue::Text(text.to_string()),
            }],
        );
        match album.build_sql().expect("compiles").1[0] {
            rusqlite::types::Value::Integer(ms) => ms,
            ref other => panic!("cutoff is an integer, got {other:?}"),
        }
    };
    let day = 86_400_000;
    let near = |a: i64, b: i64| (a - b).abs() < 60_000;
    assert!(near(cutoff("2d") - cutoff("2w"), 12 * day));
    assert!(
        near(cutoff("1w") - cutoff("1mo"), 23 * day),
        "mo is months (30 days), not minutes"
    );
}

#[test]
fn test_smart_album_tag_rules() {
    // Tag Equals
    let rule_eq = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::Equals,
        value: RuleValue::Text("Nature".to_string()),
    };
    let album_eq = SmartAlbum::new(
        "Nature Photos".to_string(),
        "tag".to_string(),
        MatchMode::All,
        vec![rule_eq],
    );
    let (sql_eq, params_eq) = album_eq.build_sql().unwrap();
    assert!(
        sql_eq.contains("m.id IN (SELECT media_id FROM media_tags WHERE (tag >= ?"),
        "Tag Equals is a subtree test: {sql_eq}"
    );
    assert_eq!(
        params_eq,
        vec![rusqlite::types::Value::Text("nature".to_string()); 4]
    );

    // Tag NotEquals
    let rule_neq = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::NotEquals,
        value: RuleValue::Text("Work".to_string()),
    };
    let album_neq = SmartAlbum::new(
        "Non-Work Photos".to_string(),
        "tag".to_string(),
        MatchMode::All,
        vec![rule_neq],
    );
    let (sql_neq, params_neq) = album_neq.build_sql().unwrap();
    assert!(
        sql_neq.contains("m.id NOT IN (SELECT media_id FROM media_tags WHERE (tag >= ?"),
        "Tag NotEquals is a subtree test: {sql_neq}"
    );
    assert_eq!(
        params_neq,
        vec![rusqlite::types::Value::Text("work".to_string()); 4]
    );

    // Tag Contains
    let rule_contains = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::Contains,
        value: RuleValue::Text("Trip".to_string()),
    };
    let album_contains = SmartAlbum::new(
        "Trip Photos".to_string(),
        "tag".to_string(),
        MatchMode::All,
        vec![rule_contains],
    );
    let (sql_contains, params_contains) = album_contains.build_sql().unwrap();
    assert!(sql_contains
        .contains("m.id IN (SELECT media_id FROM media_tags WHERE tag LIKE ? ESCAPE '\\')"));
    assert_eq!(
        params_contains[0],
        rusqlite::types::Value::Text("%trip%".to_string())
    );

    // Tag IsEmpty (Untagged media)
    let rule_empty = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::IsEmpty,
        value: RuleValue::Text("".to_string()),
    };
    let album_empty = SmartAlbum::new(
        "Untagged Photos".to_string(),
        "tag".to_string(),
        MatchMode::All,
        vec![rule_empty],
    );
    let (sql_empty, params_empty) = album_empty.build_sql().unwrap();
    assert!(sql_empty.contains("m.id NOT IN (SELECT media_id FROM media_tags)"));
    assert_eq!(params_empty.len(), 0);

    // Tag IsNotEmpty (Any tagged media)
    let rule_not_empty = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::IsNotEmpty,
        value: RuleValue::Text("".to_string()),
    };
    let album_not_empty = SmartAlbum::new(
        "All Tagged Photos".to_string(),
        "tag".to_string(),
        MatchMode::All,
        vec![rule_not_empty],
    );
    let (sql_not_empty, params_not_empty) = album_not_empty.build_sql().unwrap();
    assert!(sql_not_empty.contains("m.id IN (SELECT media_id FROM media_tags)"));
    assert_eq!(params_not_empty.len(), 0);
}

fn query_album(text: &str) -> SmartAlbum {
    SmartAlbum::new(
        String::new(),
        String::new(),
        MatchMode::All,
        vec![SmartAlbumRule {
            field: RuleField::Query,
            operator: RuleOperator::Equals,
            value: RuleValue::Text(text.to_string()),
        }],
    )
}

#[test]
fn query_rule_rejects_trashed_unknown_and_empty() {
    let err = |text: &str| {
        query_album(text)
            .build_sql()
            .expect_err(&format!("{text:?} must not compile"))
            .to_string()
    };
    assert_eq!(
        err("sunset is:trashed"),
        "A smart album cannot show deleted items"
    );
    assert_eq!(
        err("is:fovorite color:pink"),
        "Not understood: is:fovorite, color:pink"
    );
    assert_eq!(err("   "), "A saved search needs some search text");
    let other_operator = SmartAlbum::new(
        String::new(),
        String::new(),
        MatchMode::All,
        vec![SmartAlbumRule {
            field: RuleField::Query,
            operator: RuleOperator::Contains,
            value: RuleValue::Text("sunset".into()),
        }],
    );
    assert!(
        other_operator.build_sql().is_err(),
        "a Query rule supports only Equals"
    );
    let (sql, _) = query_album("sunset rating:>=3")
        .build_sql()
        .expect("a valid query compiles");
    assert!(
        sql.contains(
            "+m.id IN (SELECT rowid FROM media_search_fts WHERE media_search_fts MATCH ?)"
        ),
        "the FTS match is an IN subquery, got {sql}"
    );
}

#[test]
fn query_rule_round_trips_rules_json() {
    let album = query_album("sunset -beach camera:\"Sony A7\" rating:>=3");
    let json = serde_json::to_string(&album.rules).expect("serialize rules");
    assert!(
        json.contains(r#""field":"query""#),
        "the field is stored as snake_case query, got {json}"
    );
    let back: Vec<SmartAlbumRule> = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, album.rules, "the raw query text survives rules_json");
}

/// One rule per field. The match is exhaustive, so a new `RuleField`
/// does not compile until it is added here and to the round trip.
fn rule_for(field: RuleField) -> SmartAlbumRule {
    use RuleOperator as Op;
    use RuleValue as V;
    let (operator, value) = match field {
        RuleField::Tag => (Op::Equals, V::Text("trips/kyoto".into())),
        RuleField::MediaType => (Op::Equals, V::Text("video".into())),
        RuleField::IsFavorite => (Op::Equals, V::Bool(true)),
        RuleField::Year => (Op::Between, V::Range(2019.0, 2021.0)),
        RuleField::Month => (Op::Equals, V::Number(7.0)),
        RuleField::City => (Op::Contains, V::Text("Kyoto".into())),
        RuleField::CountryCode => (Op::NotEquals, V::Text("JP".into())),
        RuleField::CameraMake => (Op::Contains, V::Text("Sony".into())),
        RuleField::CameraModel => (Op::NotContains, V::Text("A7".into())),
        RuleField::Lens => (Op::IsNotEmpty, V::Text(String::new())),
        RuleField::Iso => (Op::GreaterThan, V::Number(800.0)),
        RuleField::FNumber => (Op::LessThan, V::Number(2.8)),
        RuleField::FocalLength => (Op::AtLeast, V::Number(35.0)),
        RuleField::Date => (Op::InTheLast, V::Text("2w".into())),
        RuleField::Filename => (Op::Contains, V::Text("IMG_".into())),
        RuleField::FileSize => (Op::AtMost, V::Number(1_000_000.0)),
        RuleField::DurationMs => (Op::GreaterThan, V::Number(60_000.0)),
        RuleField::Rating => (Op::AtLeast, V::Number(3.0)),
        RuleField::ColorLabel => (Op::Equals, V::Text("red".into())),
        RuleField::Place => (Op::Contains, V::Text("Japan".into())),
        RuleField::Camera => (Op::NotContains, V::Text("iPhone".into())),
        RuleField::Query => (Op::Equals, V::Text("sunset rating:>=3".into())),
        RuleField::Flag => (Op::NotEquals, V::Number(-1.0)),
    };
    SmartAlbumRule {
        field,
        operator,
        value,
    }
}

#[test]
fn portable_json_round_trips_every_rule_field() {
    let fields = [
        RuleField::Tag,
        RuleField::MediaType,
        RuleField::IsFavorite,
        RuleField::Year,
        RuleField::Month,
        RuleField::City,
        RuleField::CountryCode,
        RuleField::CameraMake,
        RuleField::CameraModel,
        RuleField::Lens,
        RuleField::Iso,
        RuleField::FNumber,
        RuleField::FocalLength,
        RuleField::Date,
        RuleField::Filename,
        RuleField::FileSize,
        RuleField::DurationMs,
        RuleField::Rating,
        RuleField::ColorLabel,
        RuleField::Place,
        RuleField::Camera,
        RuleField::Query,
        RuleField::Flag,
    ];
    let mut album = SmartAlbum::new(
        "Kyoto “trip”".into(),
        "folder".into(),
        MatchMode::Any,
        fields.into_iter().map(rule_for).collect(),
    );
    album.id = 42;
    album.pinned = true;
    album
        .build_sql()
        .expect("every sample rule compiles, so the import check passes");
    let json = to_portable_json(&album).expect("export");
    assert!(
        json.contains(r#""lumina_smart_album": 1"#),
        "the file names its format and version: {json}"
    );
    assert!(
        !json.contains("pinned") && !json.contains("\"id\""),
        "the pin and the catalog id stay in this library: {json}"
    );
    let back = from_portable_json(&json).expect("import");
    assert_eq!(back.title, album.title);
    assert_eq!(back.icon_name, album.icon_name);
    assert_eq!(back.match_mode, MatchMode::Any);
    assert_eq!(
        back.rules, album.rules,
        "every rule field survives the file"
    );
}

#[test]
fn portable_json_rejects_unknown_version() {
    let album = SmartAlbum::new(
        "Faves".into(),
        "folder".into(),
        MatchMode::All,
        vec![rule_for(RuleField::IsFavorite)],
    );
    let json = to_portable_json(&album).expect("export");
    let newer = json.replace(r#""lumina_smart_album": 1"#, r#""lumina_smart_album": 2"#);
    let err = from_portable_json(&newer).expect_err("a newer format is refused");
    assert!(
        err.to_string().contains("newer version of Lumina"),
        "the error says why: {err}"
    );
    let err = from_portable_json(r#"{"title": "x"}"#).expect_err("no version, no import");
    assert!(
        err.to_string().contains("not a Lumina smart album"),
        "the error says why: {err}"
    );
    let unknown_field = json.replace(r#""field": "is_favorite""#, r#""field": "sharpness""#);
    assert_ne!(unknown_field, json, "the sample has an is_favorite rule");
    assert!(
        from_portable_json(&unknown_field).is_err(),
        "a rule field this build does not know is refused"
    );
    let extra_key = json.replacen('{', r#"{"pinned": true, "#, 1);
    assert!(
        from_portable_json(&extra_key).is_err(),
        "an unknown top-level setting is refused, not dropped"
    );
    let extra_rule_key = json.replace(
        r#""field": "is_favorite","#,
        r#""field": "is_favorite", "negate": true,"#,
    );
    assert_ne!(extra_rule_key, json, "the sample has an is_favorite rule");
    let err = from_portable_json(&extra_rule_key)
        .expect_err("an unknown key inside a rule is refused, not dropped");
    assert!(
        err.to_string().contains("does not know") && !err.to_string().contains("negate"),
        "a plain sentence, not the parser's detail: {err}"
    );
    let bad_rule = json.replace(r#""field": "is_favorite""#, r#""field": "query""#);
    let err = from_portable_json(&bad_rule).expect_err("rules that do not compile are refused");
    let compile_err = SmartAlbum::new(
        String::new(),
        String::new(),
        MatchMode::All,
        vec![SmartAlbumRule {
            field: RuleField::Query,
            operator: RuleOperator::Equals,
            value: RuleValue::Bool(true),
        }],
    )
    .build_sql()
    .expect_err("a query rule needs text");
    assert_eq!(
        err.to_string(),
        compile_err.to_string(),
        "the import reports the builder's own compile error"
    );
}

#[test]
fn old_rules_json_still_parses() {
    // Stored before AnyOf existed: one value per rule, a [min, max] range.
    let old = r#"[{"field":"tag","operator":"equals","value":"beach"},
            {"field":"iso","operator":"between","value":[100.0,800.0]},
            {"field":"is_favorite","operator":"equals","value":true}]"#;
    let rules: Vec<SmartAlbumRule> = serde_json::from_str(old).expect("old rules parse");
    assert_eq!(rules[0].value, RuleValue::Text("beach".into()));
    assert_eq!(
        rules[1].value,
        RuleValue::Range(100.0, 800.0),
        "a numeric pair stays a range"
    );
    assert_eq!(rules[2].value, RuleValue::Bool(true));

    let list = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::AnyOf,
        value: RuleValue::List(vec!["a".into(), "b".into()]),
    };
    let json = serde_json::to_string(&list).unwrap();
    assert!(
        json.contains(r#""value":["a","b"]"#),
        "a list is a JSON array: {json}"
    );
    assert_eq!(serde_json::from_str::<SmartAlbumRule>(&json).unwrap(), list);

    // The rules file round-trips it and bounds its size.
    let portable = from_portable_json(&album_with(vec![list.clone()])).expect("import");
    assert_eq!(portable.rules, vec![list]);
    let long = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::AnyOf,
        value: RuleValue::List(vec!["x".repeat(MAX_PORTABLE_TEXT_CHARS + 1)]),
    };
    assert!(
        from_portable_json(&album_with(vec![long])).is_err(),
        "a long member is refused"
    );
    let empty = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::AnyOf,
        value: RuleValue::List(Vec::new()),
    };
    assert!(
        from_portable_json(&album_with(vec![empty])).is_err(),
        "an empty list is refused"
    );
    let wrong = SmartAlbumRule {
        field: RuleField::Iso,
        operator: RuleOperator::Equals,
        value: RuleValue::List(vec!["1".into()]),
    };
    assert!(
        from_portable_json(&album_with(vec![wrong])).is_err(),
        "a list elsewhere is refused"
    );
}

#[test]
fn too_many_keywords_in_total_are_refused() {
    let list = |n: usize| SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::AnyOf,
        value: RuleValue::List((0..n).map(|i| format!("k{i}")).collect()),
    };
    let album = |rules| SmartAlbum::new(String::new(), String::new(), MatchMode::Any, rules);
    let half = MAX_KEYWORDS / 2;
    assert!(
        album(vec![list(half), list(half)]).build_sql().is_ok(),
        "exactly the limit compiles"
    );
    let camera = SmartAlbumRule {
        field: RuleField::Camera,
        operator: RuleOperator::Equals,
        value: RuleValue::List(vec!["Canon".into(), "EOS R5".into()]),
    };
    assert!(
        album(vec![list(half), list(half), camera])
            .build_sql()
            .is_ok(),
        "a camera's make and model are not keywords"
    );
    let err = album(vec![list(half), list(half + 1)])
        .build_sql()
        .expect_err("one keyword over the limit");
    assert_eq!(err.to_string(), "Too many keywords in this album");

    // Import: 11 rules of 100 keywords each pass the per-rule limit but
    // not the total, so the file is refused before any query runs.
    let file = album_with(vec![list(100); 11]);
    let err = from_portable_json(&file).expect_err("too many keywords in the file");
    assert_eq!(err.to_string(), "Too many keywords in this album");
}

fn album_with(rules: Vec<SmartAlbumRule>) -> String {
    to_portable_json(&SmartAlbum::new(
        "Big".into(),
        "folder".into(),
        MatchMode::Any,
        rules,
    ))
    .expect("export")
}

#[test]
fn portable_json_refuses_oversized_input() {
    let many = album_with(vec![
        rule_for(RuleField::IsFavorite);
        MAX_PORTABLE_RULES + 1
    ]);
    let err = from_portable_json(&many).expect_err("too many rules");
    assert!(
        err.to_string().contains("more than 100 rules"),
        "the error says why: {err}"
    );
    assert!(
        from_portable_json(&album_with(vec![
            rule_for(RuleField::IsFavorite);
            MAX_PORTABLE_RULES
        ]))
        .is_ok(),
        "exactly the limit is fine"
    );

    let long = SmartAlbumRule {
        field: RuleField::Filename,
        operator: RuleOperator::Contains,
        value: RuleValue::Text("x".repeat(MAX_PORTABLE_TEXT_CHARS + 1)),
    };
    let err = from_portable_json(&album_with(vec![long])).expect_err("too long a value");
    assert!(
        err.to_string().contains("too long"),
        "the error says why: {err}"
    );

    let huge = format!(
        "{}{}",
        album_with(vec![rule_for(RuleField::IsFavorite)]),
        " ".repeat(MAX_PORTABLE_BYTES)
    );
    let err = from_portable_json(&huge).expect_err("too large a file");
    assert!(
        err.to_string().contains("too large"),
        "the error says why: {err}"
    );
}

#[test]
fn sub_group_sql_wraps_group_with_parentheses_and_combines_with_root() {
    let fav = SmartAlbumRule {
        field: RuleField::IsFavorite,
        operator: RuleOperator::Equals,
        value: RuleValue::Bool(true),
    };
    let tag_beach = SmartAlbumRule {
        field: RuleField::Tag,
        operator: RuleOperator::Contains,
        value: RuleValue::Text("beach".into()),
    };
    let rating = SmartAlbumRule {
        field: RuleField::Rating,
        operator: RuleOperator::AtLeast,
        value: RuleValue::Integer(4),
    };
    let album = SmartAlbum::new(
        "Nested".into(),
        "sparkles".into(),
        MatchMode::All,
        vec![fav],
    )
    .with_sub_group(Some(SmartAlbumGroup {
        match_mode: MatchMode::Any,
        rules: vec![tag_beach, rating],
    }));

    let (where_sql, params) = album.build_sql().expect("compiles");
    assert!(
        where_sql.contains(" AND (") && where_sql.contains(" OR "),
        "nested ANY group sits parenthesized inside root ALL: {where_sql}"
    );
    assert_eq!(params.len(), 3);
}

#[test]
fn stored_rules_round_trip_flat_and_with_group() {
    let fav = rule_for(RuleField::IsFavorite);
    let flat_json = encode_stored_rules(std::slice::from_ref(&fav), None).expect("encode flat");
    assert!(
        flat_json.trim_start().starts_with('['),
        "flat albums keep a bare JSON array: {flat_json}"
    );
    assert_eq!(
        decode_stored_rules(&flat_json).expect("decode flat"),
        (vec![fav.clone()], None)
    );

    let group = SmartAlbumGroup {
        match_mode: MatchMode::Any,
        rules: vec![rule_for(RuleField::Rating)],
    };
    let grouped_json =
        encode_stored_rules(std::slice::from_ref(&fav), Some(&group)).expect("encode group");
    assert_eq!(
        decode_stored_rules(&grouped_json).expect("decode group"),
        (vec![fav], Some(group))
    );
}

#[test]
fn portable_json_round_trips_sub_group_and_omits_when_none() {
    let flat = SmartAlbum::new(
        "Flat".into(),
        "sparkles".into(),
        MatchMode::All,
        vec![rule_for(RuleField::IsFavorite)],
    );
    let flat_json = to_portable_json(&flat).expect("export flat");
    assert!(
        !flat_json.contains("sub_group"),
        "flat export omits sub_group for v1 compatibility"
    );

    let group = SmartAlbumGroup {
        match_mode: MatchMode::Any,
        rules: vec![rule_for(RuleField::Rating)],
    };
    let with_group = flat.with_sub_group(Some(group.clone()));
    let json = to_portable_json(&with_group).expect("export grouped");
    let imported = from_portable_json(&json).expect("import grouped");
    assert_eq!(imported.sub_group, Some(group));
}

#[test]
fn preview_smart_album_draft_computes_total_and_per_rule_counts() {
    let catalog = crate::catalog::Catalog::open_in_memory().expect("catalog");
    let mut item_a = crate::catalog::tests_support::video_item("/a.jpg");
    item_a.is_favorite = true;
    let mut item_b = crate::catalog::tests_support::video_item("/b.jpg");
    item_b.is_favorite = true;
    let mut item_c = crate::catalog::tests_support::video_item("/c.jpg");
    item_c.is_favorite = false;
    let inserted = catalog
        .insert_or_update_batch(&[item_a, item_b, item_c])
        .expect("seed");
    catalog
        .set_ratings(&[
            (inserted[0].id, 5),
            (inserted[1].id, 2),
            (inserted[2].id, 5),
        ])
        .expect("set ratings");

    let fav = SmartAlbumRule {
        field: RuleField::IsFavorite,
        operator: RuleOperator::Equals,
        value: RuleValue::Bool(true),
    };
    let five_stars = SmartAlbumRule {
        field: RuleField::Rating,
        operator: RuleOperator::Equals,
        value: RuleValue::Integer(5),
    };
    let zero_hits = SmartAlbumRule {
        field: RuleField::Rating,
        operator: RuleOperator::Equals,
        value: RuleValue::Integer(1),
    };

    let result = catalog.preview_smart_album_draft(&DraftPreviewRequest {
        match_mode: MatchMode::All,
        rules: vec![Some(fav.clone()), None],
        sub_group: Some((MatchMode::Any, vec![Some(five_stars), Some(zero_hits)])),
        limit: 8,
    });

    assert!(
        result.total.is_err(),
        "an invalid top-level row keeps total invalid"
    );
    assert_eq!(
        result.rule_counts,
        vec![Some(2), None],
        "valid sibling rules still report standalone hit counts"
    );
    assert_eq!(result.sub_group_rule_counts, vec![Some(2), Some(0)]);
    assert_eq!(result.sub_group_count, Some(2));

    let valid_result = catalog.preview_smart_album_draft(&DraftPreviewRequest {
        match_mode: MatchMode::All,
        rules: vec![Some(fav)],
        sub_group: Some((
            MatchMode::Any,
            vec![Some(SmartAlbumRule {
                field: RuleField::Rating,
                operator: RuleOperator::Equals,
                value: RuleValue::Integer(5),
            })],
        )),
        limit: 8,
    });
    assert_eq!(valid_result.total.unwrap(), 1);
    assert_eq!(valid_result.items.len(), 1);
}

//! A key that `plugin.json` gives two times in one object is refused by its path. A JSON reader that
//! keeps the last value would hide the first one from the review.

use camcraft_plugin::{PluginError, parse_manifest};

use crate::good;

/// The good manifest as text, with `from` replaced by `to` one time.
fn text_with(from: &str, to: &str) -> String {
    let text = serde_json::to_string_pretty(&good()).expect("text");
    assert!(text.contains(from), "the fixture has {from:?}");
    text.replacen(from, to, 1)
}

fn refusal(text: &str) -> (String, String) {
    match parse_manifest(text.as_bytes()) {
        Err(PluginError::InvalidManifest { field, why }) => (field, why),
        other => panic!("expected InvalidManifest, got {other:?}"),
    }
}

#[test]
fn a_duplicate_top_level_key_is_refused_by_name() {
    let text = text_with("\"name\": \"OFF mesh importer\",", "\"name\": \"OFF mesh importer\", \"name\": \"Other\",");
    let (field, why) = refusal(&text);
    assert_eq!(field, "name");
    assert!(why.contains("two times"), "{why}");
}

#[test]
fn a_duplicate_nested_key_is_refused_with_its_path() {
    let text = text_with("\"kind\": \"importer\",", "\"kind\": \"importer\", \"kind\": \"importer\",");
    assert_eq!(refusal(&text).0, "runtime.entries[0].kind");
    let text = text_with("\"input_folder\": true,", "\"input_folder\": true, \"input_folder\": false,");
    assert_eq!(refusal(&text).0, "runtime.permissions.input_folder");
    let text = text_with("\"flip\": {", "\"flip\": {}, \"flip\": {");
    assert_eq!(refusal(&text).0, "runtime.entries[0].input_schema.properties.flip");
}

#[test]
fn keys_that_are_equal_after_escapes_are_duplicates() {
    let text = text_with("\"name\": \"OFF mesh importer\",", "\"name\": \"OFF mesh importer\", \"n\\u0061me\": \"x\",");
    assert_eq!(refusal(&text).0, "name");
}

#[test]
fn the_same_key_in_two_objects_is_not_a_duplicate() {
    // `type` is in the schema and in each property; `name` is at the top and in the entry.
    assert!(parse_manifest(serde_json::to_string(&good()).expect("text").as_bytes()).is_ok());
}

//! The manifest fields that have the same names and shapes as in SolidCraft's published plugin manifest:
//! `optional_capabilities`, `extensions`, an optional `min_host_version` and `label`, `file_first`,
//! `input_property_order`, the slot objects, and CamCraft's own entry field `formats`.

use std::collections::BTreeMap;

use camcraft_plugin::{ModelFormat, PluginError, Slot, SlotKind, Version, parse_manifest};
use serde_json::{Value, json};

use crate::{good, parse, refused_field, with};

fn field_of(pointer: &str, new: Option<Value>) -> String {
    refused_field(parse(&with(pointer, new)))
}

#[test]
fn optional_capabilities_are_kept_and_only_served_ones_are_granted() {
    let m = parse(&with("/optional_capabilities", Some(json!(["user-storage@0.1", "evaluate@0.2"])))).expect("valid");
    assert_eq!(m.optional_capabilities.len(), 2);
    let granted: Vec<String> = m.granted_capabilities().iter().map(ToString::to_string).collect();
    assert_eq!(granted, ["formats@0.1"]);
    // A malformed optional capability is refused; a name is listed one time across both lists.
    assert_eq!(field_of("/optional_capabilities", Some(json!(["evaluate"]))), "optional_capabilities[0]");
    assert_eq!(field_of("/optional_capabilities", Some(json!(["formats@0.1"]))), "optional_capabilities[0]");
    assert_eq!(field_of("/optional_capabilities", Some(json!("formats@0.1"))), "optional_capabilities");
}

#[test]
fn the_formats_capability_must_be_required() {
    let mut value = good();
    value["capabilities"] = json!(["user-storage@0.1"]);
    value["optional_capabilities"] = json!(["formats@0.1"]);
    let result = parse(&value);
    assert!(matches!(result, Err(PluginError::Unsupported(_))), "{result:?}");
    // With only a served optional capability left, `formats` is missing from the required list.
    let mut value = good();
    value["capabilities"] = json!([]);
    assert_eq!(refused_field(parse(&value)), "capabilities");
}

#[test]
fn a_capability_may_have_a_patch_number() {
    let m = parse(&with("/capabilities", Some(json!(["formats@0.1.7"])))).expect("valid");
    assert_eq!(m.capabilities[0].to_string(), "formats@0.1");
}

#[test]
fn extensions_are_free_json_metadata() {
    let extensions = json!({ "camcraft": { "note": [1, 2, { "x": null }] }, "other-host": "kept" });
    let m = parse(&with("/extensions", Some(extensions.clone()))).expect("valid");
    assert_eq!(Value::Object(m.extensions), extensions);
    assert_eq!(field_of("/extensions", Some(json!([]))), "extensions");
}

#[test]
fn min_host_version_is_optional_and_means_camcraft() {
    let m = parse(&with("/min_host_version", None)).expect("valid");
    assert_eq!(m.min_host_version, None);
    assert!(m.check_host(Version { major: 0, minor: 0, patch: 1 }).is_ok());
}

#[test]
fn the_label_is_optional() {
    let m = parse(&with("/runtime/entries/0/label", None)).expect("valid");
    assert_eq!(m.entry("off").map(|e| e.label.as_str()), Some(""));
    assert_eq!(m.entry("off").map(|e| m.label_of(e)), Some("OFF mesh importer"));
}

#[test]
fn file_first_is_a_flag() {
    let m = parse(&good()).expect("valid");
    assert_eq!(m.entry("off").map(|e| e.file_first), Some(false));
    let m = parse(&with("/runtime/entries/0/file_first", Some(json!(true)))).expect("valid");
    assert_eq!(m.entry("off").map(|e| e.file_first), Some(true));
    assert_eq!(field_of("/runtime/entries/0/file_first", Some(json!("yes"))), "runtime.entries[0].file_first");
}

#[test]
fn the_property_order_is_the_declared_order() {
    let text = r#"{"id":"o","name":"O","version":"1.0.0","capabilities":["formats@0.1"],
      "runtime":{"module":"o.wasm","entries":[{"name":"o","kind":"importer","extensions":["o"],"formats":["obj"],
        "input_schema":{"type":"object","properties":{
          "zeta":{"type":"number"},"alpha":{"type":"boolean"},
          "inner":{"type":"object","properties":{"b":{"type":"string"},"a":{"type":"string"}}}}}}]}}"#;
    let m = parse_manifest(text.as_bytes()).expect("valid");
    let order = &m.runtime.entries[0].input_property_order;
    let want: BTreeMap<String, Vec<String>> = [
        (String::new(), vec!["zeta".to_string(), "alpha".into(), "inner".into()]),
        ("/properties/inner".to_string(), vec!["b".to_string(), "a".into()]),
    ]
    .into();
    assert_eq!(order, &want);
}

#[test]
fn an_explicit_property_order_is_checked() {
    let m = parse(&with("/runtime/entries/0/input_property_order", Some(json!({ "": ["units", "scale", "flip"] }))))
        .expect("valid");
    assert_eq!(m.runtime.entries[0].input_property_order[""], ["units", "scale", "flip"]);
    let at = "runtime.entries[0].input_property_order";
    assert_eq!(field_of("/runtime/entries/0/input_property_order", Some(json!({ "": ["nope"] }))), at);
    assert_eq!(field_of("/runtime/entries/0/input_property_order", Some(json!({ "": ["scale", "scale"] }))), at);
    assert_eq!(field_of("/runtime/entries/0/input_property_order", Some(json!({ "/properties/scale": ["x"] }))), at);
    assert_eq!(field_of("/runtime/entries/0/input_property_order", Some(json!([]))), at);
}

#[test]
fn slots_are_menu_or_ribbon_objects() {
    let slots = json!([{ "kind": "menu", "name": "File" }, { "kind": "ribbon", "name": "Setup", "label": "OFF" }]);
    let m = parse(&with("/runtime/entries/0/slots", Some(slots))).expect("valid");
    assert_eq!(
        m.runtime.entries[0].slots,
        [
            Slot { kind: SlotKind::Menu, name: "File".into(), label: None },
            Slot { kind: SlotKind::Ribbon, name: "Setup".into(), label: Some("OFF".into()) },
        ]
    );
    let at = "runtime.entries[0].slots[0]";
    assert_eq!(field_of("/runtime/entries/0/slots", Some(json!([{ "kind": "panel", "name": "x" }]))), format!("{at}.kind"));
    assert_eq!(field_of("/runtime/entries/0/slots", Some(json!([{ "kind": "menu" }]))), format!("{at}.name"));
    assert_eq!(field_of("/runtime/entries/0/slots", Some(json!([{ "kind": "menu", "name": "x", "y": 1 }]))), format!("{at}.y"));
}

#[test]
fn an_importer_declares_its_result_formats() {
    let m = parse(&with("/runtime/entries/0/formats", Some(json!(["stl", "obj", "step", "sc"])))).expect("valid");
    assert_eq!(m.runtime.entries[0].formats, [ModelFormat::Stl, ModelFormat::Obj, ModelFormat::Step, ModelFormat::Sc]);
    let at = "runtime.entries[0].formats";
    assert_eq!(field_of("/runtime/entries/0/formats", None), at);
    assert_eq!(field_of("/runtime/entries/0/formats", Some(json!([]))), at);
    assert_eq!(field_of("/runtime/entries/0/formats", Some(json!(["stl", "stl"]))), format!("{at}[1]"));
    match parse(&with("/runtime/entries/0/formats", Some(json!(["iges"])))) {
        Err(PluginError::InvalidManifest { field, why }) => {
            assert_eq!(field, format!("{at}[0]"));
            assert!(why.contains("iges") && why.contains("stl, obj, step, sc"), "{why}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn camcraft_schema_annotations_are_read_and_solidcraft_ones_are_named() {
    let schema = json!({ "type": "object", "x-camcraft-field-order": "declared", "properties": {} });
    let m = parse(&with("/runtime/entries/0/input_schema", Some(schema))).expect("valid");
    assert_eq!(m.runtime.entries[0].drawable, camcraft_plugin::Drawable::Yes);
    let schema = json!({ "type": "object", "x-camcraft-field-order": "sorted", "properties": {} });
    assert_eq!(
        field_of("/runtime/entries/0/input_schema", Some(schema)),
        "runtime.entries[0].input_schema.x-camcraft-field-order"
    );
    let schema = json!({ "type": "object", "x-solidcraft-field-order": "declared", "properties": {} });
    let m = parse(&with("/runtime/entries/0/input_schema", Some(schema))).expect("kept");
    match &m.runtime.entries[0].drawable {
        camcraft_plugin::Drawable::No(why) => assert!(why.contains("x-camcraft-"), "{why}"),
        camcraft_plugin::Drawable::Yes => panic!("a SolidCraft annotation is not read"),
    }
}

//! A valid importer manifest parses to the values it has, with defaults where it has none.

use camcraft_plugin::{Drawable, EntryKind, Limits, ModelFormat, Slot, SlotKind, Version};
use serde_json::json;

use crate::{good, parse, with};

#[test]
fn a_valid_importer_manifest_parses() {
    let m = parse(&good()).expect("valid");
    assert_eq!(m.id, "off-mesh");
    assert_eq!(m.name, "OFF mesh importer");
    assert_eq!(m.version, Version { major: 1, minor: 2, patch: 3 });
    assert_eq!(m.min_host_version, Some(Version { major: 0, minor: 27, patch: 0 }));
    assert_eq!(m.capabilities.len(), 1);
    assert_eq!(m.capabilities[0].to_string(), "formats@0.1");
    assert_eq!(m.kind(), EntryKind::Importer);
    assert_eq!(m.runtime.module, "off_mesh.wasm");
    let entry = m.entry("off").expect("entry off");
    assert_eq!(entry.extensions, ["off", "noff"]);
    assert_eq!(entry.label, "OFF mesh");
    assert_eq!(entry.drawable, Drawable::Yes);
    assert_eq!(entry.slots, [Slot { kind: SlotKind::Menu, name: "File".into(), label: None }]);
    assert_eq!(entry.formats, [ModelFormat::Stl]);
    assert!(!entry.file_first);
    assert!(m.optional_capabilities.is_empty() && m.extensions.is_empty());
    assert!(m.runtime.permissions.input_folder);
    assert_eq!(m.runtime.limits, Limits::DEFAULT);
}

#[test]
fn defaults_are_the_documented_values() {
    assert_eq!(
        Limits::DEFAULT,
        Limits { fuel: 10_000_000, memory_mib: 64, deadline_ms: 5_000, host_calls: 256, stack_kib: 512 }
    );
    let m = parse(&with("/runtime/permissions", None)).expect("valid without permissions");
    assert!(!m.runtime.permissions.input_folder);
    let m = parse(&with("/description", None)).expect("valid without description");
    assert_eq!(m.description, "");
}

#[test]
fn a_schema_outside_the_subset_is_kept_and_flagged() {
    let schema = json!({ "type": "object", "properties": { "points": { "type": "array" } } });
    let m = parse(&with("/runtime/entries/0/input_schema", Some(schema.clone()))).expect("kept");
    let entry = m.entry("off").expect("entry");
    assert_eq!(entry.input_schema, schema);
    match &entry.drawable {
        Drawable::No(why) => assert!(why.contains("points") && why.contains("array"), "{why}"),
        Drawable::Yes => panic!("an array property is not drawable"),
    }
    let schema = json!({ "type": "object", "$defs": {} });
    let m = parse(&with("/runtime/entries/0/input_schema", Some(schema))).expect("kept");
    assert!(matches!(m.entry("off").map(|e| &e.drawable), Some(Drawable::No(_))));
}

#[test]
fn a_missing_schema_is_an_empty_object_schema() {
    let m = parse(&with("/runtime/entries/0/input_schema", None)).expect("valid");
    let entry = m.entry("off").expect("entry");
    assert_eq!(entry.input_schema, json!({ "type": "object", "properties": {} }));
    assert_eq!(entry.drawable, Drawable::Yes);
}

#[test]
fn the_host_version_check_refuses_an_older_host() {
    let m = parse(&good()).expect("valid");
    assert!(m.check_host(Version { major: 0, minor: 27, patch: 0 }).is_ok());
    assert!(m.check_host(Version { major: 1, minor: 0, patch: 0 }).is_ok());
    let err = m.check_host(Version { major: 0, minor: 26, patch: 9 }).expect_err("older host");
    assert_eq!(
        err.to_string(),
        "not supported: the plugin needs CamCraft 0.27.0 or newer, and this is CamCraft 0.26.9"
    );
}

#[test]
fn the_wit_file_is_the_published_package() {
    let line = camcraft_plugin::WIT.lines().find(|l| l.starts_with("package ")).expect("package line");
    assert_eq!(line, format!("package {};", camcraft_plugin::WIT_PACKAGE));
    assert!(camcraft_plugin::WIT.contains("world importer-plugin {"));
    assert!(!camcraft_plugin::WIT.contains("evaluate"), "the world has no evaluate interface");
    assert_eq!(camcraft_plugin::IMPORTER_IMPORTS.len(), 6);
    for import in camcraft_plugin::IMPORTER_IMPORTS {
        let name = import.trim_start_matches("camcraft:plugin/").trim_end_matches("@0.1.0");
        assert!(camcraft_plugin::WIT.contains(&format!("interface {name} {{")), "{name}");
    }
}

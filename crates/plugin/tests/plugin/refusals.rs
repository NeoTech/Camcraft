//! Each refusal of a wrong manifest names its field.

use camcraft_plugin::{Limit, MAX_MANIFEST_BYTES, PluginError, parse_manifest};
use serde_json::{Value, json};

use crate::{good, parse, refused_field, with};

fn field_of(pointer: &str, new: Option<Value>) -> String {
    refused_field(parse(&with(pointer, new)))
}

#[test]
fn unknown_fields_are_refused_where_they_are() {
    assert_eq!(field_of("/homepage", Some(json!("x"))), "homepage");
    assert_eq!(field_of("/updates", Some(json!({ "github": "a/b" }))), "updates");
    assert_eq!(field_of("/runtime/api", Some(json!("x"))), "runtime.api");
    assert_eq!(field_of("/runtime/entries/0/effect", Some(json!("edit"))), "runtime.entries[0].effect");
    assert_eq!(field_of("/runtime/permissions/files", Some(json!([]))), "runtime.permissions.files");
    assert_eq!(field_of("/runtime/limits", Some(json!({ "threads": 2 }))), "runtime.limits.threads");
}

#[test]
fn missing_required_fields_are_named() {
    for (pointer, field) in [
        ("/id", "id"),
        ("/name", "name"),
        ("/version", "version"),
        ("/capabilities", "capabilities"),
        ("/runtime", "runtime"),
        ("/runtime/module", "runtime.module"),
        ("/runtime/entries", "runtime.entries"),
        ("/runtime/entries/0/kind", "runtime.entries[0].kind"),
        ("/runtime/entries/0/extensions", "runtime.entries[0].extensions"),
        ("/runtime/entries/0/formats", "runtime.entries[0].formats"),
    ] {
        assert_eq!(field_of(pointer, None), field, "{pointer}");
    }
}

#[test]
fn the_id_is_lowercase_slug_of_at_most_64() {
    for bad in ["Off-Mesh", "off_mesh", "-off", "off-", "", "off mesh", "öff"] {
        assert_eq!(field_of("/id", Some(json!(bad))), "id", "{bad:?}");
    }
    assert_eq!(field_of("/id", Some(json!("a".repeat(65)))), "id");
    assert!(parse(&with("/id", Some(json!("a".repeat(64))))).is_ok());
    assert!(parse(&with("/id", Some(json!("off-2")))).is_ok());
}

#[test]
fn versions_are_strict_major_minor_patch() {
    for bad in ["1.2", "1.2.3.4", "01.2.3", "1.2.3-rc1", "1.2.3+b", " 1.2.3", "v1.2.3", "1..3", "x.y.z"] {
        assert_eq!(field_of("/version", Some(json!(bad))), "version", "{bad:?}");
        assert_eq!(field_of("/min_host_version", Some(json!(bad))), "min_host_version", "{bad:?}");
    }
    assert!(parse(&with("/version", Some(json!("0.0.0")))).is_ok());
    assert!(parse(&with("/version", Some(json!("10.20.30")))).is_ok());
}

#[test]
fn texts_have_length_limits_and_no_control_characters() {
    assert_eq!(field_of("/name", Some(json!("a".repeat(81)))), "name");
    assert_eq!(field_of("/name", Some(json!("two\nlines"))), "name");
    assert_eq!(field_of("/description", Some(json!("d".repeat(241)))), "description");
    assert_eq!(field_of("/runtime/entries/0/label", Some(json!(""))), "runtime.entries[0].label");
    assert_eq!(field_of("/name", Some(json!(7))), "name");
}

#[test]
fn only_the_importer_kind_is_accepted() {
    for kind in ["exporter", "command", "panel", "Importer"] {
        let result = parse(&with("/runtime/entries/0/kind", Some(json!(kind))));
        match result {
            Err(PluginError::InvalidManifest { field, why }) => {
                assert_eq!(field, "runtime.entries[0].kind");
                assert!(why.contains(kind), "the refusal names the kind: {why}");
            }
            other => panic!("{kind}: {other:?}"),
        }
    }
}

#[test]
fn one_kind_and_distinct_entry_names() {
    let mut two = good();
    let first = two.pointer("/runtime/entries/0").cloned().expect("entry");
    two.pointer_mut("/runtime/entries").and_then(Value::as_array_mut).expect("entries").push(first);
    assert_eq!(refused_field(parse(&two)), "runtime.entries[1].name");
    assert_eq!(field_of("/runtime/entries", Some(json!([]))), "runtime.entries");
    assert_eq!(field_of("/runtime/entries/0/name", Some(json!("Off"))), "runtime.entries[0].name");
}

#[test]
fn the_module_is_one_lowercase_wasm_file_name() {
    for bad in ["off.WASM", "Off.wasm", "dir/off.wasm", "../off.wasm", "off.wat", ".wasm", "off", "c:\\off.wasm"] {
        assert_eq!(field_of("/runtime/module", Some(json!(bad))), "runtime.module", "{bad:?}");
    }
}

#[test]
fn extensions_are_lowercase_without_the_dot() {
    let at = "runtime.entries[0].extensions[0]";
    let err = parse(&with("/runtime/entries/0/extensions", Some(json!([".off"]))));
    match err {
        Err(PluginError::InvalidManifest { field, why }) => {
            assert_eq!(field, at);
            assert!(why.contains("dot"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(field_of("/runtime/entries/0/extensions", Some(json!(["OFF"]))), at);
    assert_eq!(field_of("/runtime/entries/0/extensions", Some(json!(["of f"]))), at);
    assert_eq!(field_of("/runtime/entries/0/extensions", Some(json!(["off", "off"]))), "runtime.entries[0].extensions[1]");
    assert_eq!(field_of("/runtime/entries/0/extensions", Some(json!([]))), "runtime.entries[0].extensions");
}

#[test]
fn the_input_schema_must_be_an_object_and_slots_objects() {
    assert_eq!(field_of("/runtime/entries/0/input_schema", Some(json!([1]))), "runtime.entries[0].input_schema");
    assert_eq!(field_of("/runtime/entries/0/slots", Some(json!(["File"]))), "runtime.entries[0].slots");
}

#[test]
fn network_permission_is_refused() {
    let result = parse(&with("/runtime/permissions/net", Some(json!(true))));
    assert_eq!(refused_field(result), "runtime.permissions.net");
    assert_eq!(field_of("/runtime/permissions/net", Some(json!("no"))), "runtime.permissions.net");
    assert_eq!(field_of("/runtime/permissions/input_folder", Some(json!(1))), "runtime.permissions.input_folder");
}

#[test]
fn the_file_must_be_a_json_object() {
    assert_eq!(refused_field(parse_manifest(b"not json")), "plugin.json");
    assert_eq!(refused_field(parse_manifest(b"[]")), "plugin.json");
    assert_eq!(refused_field(parse_manifest(&[0xff, 0xfe])), "plugin.json");
}

#[test]
fn a_manifest_over_64_kib_is_refused_before_it_is_read() {
    let mut value = good();
    value["description"] = json!("x");
    let mut text = value.to_string();
    text.push_str(&" ".repeat(MAX_MANIFEST_BYTES as usize - text.len()));
    assert!(parse_manifest(text.as_bytes()).is_ok(), "exactly 64 KiB is allowed");
    text.push(' ');
    assert_eq!(
        parse_manifest(text.as_bytes()),
        Err(PluginError::LimitExceeded { limit: Limit::ManifestSize, allowed: 64 * 1024 })
    );
}

#[test]
fn each_reserved_kind_is_refused_as_not_run_yet() {
    // The kinds that later issues add (command plugins, exporters, a machine connection) are named:
    // a package that asks for one is told that this host does not run it yet, not that the kind
    // is unknown.
    for kind in ["command", "exporter", "machine"] {
        let err = parse(&with("/runtime/entries/0/kind", Some(json!(kind)))).expect_err("refused");
        assert_eq!(
            err.to_string(),
            format!(
                "plugin.json is not valid: runtime.entries[0].kind: this host does not run `{kind}` entries; \
                 the only kind is `importer`"
            ),
        );
    }
}

#[test]
fn refusal_texts_are_plain_english() {
    let err = parse(&with("/runtime/entries/0/kind", Some(json!("panel")))).expect_err("refused");
    assert_eq!(
        err.to_string(),
        "plugin.json is not valid: runtime.entries[0].kind: `panel` is not a kind that this CamCraft runs; \
         the only kind is `importer`"
    );
    let err = parse(&with("/runtime/entries/0/kind", Some(json!("exporter")))).expect_err("refused");
    assert_eq!(
        err.to_string(),
        "plugin.json is not valid: runtime.entries[0].kind: this host does not run `exporter` entries; \
         the only kind is `importer`"
    );
    let err = PluginError::LimitExceeded { limit: Limit::Fuel, allowed: 10_000_000 };
    assert_eq!(err.to_string(), "limit exceeded: fuel 10000000");
    assert_eq!(PluginError::Cancelled.to_string(), "the run was cancelled");
}

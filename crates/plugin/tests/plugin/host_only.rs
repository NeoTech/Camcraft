//! The fields and kinds that SolidCraft's plugin manifest has and CamCraft does not run are refused by
//! name, with the text "this host does not run". A package that uses one is never run with that part
//! dropped. Any other unknown field is refused as unknown.

use camcraft_plugin::PluginError;
use serde_json::{Value, json};

use crate::{parse, with};

fn host_only(pointer: &str, value: Value) -> (String, String) {
    match parse(&with(pointer, Some(value))) {
        Err(PluginError::InvalidManifest { field, why }) => (field, why),
        other => panic!("{pointer}: expected InvalidManifest, got {other:?}"),
    }
}

#[test]
fn solidcraft_only_fields_are_refused_by_name() {
    let cases = [
        ("/shaders", json!([]), "shaders"),
        ("/themes", json!([]), "themes"),
        ("/updates", json!({ "github": "a/b" }), "updates"),
        ("/runtime/commands", json!(["model.add"]), "runtime.commands"),
        ("/runtime/listeners", json!([]), "runtime.listeners"),
        ("/runtime/ribbon_groups", json!([]), "runtime.ribbon_groups"),
        ("/runtime/ui", json!({}), "runtime.ui"),
        ("/runtime/data_format", json!(1), "runtime.data_format"),
        ("/runtime/entries/0/dialog_hook", json!(true), "runtime.entries[0].dialog_hook"),
        ("/runtime/entries/0/job", json!(false), "runtime.entries[0].job"),
        ("/runtime/entries/0/model_group", json!(true), "runtime.entries[0].model_group"),
        ("/runtime/entries/0/needs_plugin_data", json!(false), "runtime.entries[0].needs_plugin_data"),
    ];
    for (pointer, value, path) in cases {
        let (field, why) = host_only(pointer, value);
        assert_eq!(field, path, "{pointer}");
        let name = path.rsplit('.').next().unwrap_or(path);
        assert_eq!(why, format!("this host does not run `{name}`"), "{pointer}");
    }
}

#[test]
fn command_and_exporter_entries_are_refused_by_name() {
    for kind in ["command", "exporter"] {
        let (field, why) = host_only("/runtime/entries/0/kind", json!(kind));
        assert_eq!(field, "runtime.entries[0].kind");
        assert_eq!(why, format!("this host does not run `{kind}` entries; the only kind is `importer`"));
    }
}

#[test]
fn an_effect_other_than_open_is_refused() {
    let m = parse(&with("/runtime/entries/0/effect", Some(json!("open")))).expect("open is an importer's effect");
    assert!(m.entry("off").is_some());
    for effect in ["edit", "read"] {
        let (field, why) = host_only("/runtime/entries/0/effect", json!(effect));
        assert_eq!(field, "runtime.entries[0].effect");
        assert!(why.starts_with(&format!("this host does not run the effect `{effect}`")), "{why}");
    }
    let (field, _) = host_only("/runtime/entries/0/effect", json!(1));
    assert_eq!(field, "runtime.entries[0].effect");
}

#[test]
fn a_ribbon_slot_model_group_is_refused_by_name() {
    let slots = json!([{ "kind": "ribbon", "name": "Model", "model_group": true }]);
    let (field, why) = host_only("/runtime/entries/0/slots", slots);
    assert_eq!(field, "runtime.entries[0].slots[0].model_group");
    assert_eq!(why, "this host does not run `model_group`");
}

#[test]
fn other_unknown_fields_stay_unknown() {
    for (pointer, path) in [
        ("/homepage", "homepage"),
        ("/runtime/api", "runtime.api"),
        ("/runtime/entries/0/icon", "runtime.entries[0].icon"),
        ("/runtime/permissions/files", "runtime.permissions.files"),
    ] {
        let (field, why) = host_only(pointer, json!([]));
        assert_eq!((field.as_str(), why.as_str()), (path, "unknown field"), "{pointer}");
    }
}

#[test]
fn an_empty_commands_list_is_accepted_so_that_a_port_can_keep_it() {
    // An importer ported from SolidCraft can keep `"commands": []`: it asks for no app command.
    let m = parse(&with("/runtime/commands", Some(json!([])))).expect("an empty commands list runs no command");
    assert!(m.entry("off").is_some());
    for (value, why) in [
        (json!(["model.add"]), "this host does not run `commands`"),
        (json!({}), "this host does not run `commands`"),
        (json!(null), "this host does not run `commands`"),
    ] {
        let (field, got) = host_only("/runtime/commands", value.clone());
        assert_eq!((field.as_str(), got.as_str()), ("runtime.commands", why), "{value}");
    }
}

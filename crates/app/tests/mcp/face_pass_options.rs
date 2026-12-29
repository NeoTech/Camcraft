//! #9902: MCP, project-file round-trip, verify, and post coverage for Face
//! `one_way`, `direction_angle`, and `stepover_overrun`.
//! Provenance: the generic operation tools and the Camcraft project schema.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::{Value, json};

fn face_row(client: &mut Client) -> Value {
    client.ok("get_job", json!({}))["operations"][0].clone()
}

fn assert_current(client: &mut Client, row: &Value) {
    let ver = client.ok("verify", json!({ "name": "Face" }));
    crate::common::status_word::assert_word(row, &ver);
}

#[test]
fn face_pass_options_mcp_verify_post_and_project_round_trip() {
    let dir = tmp_dir("face-pass-options");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut client = Client::new();
    client.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    client.ok("import_model", json!({ "path": stl }));
    client.ok("set_stock", json!({ "box": { "dx": 46.0, "dy": 46.0, "dz": 16.0 } }));
    client.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    client.ok(
        "add_operation",
        json!({ "kind": "Face", "tool": "EM-0600-4FL", "source": "stock", "name": "Face" }),
    );
    client.ok("generate", json!({ "name": "Face" }));
    let row = face_row(&mut client);
    assert_current(&mut client, &row);

    // Save legacy-equivalent project (all three opt-in fields omitted at defaults).
    let legacy = dir.join("legacy-face.camproj");
    client.ok("save_project", json!({ "path": legacy }));
    let raw: Value = serde_json::from_slice(&std::fs::read(&legacy).unwrap()).unwrap();
    let saved_face = raw["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Face")
        .unwrap()["operation"]["params"]["face"]
        .as_object()
        .unwrap();
    for k in ["one_way", "direction_angle", "stepover_overrun"] {
        assert!(!saved_face.contains_key(k), "default {k} should be omitted from saved JSON: {saved_face:?}");
    }

    // list_operation_types advertises all three new Face fields.
    let kinds = client.ok("list_operation_types", json!({}));
    let face_fields = kinds["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "face")
        .unwrap()["fields"]
        .as_array()
        .unwrap();
    for (name, ty) in [("one_way", "boolean"), ("direction_angle", "number"), ("stepover_overrun", "number")] {
        assert!(
            face_fields.iter().any(|f| f["name"] == name && f["type"] == ty),
            "list_operation_types missing face.{name} ({ty}): {face_fields:?}"
        );
    }

    // Edit all three options; cache becomes stale; undo restores current status.
    let edit = client.ok(
        "edit_operation",
        json!({
            "name": "Face",
            "params": { "one_way": true, "direction_angle": 45.0, "stepover_overrun": 1.5 }
        }),
    );
    assert_eq!(edit["params"]["face"]["one_way"], true);
    assert_eq!(edit["params"]["face"]["direction_angle"], 45.0);
    assert_eq!(edit["params"]["face"]["stepover_overrun"], 1.5);
    assert_eq!(face_row(&mut client)["status"], "stale");

    client.ok("undo", json!({}));
    let undone = face_row(&mut client);
    assert_current(&mut client, &undone);

    client.ok("redo", json!({}));
    let redone = face_row(&mut client);
    assert_eq!(redone["params"]["face"]["one_way"], true);
    assert_eq!(redone["params"]["face"]["direction_angle"], 45.0);
    assert_eq!(redone["params"]["face"]["stepover_overrun"], 1.5);
    assert_eq!(redone["status"], "stale");

    // Validation refusals at edit_operation.
    for bad in [
        json!({ "direction_angle": -0.001 }),
        json!({ "direction_angle": 360.0 }),
        json!({ "stepover_overrun": -0.5 }),
        json!({ "blend_turns": true }), // conflicts with one_way: true
    ] {
        let err = client.refused("edit_operation", json!({ "name": "Face", "params": bad }));
        assert!(!err.is_empty(), "{bad}");
    }

    // Generate, verify clean (no gouges), and post valid G-code.
    client.ok("generate", json!({ "name": "Face" }));
    let report = client.ok("verify", json!({ "name": "Face" }));
    crate::common::status_word::assert_word(&report["operations"][0], &report);
    assert!(
        report["findings"].as_array().unwrap().iter().all(|f| f["kind"] != "gouge"),
        "{report}"
    );
    let nc = dir.join("face.nc");
    client.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let gcode = std::fs::read_to_string(&nc).unwrap();
    assert!(gcode.contains("G0") && gcode.contains("G1"), "posted G-code should contain rapids and feeds");

    // Save/open round-trip preserves all three fields and keeps status current.
    let updated = dir.join("updated-face.camproj");
    client.ok("save_project", json!({ "path": updated }));
    client.ok("open_project", json!({ "path": updated }));
    let restored = face_row(&mut client);
    assert_eq!(restored["params"]["face"]["one_way"], true);
    assert_eq!(restored["params"]["face"]["direction_angle"], 45.0);
    assert_eq!(restored["params"]["face"]["stepover_overrun"], 1.5);
    assert_current(&mut client, &restored);

    // Explicit reset back to defaults is accepted by params_patch.
    client.ok(
        "edit_operation",
        json!({
            "name": "Face",
            "params": { "one_way": false, "direction_angle": 0.0, "stepover_overrun": 0.0 }
        }),
    );

    // Legacy file opens with defaults and its old cache remains current.
    client.ok("open_project", json!({ "path": legacy }));
    let legacy_row = face_row(&mut client);
    assert_current(&mut client, &legacy_row);

    let _ = std::fs::remove_dir_all(&dir);
}

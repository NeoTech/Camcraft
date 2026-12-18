//! #4599 b2: `add_operation` makes a Transfer from its `transfer` params through the same
//! `CreateOperation` as the GUI, `list_operation_types` lists the kind with its fields, the op
//! generates, and a transfer to the op's own setup is a tool error with the command's words.
//! Provenance: our own operation and its MCP contract.
//!
//! Gate map (#4599): covers app::mcp (add_operation, list_operation_types), app::operation
//! (transfer), app::commands (CreateOperation).

use super::Client;
use serde_json::{Value, json};

const SUB_LATHE: &str = r#"{
  "general": { "model": "SUB LATHE", "vendor": "Camcraft", "kind": "lathe" },
  "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "parts": [
    { "id": "bed", "name": "bed", "type": "table", "parts": [
      { "id": "x", "name": "X", "type": "linear", "travel": { "min": -2.0, "max": 200.0 }, "parts": [
        { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -400.0, "max": 10.0 } } ] },
      { "id": "ms", "name": "main", "type": "head", "work_spindle": { "id": "main" },
        "spindle": { "min_speed": 20.0, "max_speed": 5000.0, "power": 15.0 } },
      { "id": "z2", "name": "Z2", "type": "linear", "travel": { "min": 0.0, "max": 600.0 }, "parts": [
        { "id": "ss", "name": "sub", "type": "head",
          "work_spindle": { "id": "sub", "z_axis": "Z2", "z_sense": "post" },
          "spindle": { "min_speed": 30.0, "max_speed": 6000.0, "power": 7.5 } } ] } ] } ] } },
  "tooling": { "number_of_tools": 12 }
}"#;

#[test]
fn add_operation_makes_a_transfer_and_refuses_one_to_its_own_setup() {
    let dir = std::env::temp_dir().join(format!("camcraft-4599-b2-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("sub-lathe.mch");
    std::fs::write(&path, SUB_LATHE).expect("write");
    let mut c = Client::new();
    c.ok("load_machine", json!({ "path": path.to_string_lossy() }));
    c.ok("set_stock", json!({ "cylinder": { "diameter": 12.0, "height": 44.0 } }));
    c.ok("add_tool", json!({ "catalog": "GT-0300" }));
    c.ok("add_setup", json!({ "name": "Main" }));
    c.ok("add_setup", json!({ "name": "Sub" }));
    c.ok("set_setup_spindle", json!({ "setup": "Sub", "spindle": "sub" }));
    c.ok("set_work_offset", json!({ "setup": "Sub", "index": 2 }));
    c.ok("activate_setup", json!({ "name": "Main" }));

    let kinds = c.ok("list_operation_types", json!({}))["kinds"].as_array().cloned().unwrap_or_default();
    let kind = kinds.iter().find(|k| k["key"] == "transfer").expect("the transfer kind is listed");
    let names: Vec<&str> = kind["fields"].as_array().into_iter().flatten().filter_map(|f| f["name"].as_str()).collect();
    for want in ["to_setup", "sync_rpm", "phase_deg", "pickoff_z", "grip_length", "withdraw_z", "seat_check", "sever_check", "unload"] {
        assert!(names.contains(&want), "{want} listed: {names:?}");
    }

    let params = json!({ "to_setup": "Sub", "sync_rpm": 800.0, "phase_deg": 45.0, "pickoff_z": 120.0,
                         "grip_length": 20.0, "withdraw_z": 450.0, "unload": true });
    let made = c.ok("add_operation", json!({ "kind": "transfer", "tool": "GT-0300", "name": "T1", "params": params }));
    assert_eq!(made["kind"], json!("Transfer"), "{made}");
    c.ok("generate", json!({ "name": "T1" }));
    let job = c.ok("get_job", json!({}));
    let op = job["operations"].as_array().into_iter().flatten().find(|o| o["name"] == "T1").cloned().unwrap_or(Value::Null);
    let stored = &op["params"]["transfer"];
    assert_eq!(stored["to_setup"], json!("Sub"), "{op}");
    assert_eq!(stored["sync_rpm"], json!(800.0), "{op}");
    assert_eq!(stored["phase_deg"], json!(45.0), "{op}");
    assert_eq!(stored["unload"], json!(true), "{op}");

    let why = c.refused("add_operation", json!({ "kind": "transfer", "tool": "GT-0300", "name": "T2",
        "params": { "to_setup": "Main", "sync_rpm": 800.0, "pickoff_z": 120.0, "grip_length": 20.0, "withdraw_z": 450.0 } }));
    assert!(why.contains("T2") && why.contains("'Main'") && why.contains("its own setup"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #4599 b3: `add_operation` takes the transfer's optional `part_off` object (the Part cut
/// numbers, heights as plain numbers or height objects), `get_job` gives it back, and
/// `list_operation_types` names it as an optional field.
#[test]
fn add_operation_takes_the_part_off_cut_of_a_transfer() {
    let dir = std::env::temp_dir().join(format!("camcraft-4599-b3-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("sub-lathe.mch");
    std::fs::write(&path, SUB_LATHE).expect("write");
    let mut c = Client::new();
    c.ok("load_machine", json!({ "path": path.to_string_lossy() }));
    c.ok("set_stock", json!({ "cylinder": { "diameter": 12.0, "height": 44.0 } }));
    c.ok("add_tool", json!({ "catalog": "GT-0300" }));
    c.ok("add_setup", json!({ "name": "Main" }));
    c.ok("add_setup", json!({ "name": "Sub" }));
    c.ok("set_setup_spindle", json!({ "setup": "Sub", "spindle": "sub" }));
    c.ok("set_work_offset", json!({ "setup": "Sub", "index": 2 }));
    c.ok("activate_setup", json!({ "name": "Main" }));

    let kinds = c.ok("list_operation_types", json!({}))["kinds"].as_array().cloned().unwrap_or_default();
    let kind = kinds.iter().find(|k| k["key"] == "transfer").expect("the transfer kind is listed");
    let fields = kind["fields"].as_array().cloned().unwrap_or_default();
    let row = fields.iter().find(|f| f["name"] == "part_off").expect("part_off is listed");
    assert_eq!(row["optional"], json!(true), "{row}");

    let part_off = json!({ "tolerance": 0.05, "clearance_z": 20.0, "top_z": 28.0, "bottom_z": 10.0,
                           "stepdown": 0.5, "feed": 150.0, "plunge_feed": 60.0, "back_stock": 0.2 });
    let params = json!({ "to_setup": "Sub", "sync_rpm": 800.0, "pickoff_z": 120.0, "grip_length": 20.0,
                         "withdraw_z": 450.0, "part_off": part_off });
    let made = c.ok("add_operation", json!({ "kind": "transfer", "tool": "GT-0300", "name": "T1", "params": params }));
    assert_eq!(made["kind"], json!("Transfer"), "{made}");
    let job = c.ok("get_job", json!({}));
    let op = job["operations"].as_array().into_iter().flatten().find(|o| o["name"] == "T1").cloned().unwrap_or(Value::Null);
    let cut = &op["params"]["transfer"]["part_off"];
    assert_eq!(cut["stepdown"], json!(0.5), "{op}");
    assert_eq!(cut["plunge_feed"], json!(60.0), "{op}");
    assert_eq!(cut["back_stock"], json!(0.2), "{op}");
    assert_eq!(cut["bottom_z"]["offset"], json!(10.0), "{op}");

    let why = c.refused("add_operation", json!({ "kind": "transfer", "tool": "GT-0300", "name": "T2",
        "params": { "to_setup": "Sub", "sync_rpm": 800.0, "pickoff_z": 120.0, "grip_length": 20.0, "withdraw_z": 450.0,
                    "part_off": { "tolerance": 0.05, "clearance_z": 20.0, "top_z": 28.0, "bottom_z": 10.0,
                                  "stepdown": 0.0, "feed": 150.0, "plunge_feed": 60.0 } } }));
    assert!(why.contains("T2") && why.contains("part-off cut") && why.contains("stepdown"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

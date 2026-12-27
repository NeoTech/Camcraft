//! #4599 b1: `set_setup_spindle` states the work spindle a setup runs on, through the same
//! undoable `SetSetupSpindle` as the GUI; undo walks it back; a spindle the machine does not
//! state is a tool error with the command's own words.
//! Provenance: our own command and its MCP contract.
//!
//! Gate map (#4599): covers app::mcp (spindle_tools), app::commands (SetSetupSpindle).

use super::Client;
use serde_json::json;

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
fn set_setup_spindle_states_undoes_and_refuses_by_name() {
    let dir = std::env::temp_dir().join(format!("camcraft-4599-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("sub-lathe.mch");
    std::fs::write(&path, SUB_LATHE).expect("write");
    let mut c = Client::new();
    c.ok("load_machine", json!({ "path": path.to_string_lossy() }));
    c.ok("add_setup", json!({ "name": "Main" }));
    c.ok("add_setup", json!({ "name": "Sub" }));
    let set = c.ok("set_setup_spindle", json!({ "setup": "Sub", "spindle": "sub" }));
    assert_eq!(set, json!({ "setup": "Sub", "spindle": "sub" }));
    c.ok("undo", json!({}));
    let back = c.ok("set_setup_spindle", json!({ "setup": "Sub", "spindle": "sub" }));
    assert_eq!(back["spindle"], json!("sub"), "undo cleared it, so it can be set again");
    let why = c.refused("set_setup_spindle", json!({ "setup": "Sub", "spindle": "upper" }));
    assert!(why.contains("upper") && why.contains("SUB LATHE") && why.contains("main, sub"), "{why}");
    let cleared = c.ok("set_setup_spindle", json!({ "setup": "Sub", "spindle": null }));
    assert_eq!(cleared["spindle"], json!(null));
    let _ = std::fs::remove_dir_all(&dir);
}

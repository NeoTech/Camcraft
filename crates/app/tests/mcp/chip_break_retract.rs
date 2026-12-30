//! #9295: the Drill operation's chip-break retract over MCP: it rides `edit_operation` as
//! `chip_break_retract` (a length in mm; `null` clears it), a value that makes no chain is
//! refused by name, a stated retract posts as plain moves (no G73), and `list_operation_types`
//! names the field.
//! Provenance: our own test over the MCP drill surface.
//!
//! Gate map: covers app::mcp (edit_operation, list_operation_types), app::operation::types
//! (chip_break), app::project (params_impl).

use crate::{tmp_dir, write_bored_disc_stl, Client};
use serde_json::json;

fn words(text: &str, word: &str) -> usize {
    text.lines().filter(|l| l.split_whitespace().any(|w| w == word)).count()
}

/// Whether any object inside `v` satisfies `is`.
fn find_field(v: &serde_json::Value, is: &dyn Fn(&serde_json::Value) -> bool) -> bool {
    match v {
        serde_json::Value::Object(m) => is(v) || m.values().any(|x| find_field(x, is)),
        serde_json::Value::Array(a) => a.iter().any(|x| find_field(x, is)),
        _ => false,
    }
}

#[test]
fn the_retract_rides_edit_operation_and_posts_plain_moves() {
    let dir = tmp_dir("chip-break-retract");
    let stl = dir.join("disc.stl");
    write_bored_disc_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let kinds = c.ok("list_operation_types", json!({}));
    // The Drill kind lists the field itself, optional and off (`null`); the deep-hole pecking
    // group names a member of the same name in its shape, so a search of the text is no proof.
    let listed = |v: &serde_json::Value| v["name"] == "chip_break_retract" && v["type"] == "number" && v["default"].is_null();
    assert_eq!(kinds.to_string().matches("\"name\":\"chip_break_retract\"").count(), 1, "the field is listed once, on Drill: {kinds}");
    assert!(find_field(&kinds, &listed), "the field is listed as an optional number: {kinds}");
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 30.0, "dy": 30.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0400", "source": "disc", "name": "D1" }));
    c.ok("detect_holes", json!({ "name": "D1" }));

    let why = c.refused("edit_operation", json!({ "name": "D1", "params": { "cycle": "peck", "peck": 0.5, "chip_break_retract": 0.0 } }));
    assert!(why.contains("chip-break retract") && why.contains("must be above zero"), "{why}");
    let why = c.refused("edit_operation", json!({ "name": "D1", "params": { "cycle": "deep", "peck": 0.5, "chip_break_retract": 0.2 } }));
    assert!(why.contains("needs cycle Peck or Auto"), "{why}");

    let nc = dir.join("peck.nc");
    c.ok("edit_operation", json!({ "name": "D1", "params": { "cycle": "peck", "peck": 0.5 } }));
    c.ok("generate", json!({ "name": "D1" }));
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let canned = std::fs::read_to_string(&nc).expect("program");
    assert!(words(&canned, "G73") > 0, "none stated: the canned cycle\n{canned}");

    c.ok("edit_operation", json!({ "name": "D1", "params": { "chip_break_retract": 0.2 } }));
    c.ok("generate", json!({ "name": "D1" }));
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let plain = std::fs::read_to_string(&nc).expect("program");
    assert_eq!(words(&plain, "G73") + words(&plain, "G83") + words(&plain, "G81"), 0, "plain moves, no cycle:\n{plain}");
    let job = c.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "D1")).cloned().expect("D1");
    assert_eq!(op["params"]["drill"]["chip_break_retract"], json!(0.2), "{op}");

    // `null` clears it, and the program is the canned one again, byte for byte.
    c.ok("edit_operation", json!({ "name": "D1", "params": { "chip_break_retract": null } }));
    c.ok("generate", json!({ "name": "D1" }));
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert_eq!(std::fs::read_to_string(&nc).expect("program"), canned);
    let _ = std::fs::remove_dir_all(&dir);
}

//! #9747: MCP `add_operation` and `edit_operation` accept listed default words
//! that the project file skips on save (`holes: "lift"` on a 2D Face, toggling
//! to `"through"` and back to `"lift"` leaves params equal to an op without the field).
//! Provenance: issue #9747 MCP test plan.

use super::super::{tmp_dir, Client};
use super::fixture_fixed::write_box;
use serde_json::json;

#[test]
fn face_holes_lift_is_accepted_on_add_and_edit_and_matches_omitted_field() {
    let dir = tmp_dir("mcp_listed_values_9747");
    let stl = dir.join("block.stl");
    write_box(&stl, [0.0; 3], [40.0, 40.0, 10.0]);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("fit_stock", json!({ "margin": 0.0 }));
    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));

    let op_params = |c: &mut Client, name: &str| {
        let job = c.ok("get_job", json!({}));
        job["operations"]
            .as_array()
            .expect("operations")
            .iter()
            .find(|o| o["name"] == json!(name))
            .expect("operation")["params"]
            .clone()
    };

    c.ok("add_operation", json!({ "kind": "face", "tool": "EM-1000-4FL", "name": "F_omit", "source": "stock" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "EM-1000-4FL", "name": "F_lift", "source": "stock", "params": { "holes": "lift" } }));
    let omit = op_params(&mut c, "F_omit");
    let lift = op_params(&mut c, "F_lift");
    assert_eq!(lift, omit, "holes: \"lift\" must match omitted field");

    c.ok("edit_operation", json!({ "name": "F_lift", "params": { "holes": "through" } }));
    c.ok("edit_operation", json!({ "name": "F_lift", "params": { "holes": "lift" } }));
    let back = op_params(&mut c, "F_lift");
    assert_eq!(back, omit, "toggling through -> lift must match omitted field");
    let _ = std::fs::remove_dir_all(&dir);
}

//! #6123: a 3D Pocket and a 3D Finish of a block held in a built-in vise,
//! with their default settings. An operation whose own checks find a
//! warning that blocks the post (a gouge, a fixture hit, a rapid into the
//! part) never reports "ok": `generate`, `verify` and `get_job` say
//! "unsafe" and count the warnings.
//! Provenance: the MCP tools of this repo and its Prime Directive.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::{Value, json};

fn rows(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

#[test]
fn an_operation_its_own_checks_refuse_in_a_vise_never_reports_ok() {
    let dir = tmp_dir("unsafe-not-ok");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl }));
    c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true }));
    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    c.ok("add_operation", json!({ "kind": "3D Pocket", "tool": "EM-1000-4FL", "source": "block", "name": "Rough" }));
    c.ok("add_operation", json!({ "kind": "3D Finish", "tool": "BN-0600", "source": "block", "name": "Finish" }));

    let generated = rows(&c.ok("generate", json!({}))["generated"]);
    let verify = c.ok("verify", json!({}));
    let held: Vec<String> = rows(&verify["held_by"]).iter().filter_map(|n| n.as_str().map(str::to_owned)).collect();
    // The repro: the default 3D ops in a vise lay moves that their own
    // checks refuse. Without that the test would prove nothing.
    assert!(!held.is_empty(), "the default 3D ops in a vise hold the post: {verify}");
    assert_eq!(verify["ok"], json!(false), "{verify}");

    let job = c.ok("get_job", json!({}));
    for (surface, list) in
        [("generate", generated), ("verify", rows(&verify["operations"])), ("get_job", rows(&job["operations"]))]
    {
        assert_eq!(list.len(), 2, "{surface}: two operations: {list:?}");
        for row in &list {
            let name = row["name"].as_str().unwrap_or_default();
            if held.iter().any(|h| h == name) {
                assert_eq!(row["status"], json!("unsafe"), "{surface}: {name} is held by its own warnings: {row}");
                assert!(row["blocking"].as_u64().unwrap_or(0) > 0, "{surface}: {name} counts its blocking warnings: {row}");
            } else {
                assert_eq!(row["status"], json!("ok"), "{surface}: {name} holds nothing: {row}");
            }
        }
    }
    // The generate reply counts the warnings (the issue's second point).
    for row in rows(&c.ok("generate", json!({ "name": "Rough" }))["generated"]) {
        let all = row["warning_count"].as_u64();
        let blocking = row["blocking"].as_u64();
        assert!(all.is_some() && blocking.is_some() && all >= blocking, "generate counts the warnings: {row}");
    }
}

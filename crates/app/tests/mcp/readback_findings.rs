//! #5859: the read-back of a posted program reaches `post` and `get_readback` as structured findings:
//! a Klartext program is read back, any other post is "not checked", never passed.
//! Provenance: our own tests over the MCP surface and `camcraft_app::posting::readback`.

use crate::Client;
use serde_json::{json, Value};

/// A Face job on `machine` (a built-in name; None keeps the default machine) with `post` selected.
fn client_with_face(post: &str, machine: Option<&str>) -> Client {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    let block = dir.path().join("block.stl");
    crate::write_box_stl(&block);
    c.ok("import_model", json!({ "path": block }));
    c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
    if let Some(m) = machine {
        c.ok("load_machine", json!({ "builtin": m }));
    }
    c.ok("select_post", json!({ "post": post }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    if machine.is_some() {
        // The Picomax spindle turns 9000 rpm at most; the tool is set to a speed it takes.
        c.ok("edit_tool", json!({ "name": "EM-0400-2FL", "patch": { "rpm": 6000.0 } }));
    }
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" }));
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    c
}

fn finding_rules(v: &Value) -> Vec<String> {
    v["findings"].as_array().map(|a| a.iter().filter_map(|r| r["rule"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

#[test]
fn a_klartext_post_reads_back_in_the_post_answer_and_in_get_readback() {
    let mut c = client_with_face("Heidenhain Klartext", Some("Fehlmann Picomax 55 (iTNC 530)"));
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("job.h");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    let rb = &posted["readback"];
    assert_ne!(rb["verdict"], json!("not-checked"), "a Klartext program is read: {rb}");
    assert_ne!(rb["verdict"], json!("failed"), "a clean post reads back clean: {rb}");
    let got = c.ok("get_readback", json!({}));
    assert_eq!(got, *rb, "post and get_readback give the same read-back");
    // A rule that did not judge is a finding with a reason, never a pass.
    for f in got["findings"].as_array().expect("findings") {
        assert_eq!(f["severity"], json!("not-checked"), "{f}");
        assert!(f["message"].as_str().is_some_and(|m| !m.is_empty()), "{f}");
        assert!(f["line"].is_null(), "{f}");
    }
}

#[test]
fn a_program_that_read_back_does_not_read_is_not_checked_never_passed() {
    let mut c = client_with_face("Fanuc", None);
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("job.nc");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    let rb = &posted["readback"];
    assert_eq!(rb["verdict"], json!("not-checked"), "{rb}");
    assert_eq!(rb["blocks_post"], json!(false), "{rb}");
    assert_eq!(finding_rules(rb), vec!["read-back".to_owned()], "{rb}");
    assert_eq!(rb["findings"][0]["severity"], json!("not-checked"), "{rb}");
    assert!(rb["findings"][0]["message"].as_str().is_some_and(|m| m.contains("Heidenhain Klartext")), "{rb}");
    assert_eq!(c.ok("get_readback", json!({})), *rb);
}

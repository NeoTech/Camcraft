//! MCP tests for `add_program_entry`, `edit_program_entry`, and `after` on
//! `add_operation` / `edit_operation` (#5802).

use camcraft_app::mcp::Server;
use serde_json::{json, Value};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        Self { server: Server::new(), next: 1 }
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": args }
        });
        let resp = self.server.handle_line(&req.to_string()).expect("response");
        let v: Value = serde_json::from_str(&resp).expect("valid json");
        let res = &v["result"];
        let is_err = res["isError"].as_bool().unwrap_or(false);
        let text = res["content"][0]["text"].as_str().unwrap_or("{}");
        let parsed: Value = serde_json::from_str(text).unwrap_or_else(|_| json!({ "raw": text }));
        (is_err, parsed)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, v) = self.call(name, args);
        assert!(!err, "{name} failed: {v}");
        v
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, v) = self.call(name, args);
        assert!(err, "{name} unexpectedly succeeded: {v}");
        v.to_string()
    }
}

#[test]
fn add_edit_undo_and_post_program_entries_and_after_action() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    let op1 = c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Op1", "after": "optional-stop" }));
    assert_eq!(op1["after"], json!("optional-stop"));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Op2" }));

    let e1 = c.ok("add_program_entry", json!({ "action": "program-stop", "after": "Op1" }));
    let key = e1["entry"].as_str().unwrap().to_owned();
    assert_eq!(e1["action"], json!("program-stop"));
    assert_eq!(e1["suppressed"], json!(false));

    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["after"], json!("optional-stop"));
    assert_eq!(job["program_entries"][0]["key"], json!(key));
    assert_eq!(job["program_entries"][0]["action"], json!("program-stop"));

    let edited = c.ok("edit_program_entry", json!({ "name": key, "action": "go-home", "suppressed": true }));
    assert_eq!(edited["action"], json!("go-home"));
    assert_eq!(edited["suppressed"], json!(true));

    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["program_entries"][0]["suppressed"], json!(false));

    let op2_edited = c.ok("edit_operation", json!({ "name": "Op2", "after": "program-stop" }));
    assert_eq!(op2_edited["after"], json!("program-stop"));

    let bad = c.refused("add_program_entry", json!({ "action": "program-stop", "after": "Nope" }));
    assert!(bad.contains("Nope"), "{bad}");
    let bad_edit = c.refused("edit_program_entry", json!({ "name": key }));
    assert!(bad_edit.contains("action"), "{bad_edit}");
}

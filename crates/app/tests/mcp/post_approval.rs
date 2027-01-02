//! #2074, #10170: the calls of the post tools that a live app session shows to the user first.
//! Provenance: our own tests over the approval table of the MCP surface.
//!
//! Gate map: covers app::mcp::live (requires_approval).

use camcraft_app::mcp::{GateKind, requires_approval};
use serde_json::json;

/// A live app session asks the user before an agent writes a post file
/// or changes the post that the program posts with.
#[test]
fn a_live_session_asks_before_a_post_file_write_or_a_post_choice() {
    assert_eq!(requires_approval("save_post_script", &json!({ "file": "a", "source": "" })), Some(GateKind::FileWrite));
    assert_eq!(requires_approval("select_post", &json!({ "post": "Haas" })), Some(GateKind::LimitEdit));
    // #10170: only a person says that a fixture is off the machine.
    let answer = requires_approval("confirm_fixtures_off", &json!({ "setup": "Setup1", "off": true }));
    assert!(answer == Some(GateKind::PersonAnswer) && !GateKind::PersonAnswer.allows_auto_approve());
    assert_eq!(requires_approval("preview_post", &json!({ "path": "/x.cps" })), Some(GateKind::FilePathAccess));
    assert_eq!(requires_approval("preview_post", &json!({ "source": "" })), None);
    assert_eq!(requires_approval("list_posts", &json!({})), None);
}

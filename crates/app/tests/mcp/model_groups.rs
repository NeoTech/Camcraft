//! #4596: MCP model groups use the same one-step app commands as the UI.
//! Provenance: our own MCP integration tests over this repository's command
//! layer.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::json;

// #6122: shared geometries, the Browser's other named section.
#[path = "shared_geometry.rs"]
mod shared_geometry;

fn with_parts(tag: &str) -> Client {
    let dir = tmp_dir(tag);
    let stl = dir.join("part.stl");
    write_box_stl(&stl);
    let path = stl.display().to_string();
    let mut client = Client::new();
    client.ok("import_model", json!({ "path": path, "name": "Left" }));
    client.ok("import_model", json!({ "path": path, "name": "Right" }));
    client.ok("import_model", json!({ "path": path, "name": "Clamp" }));
    client
}

fn job(client: &mut Client) -> serde_json::Value {
    client.ok("get_job", json!({}))
}

#[test]
fn mcp_group_commands_list_rename_move_remove_and_delete() {
    let mut client = with_parts("model-groups-basic");
    let created = client.ok(
        "create_model_group",
        json!({ "label": "Sheet parts", "members": ["Left", "Right"] }),
    );
    assert_eq!(created["key"], json!("ModelGroup1"));
    assert_eq!(created["members"], json!(["Left", "Right"]));
    let first = job(&mut client);
    assert_eq!(first["models"].as_array().expect("models").len(), 3);
    assert_eq!(first["model_groups"][0]["name"], json!("Sheet parts"));

    let renamed = client.ok(
        "rename_model_group",
        json!({ "name": "Sheet parts", "label": "Selected plates" }),
    );
    assert_eq!(renamed["key"], json!("ModelGroup1"));
    client.ok("undo", json!({}));
    assert_eq!(
        job(&mut client)["model_groups"][0]["name"],
        json!("Sheet parts")
    );

    client.ok(
        "move_model_to_group",
        json!({ "model": "Clamp", "group": "ModelGroup1" }),
    );
    assert_eq!(
        job(&mut client)["model_groups"][0]["members"],
        json!(["Left", "Right", "Clamp"])
    );
    client.ok("undo", json!({}));
    client.ok("remove_model_from_group", json!({ "model": "Right" }));
    assert_eq!(
        job(&mut client)["model_groups"][0]["members"],
        json!(["Left"])
    );
    client.ok("undo", json!({}));
    assert_eq!(
        job(&mut client)["model_groups"][0]["members"],
        json!(["Left", "Right"])
    );

    client.ok("delete_model_group", json!({ "name": "ModelGroup1" }));
    let after = job(&mut client);
    assert_eq!(after["model_groups"], json!([]));
    assert_eq!(after["models"].as_array().expect("models").len(), 3);
    client.ok("undo", json!({}));
    assert_eq!(
        job(&mut client)["model_groups"][0]["members"],
        json!(["Left", "Right"])
    );
}

#[test]
fn complete_membership_moves_between_groups_as_one_undo_step() {
    let mut client = with_parts("model-groups-members");
    client.ok(
        "create_model_group",
        json!({ "label": "First", "members": ["Left"] }),
    );
    client.ok(
        "create_model_group",
        json!({ "label": "Second", "members": ["Right", "Clamp"] }),
    );
    client.ok(
        "set_model_group_members",
        json!({ "name": "First", "members": ["Right", "Left"] }),
    );
    let moved = job(&mut client);
    assert_eq!(
        moved["model_groups"][0]["members"],
        json!(["Right", "Left"])
    );
    assert_eq!(moved["model_groups"][1]["members"], json!(["Clamp"]));
    client.ok("undo", json!({}));
    let restored = job(&mut client);
    assert_eq!(restored["model_groups"][0]["members"], json!(["Left"]));
    assert_eq!(
        restored["model_groups"][1]["members"],
        json!(["Right", "Clamp"])
    );
}

#[test]
fn invalid_member_refuses_without_changing_the_job() {
    let mut client = with_parts("model-groups-invalid");
    client.ok(
        "create_model_group",
        json!({ "label": "First", "members": ["Left"] }),
    );
    let before = job(&mut client);
    let error = client.refused(
        "set_model_group_members",
        json!({ "name": "First", "members": ["Right", "Missing"] }),
    );
    assert!(error.contains("Missing"), "{error}");
    assert_eq!(job(&mut client), before);
}

#[test]
fn align_model_group_to_z_plane_uses_one_batch_and_reports_each_solve() {
    let mut client = with_parts("model-groups-z-plane");
    client.ok(
        "move_model",
        json!({ "name": "Left", "position": [10.0, 20.0, 5.0] }),
    );
    client.ok(
        "move_model",
        json!({ "name": "Right", "position": [30.0, 40.0, -2.0] }),
    );
    client.ok("set_stock", json!({ "from_model": "Left" }));
    client.ok(
        "create_model_group",
        json!({ "label": "Sheet parts", "members": ["Left", "Right"] }),
    );
    client.ok("add_setup", json!({ "name": "Setup1" }));

    let aligned = client.ok(
        "align_model_group_to_z_plane",
        json!({ "name": "Sheet parts" }),
    );
    assert_eq!(aligned["key"], json!("ModelGroup1"));
    assert_eq!(aligned["setup"], json!("Setup1"));
    assert_eq!(aligned["members"][0]["name"], json!("Left"));
    assert_eq!(aligned["members"][0]["lower_z"], json!(5.0));
    assert_eq!(aligned["members"][0]["z_delta"], json!(-5.0));
    assert_eq!(aligned["members"][0]["following_stock"], json!(["Stock"]));
    assert_eq!(aligned["members"][0]["warnings"], json!([]));
    assert_eq!(aligned["members"][1]["lower_z"], json!(-2.0));
    assert_eq!(aligned["members"][1]["z_delta"], json!(2.0));

    let after = job(&mut client);
    let left = after["models"]
        .as_array()
        .expect("models")
        .iter()
        .find(|model| model["name"] == "Left")
        .expect("Left");
    let right = after["models"]
        .as_array()
        .expect("models")
        .iter()
        .find(|model| model["name"] == "Right")
        .expect("Right");
    assert_eq!(left["bounds"]["min"][2], json!(0.0));
    assert_eq!(right["bounds"]["min"][2], json!(0.0));

    client.ok("undo", json!({}));
    let restored = job(&mut client);
    let left = restored["models"]
        .as_array()
        .expect("models")
        .iter()
        .find(|model| model["name"] == "Left")
        .expect("Left");
    let right = restored["models"]
        .as_array()
        .expect("models")
        .iter()
        .find(|model| model["name"] == "Right")
        .expect("Right");
    assert_eq!(left["bounds"]["min"][2], json!(5.0));
    assert_eq!(right["bounds"]["min"][2], json!(-2.0));

    let again = client.ok(
        "align_model_group_to_z_plane",
        json!({ "name": "ModelGroup1", "setup": "Setup1" }),
    );
    assert_eq!(again["setup"], json!("Setup1"));
    assert_eq!(again["members"].as_array().expect("members").len(), 2);
}

#[test]
fn empty_group_alignment_refuses_atomically() {
    let mut client = with_parts("model-groups-z-empty");
    client.ok(
        "create_model_group",
        json!({ "label": "Empty", "members": [] }),
    );
    let before = job(&mut client);
    let error = client.refused("align_model_group_to_z_plane", json!({ "name": "Empty" }));
    assert!(error.contains("Empty"), "{error}");
    assert!(error.contains("no members"), "{error}");
    assert_eq!(job(&mut client), before);
}

#[test]
fn live_group_tools_appear_in_the_reference_table() {
    let tools = camcraft_app::mcp::catalog::tool_names();
    let reference = camcraft_app::mcp::catalog::reference_markdown();
    for name in [
        "create_model_group",
        "rename_model_group",
        "set_model_group_members",
        "delete_model_group",
        "move_model_to_group",
        "remove_model_from_group",
        "align_model_group_to_z_plane",
    ] {
        assert!(tools.contains(&name), "{name}");
        assert!(reference.contains(&format!("| `{name}` |")), "{name}");
    }
}

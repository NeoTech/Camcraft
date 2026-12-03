//! #4579: model groups - the undoable commands (create, rename, add,
//! remove, delete, undo, redo), the refusals made when a command is
//! created, a deleted model leaving its group, the project round trip
//! (and a document without groups, unchanged), and the MCP tools.
//! Provenance: our own document model; grouping the parts of a job is
//! general CAM practice.
//!
//! Gate map: covers app::model_group, app::commands::model_group,
//! app::commands (DeleteEntity, TagFixture), app::project
//! (model_group_dto), app::mcp::model_group_tools.

use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::commands::{
    AddModelsToGroup, AddTool, CreateModelGroup, DeleteEntity, DeleteModelGroup, History, RemoveModelsFromGroup,
    RenameModelGroup, TagFixture,
};
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::model_group::group_of;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// A document with three bare models.
fn parts() -> (World, History) {
    let world = new_world();
    for n in ["PartA", "PartB", "PartC"] {
        let _ = model::spawn(&world, n);
    }
    (world, History::default())
}

fn members(world: &World, key: &str) -> Option<Vec<String>> {
    model::find_by_name(world, key).and_then(|e| group_of(world, &e)).map(|g| g.members)
}

fn create(world: &World, h: &mut History, name: &str, list: &[&str]) {
    h.execute(world, CreateModelGroup::new(world, name, &names(list)).expect("create group"));
}

#[test]
fn a_group_is_created_filled_emptied_renamed_deleted_and_undone() {
    let (world, mut h) = parts();
    let cmd = CreateModelGroup::new(&world, "  Plate A  ", &names(&["PartA"])).expect("create");
    assert_eq!(cmd.name(), "Plate A", "the name is trimmed");
    h.execute(&world, cmd);
    assert_eq!(members(&world, "Plate A"), Some(names(&["PartA"])));
    let e = model::find_by_name(&world, "Plate A").expect("the group entity");
    assert!(!model::is_model(&world, &e), "a group is not a model");
    assert_eq!(model::model_entities(&world).len(), 3, "the model list does not show the group");

    h.execute(&world, AddModelsToGroup::new(&world, "Plate A", &names(&["PartC", "PartB"])).expect("add"));
    assert_eq!(members(&world, "Plate A"), Some(names(&["PartA", "PartC", "PartB"])));
    h.execute(&world, RemoveModelsFromGroup::new(&world, "Plate A", &names(&["PartC"])).expect("remove"));
    assert_eq!(members(&world, "Plate A"), Some(names(&["PartA", "PartB"])));
    h.execute(&world, RenameModelGroup::new(&world, "Plate A", "Plate B").expect("rename"));
    assert!(members(&world, "Plate A").is_none());
    assert_eq!(members(&world, "Plate B"), Some(names(&["PartA", "PartB"])));
    let delete = DeleteModelGroup::new(&world, "Plate B").expect("delete");
    assert_eq!(delete.members(), names(&["PartA", "PartB"]).as_slice());
    h.execute(&world, delete);
    assert!(members(&world, "Plate B").is_none());
    for p in ["PartA", "PartB", "PartC"] {
        assert!(model::find_by_name(&world, p).is_some(), "deleting a group keeps its model {p}");
    }

    // Undo each step, newest first.
    h.undo(&world);
    assert_eq!(members(&world, "Plate B"), Some(names(&["PartA", "PartB"])), "undo restores the group with its members");
    h.undo(&world);
    assert!(members(&world, "Plate B").is_none());
    assert_eq!(members(&world, "Plate A"), Some(names(&["PartA", "PartB"])));
    h.undo(&world);
    assert_eq!(members(&world, "Plate A"), Some(names(&["PartA", "PartC", "PartB"])));
    h.undo(&world);
    assert_eq!(members(&world, "Plate A"), Some(names(&["PartA"])));
    h.undo(&world);
    assert!(members(&world, "Plate A").is_none(), "undo removes the new group");

    // Redo it all.
    for _ in 0..4 {
        h.redo(&world);
    }
    assert_eq!(members(&world, "Plate B"), Some(names(&["PartA", "PartB"])));
    h.redo(&world);
    assert!(members(&world, "Plate B").is_none());
}

#[test]
fn bad_names_groups_and_models_are_refused_when_the_command_is_made() {
    let (world, mut h) = parts();
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog entry");
    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool).expect("catalog tool"));
    create(&world, &mut h, "G1", &["PartA"]);
    let refuse = |result: Result<(), String>, want: &str| {
        let err = result.expect_err(want);
        assert!(err.contains(want), "{want}: {err}");
    };
    let new = |name: &str, list: &[&str]| CreateModelGroup::new(&world, name, &names(list)).map(|_| ()).map_err(|e| e.to_string());
    let add = |key: &str, list: &[&str]| AddModelsToGroup::new(&world, key, &names(list)).map(|_| ()).map_err(|e| e.to_string());
    let remove = |key: &str, list: &[&str]| RemoveModelsFromGroup::new(&world, key, &names(list)).map(|_| ()).map_err(|e| e.to_string());
    let rename = |from: &str, to: &str| RenameModelGroup::new(&world, from, to).map(|_| ()).map_err(|e| e.to_string());

    // Names.
    refuse(new("   ", &[]), "must not be empty");
    refuse(new("a\tb", &[]), "control character");
    refuse(new(&"x".repeat(121), &[]), "at most 120");
    refuse(new("PartB", &[]), "already exists");
    refuse(new("G1", &[]), "already exists");
    assert!(new("G54", &[]).is_err(), "a work offset name is never a group name");
    refuse(rename("G1", "PartB"), "already exists");
    refuse(rename("G1", "G1"), "already has that name");
    refuse(rename("G1", ""), "must not be empty");

    // Unknown group, or an entity that is not a group.
    refuse(add("Nope", &["PartB"]), "Nope");
    refuse(remove("Nope", &["PartA"]), "Nope");
    refuse(rename("Nope", "G2"), "Nope");
    refuse(DeleteModelGroup::new(&world, "Nope").map(|_| ()).map_err(|e| e.to_string()), "Nope");
    refuse(DeleteModelGroup::new(&world, "PartA").map(|_| ()).map_err(|e| e.to_string()), "is not a model group");
    refuse(add("PartB", &["PartC"]), "is not a model group");

    // Members.
    refuse(new("G2", &["Ghost"]), "Ghost");
    refuse(new("G2", &["EM-1000-4FL"]), "is not a model");
    refuse(new("G2", &["G1"]), "is not a model");
    refuse(new("G2", &["PartB", "PartB"]), "named twice");
    refuse(new("G2", &["PartB", "PartA"]), "already in model group 'G1' - a model belongs to one group only");
    refuse(add("G1", &["PartA"]), "already in model group 'G1'");
    refuse(add("G1", &[]), "name one or more models");
    refuse(remove("G1", &[]), "name one or more models");
    refuse(remove("G1", &["PartB"]), "is not a member of model group 'G1'");
    refuse(remove("G1", &["PartA", "PartA"]), "named twice");

    // A fixture is never a member, and a member is never made a fixture.
    h.execute(&world, TagFixture::new(&world, "PartC", None).expect("tag fixture"));
    refuse(add("G1", &["PartC"]), "is a fixture");
    let tag = TagFixture::new(&world, "PartA", None).map(|_| ()).map_err(|e| e.to_string());
    refuse(tag, "is in model group 'G1'");
    assert_eq!(members(&world, "G1"), Some(names(&["PartA"])), "no refusal changed the group");
}

#[test]
fn a_deleted_model_leaves_its_group_and_undo_puts_it_back() {
    let (world, mut h) = parts();
    create(&world, &mut h, "G1", &["PartA", "PartB", "PartC"]);
    h.execute(&world, DeleteEntity::new(&world, "PartB").expect("delete model"));
    assert!(model::find_by_name(&world, "PartB").is_none());
    assert_eq!(members(&world, "G1"), Some(names(&["PartA", "PartC"])), "no dangling member");
    h.undo(&world);
    assert!(model::find_by_name(&world, "PartB").is_some());
    assert_eq!(members(&world, "G1"), Some(names(&["PartA", "PartB", "PartC"])), "back at the same place");
    h.redo(&world);
    assert_eq!(members(&world, "G1"), Some(names(&["PartA", "PartC"])));
    h.undo(&world);

    // DeleteEntity on the group itself restores it as a group.
    h.execute(&world, DeleteEntity::new(&world, "G1").expect("delete as an entity"));
    assert!(members(&world, "G1").is_none());
    h.undo(&world);
    assert_eq!(members(&world, "G1"), Some(names(&["PartA", "PartB", "PartC"])));
    let e = model::find_by_name(&world, "G1").expect("group");
    assert!(!model::is_model(&world, &e), "the restored group is still not a model");
}

fn tmp(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("camcraft-model-group-{tag}-{}.json", std::process::id()))
}

fn load_err(path: &Path, doc: &Value) -> String {
    std::fs::write(path, serde_json::to_string_pretty(doc).expect("json")).expect("rewrite");
    camcraft_app::project::load(&new_world(), path).expect_err("refused").to_string()
}

/// The entity row named `name` of a parsed project file.
fn row<'a>(doc: &'a mut Value, name: &str) -> &'a mut Value {
    doc["entities"]
        .as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|r| r["name"] == json!(name)))
        .unwrap_or_else(|| panic!("no row {name}"))
}

#[test]
fn groups_round_trip_and_documents_without_them_load_unchanged() {
    let (world, mut h) = parts();
    let path = tmp("trip");
    camcraft_app::project::save(&world, &path).expect("save");
    let plain = std::fs::read_to_string(&path).expect("written");
    assert!(!plain.contains("\"kind\": \"group\"") && !plain.contains("\"group\": "), "no groups, no key");
    // A document without groups loads with none and saves the same bytes.
    let old = new_world();
    camcraft_app::project::load(&old, &path).expect("load a document without groups");
    assert!(camcraft_app::model_group::groups(&old).is_empty());
    assert_eq!(model::model_entities(&old).len(), 3);
    camcraft_app::project::save(&old, &path).expect("save again");
    assert_eq!(std::fs::read_to_string(&path).expect("written"), plain, "byte shape unchanged");

    create(&world, &mut h, "Nest 1", &["PartB", "PartA"]);
    create(&world, &mut h, "Empty", &[]);
    camcraft_app::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("written");
    assert!(text.contains("\"kind\": \"group\""), "{text}");
    let back = new_world();
    camcraft_app::project::load(&back, &path).expect("load");
    assert_eq!(camcraft_app::model_group::groups(&back), camcraft_app::model_group::groups(&world));
    assert_eq!(members(&back, "Nest 1"), Some(names(&["PartB", "PartA"])), "group order kept");
    assert_eq!(model::model_entities(&back).len(), 3, "a group loads as a group, not a model");
    camcraft_app::project::save(&back, &path).expect("save again");
    assert_eq!(std::fs::read_to_string(&path).expect("written"), text, "save-load-save is byte-stable");

    // Hand-edited files that break the law are refused by name.
    let doc: Value = serde_json::from_str(&text).expect("json");
    let mut twice = doc.clone();
    row(&mut twice, "Empty")["group"] = json!({ "members": ["PartA"] });
    assert!(load_err(&path, &twice).contains("one group only"));
    let mut ghost = doc.clone();
    row(&mut ghost, "Empty")["group"] = json!({ "members": ["Ghost"] });
    assert!(load_err(&path, &ghost).contains("Ghost"));
    let mut nested = doc.clone();
    row(&mut nested, "Empty")["group"] = json!({ "members": ["Nest 1"] });
    assert!(load_err(&path, &nested).contains("not a model of this file"));
    let mut bare = doc.clone();
    if let Some(r) = row(&mut bare, "Nest 1").as_object_mut() {
        r.remove("group");
    }
    assert!(load_err(&path, &bare).contains("without its member list"));
    let mut stray = doc.clone();
    row(&mut stray, "PartC")["group"] = json!({});
    assert!(load_err(&path, &stray).contains("not a model group"));
    // An older reader meets a kind word it does not know and refuses it.
    let unknown = text.replace("\"kind\": \"group\"", "\"kind\": \"groupx\"");
    std::fs::write(&path, unknown).expect("rewrite");
    let err = camcraft_app::project::load(&new_world(), &path).expect_err("unknown kind");
    let _ = std::fs::remove_file(&path);
    assert!(err.to_string().contains("groupx"), "{err}");
}

/// A `2x` by `2y` by `z` box as ASCII STL, z from 0.
fn write_box_stl(path: &Path, (x, y, z): (f64, f64, f64)) {
    let v = |i: usize| -> [f64; 3] {
        [if i & 1 == 0 { -x } else { x }, if i & 2 == 0 { -y } else { y }, if i & 4 == 0 { 0.0 } else { z }]
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut s = String::from("solid box\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for i in tri {
                let p = v(i);
                s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid box\n");
    std::fs::write(path, s).expect("write stl");
}

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        let mut c = Self { server: Server::new(), next: 1 };
        c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
        c
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.server.handle(&msg).expect("a request gets a response")
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let reply = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        let is_err = result["isError"] == json!(true);
        let body = if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, body) = self.call(name, args);
        assert!(err, "{name} should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    }

    fn groups(&mut self) -> Value {
        self.ok("list_model_groups", json!({}))["groups"].clone()
    }
}

#[test]
fn the_mcp_tools_run_the_undoable_commands_and_refuse_by_name() {
    let dir = std::env::temp_dir().join(format!("camcraft-mcp-model-group-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (a, b) = (dir.join("a.stl"), dir.join("b.stl"));
    write_box_stl(&a, (5.0, 5.0, 5.0));
    write_box_stl(&b, (4.0, 4.0, 4.0));
    let mut c = Client::new();
    for p in [&a, &b] {
        c.ok("import_model", json!({ "path": p.display().to_string() }));
    }
    assert_eq!(c.groups(), json!([]));

    assert_eq!(c.ok("create_model_group", json!({ "name": "Nest", "members": ["a"] })), json!({ "name": "Nest", "members": ["a"] }));
    assert_eq!(c.ok("add_models_to_group", json!({ "name": "Nest", "models": ["b"] }))["members"], json!(["a", "b"]));
    assert_eq!(c.groups(), json!([{ "name": "Nest", "members": ["a", "b"] }]));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["models"].as_array().map(Vec::len), Some(2), "get_job lists no group as a model: {job}");
    assert_eq!(c.ok("remove_models_from_group", json!({ "name": "Nest", "models": ["a"] }))["members"], json!(["b"]));
    assert_eq!(c.ok("rename_model_group", json!({ "name": "Nest", "new_name": "Plate" }))["name"], json!("Plate"));
    c.ok("undo", json!({}));
    assert_eq!(c.groups(), json!([{ "name": "Nest", "members": ["b"] }]));
    c.ok("redo", json!({}));
    assert_eq!(c.groups(), json!([{ "name": "Plate", "members": ["b"] }]));

    // Refusals change nothing and name the reason.
    assert!(c.refused("create_model_group", json!({ "name": "G", "members": ["zzz"] })).contains("zzz"));
    assert!(c.refused("create_model_group", json!({ "name": "a" })).contains("already exists"));
    assert!(c.refused("create_model_group", json!({ "name": "G", "members": ["Plate"] })).contains("not a model"));
    assert!(c.refused("add_models_to_group", json!({ "name": "Nope", "models": ["a"] })).contains("Nope"));
    assert!(c.refused("add_models_to_group", json!({ "name": "Plate" })).contains("\"models\" is required"));
    assert!(c.refused("add_models_to_group", json!({ "name": "Plate", "models": ["b"] })).contains("already in model group 'Plate'"));
    assert!(c.refused("remove_models_from_group", json!({ "name": "Plate", "models": ["a"] })).contains("not a member"));
    assert!(c.refused("rename_model_group", json!({ "name": "Plate", "new_name": "b" })).contains("already exists"));
    assert!(c.refused("delete_model_group", json!({ "name": "a" })).contains("not a model group"));
    assert_eq!(c.groups(), json!([{ "name": "Plate", "members": ["b"] }]));

    // The project file keeps the group.
    let path = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": path.display().to_string() }));
    assert_eq!(c.ok("delete_model_group", json!({ "name": "Plate" })), json!({ "deleted": "Plate", "ungrouped": ["b"] }));
    assert_eq!(c.groups(), json!([]));
    c.ok("undo", json!({}));
    assert_eq!(c.groups(), json!([{ "name": "Plate", "members": ["b"] }]));
    c.ok("delete_model_group", json!({ "name": "Plate" }));
    c.ok("open_project", json!({ "path": path.display().to_string() }));
    assert_eq!(c.groups(), json!([{ "name": "Plate", "members": ["b"] }]), "open_project restores the saved group");
    let _ = std::fs::remove_dir_all(&dir);
}

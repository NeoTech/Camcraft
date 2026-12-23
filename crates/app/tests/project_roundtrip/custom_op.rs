//! #7712: a project file stores a Custom Op and opens it again, byte for
//! byte. A payload that this build cannot read refuses the file by kind and
//! version, before any world write.
//! Provenance: our own file format; no vendor material.
//!
//! The tests state the file as JSON text, because that is the contract.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

/// A document with a generated Face `C1`, so the file has a cached path.
fn face_file() -> Value {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "C1", "EM-0400-2FL", SrcRef::Stock, face).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    serde_json::from_str(&project::save_text(&world).expect("save")).expect("json")
}

/// The document's one operation row.
fn row(doc: &mut Value) -> &mut Value {
    let rows = doc["entities"].as_array_mut().expect("entities");
    rows.iter_mut().find(|e| e["name"] == "C1").expect("the row of C1")
}

/// The file with the payload of `C1` replaced by a Custom Op's.
fn custom_file(payload: Value) -> String {
    let mut doc = face_file();
    doc["version"] = json!(105);
    row(&mut doc)["operation"]["params"] = json!({ "custom": payload });
    doc.to_string()
}

fn payload(nodes: Value, wires: Value) -> Value {
    json!({ "version": 1, "clearance_z": { "reference": "fixed", "offset": 25.0 }, "nodes": nodes, "wires": wires })
}

/// Two wired stages. The values have a decimal with no short binary form,
/// an integer and its float twin, a text, a list and a flag.
fn graph() -> Value {
    payload(
        json!([
            { "stage": "Region", "parameters": { "leave": 0.30000000000000004, "material": 7, "plane": [0.1, 2, 3.0], "tool": "EM-0400-2FL" } },
            { "stage": "Boundary", "parameters": { "field_input": true } }
        ]),
        json!([{ "from": [0, "region"], "to": [1, "region"] }]),
    )
}

fn opened(text: &str) -> World {
    let world = new_world();
    if let Err(e) = project::open(&world, text) {
        panic!("a file with a custom op opens: {e}");
    }
    world
}

/// The refusal of `text`, with the proof that the world was not touched.
fn refusal(text: &str) -> String {
    let world = new_world();
    let before = project::save_text(&world).expect("save");
    let why = project::open(&world, text).expect_err("the file is refused").to_string();
    assert_eq!(project::save_text(&world).expect("save"), before, "a refused file writes nothing: {why}");
    why
}

#[test]
fn a_custom_op_round_trips_byte_identically() {
    let first = project::save_text(&opened(&custom_file(graph()))).expect("save");
    let second = project::save_text(&opened(&first)).expect("save again");
    assert_eq!(second, first, "save, open, save: one file text");
    let mut doc: Value = serde_json::from_str(&first).expect("json");
    assert_eq!(doc["version"], json!(105), "an older build refuses the file by its version");
    let params = &row(&mut doc)["operation"]["params"];
    assert_eq!(params, &json!({ "custom": graph() }), "every node, wire and value is kept");
    assert!(params.to_string().contains("[0.1,2,3.0]"), "an integer stays an integer: {params}");
}

/// The kind reads whatever step the file states below its own, as the
/// v104 key does; the next save stamps the step.
#[test]
fn a_custom_op_under_an_older_stamp_opens_and_saves_as_v105() {
    let mut doc: Value = serde_json::from_str(&custom_file(graph())).expect("json");
    doc["version"] = json!(project::PROJECT_VERSION);
    let saved: Value = serde_json::from_str(&project::save_text(&opened(&doc.to_string())).expect("save")).expect("json");
    assert_eq!(saved["version"], json!(105));
}

/// The gate of #7712.
#[test]
fn an_unreadable_custom_op_payload_is_refused_by_kind_and_version() {
    let at = |version: Value| {
        let mut p = graph();
        p["version"] = version;
        p
    };
    let other_shape = json!({ "version": 2, "stages": { "a": "Region" } });
    for (payload, version) in [(at(json!(0)), "0"), (at(json!(2)), "2"), (at(json!(1.5)), "1.5"), (other_shape, "2")] {
        let why = refusal(&custom_file(payload));
        let want = format!("operation 'C1': this build cannot read its Custom Op payload, version {version} (");
        assert!(why.contains(&want), "{why}");
        assert!(why.contains("this build reads version 1"), "{why}");
    }
    let mut unstated = graph();
    unstated.as_object_mut().expect("object").remove("version");
    let why = refusal(&custom_file(unstated));
    assert!(why.contains("operation 'C1': its Custom Op payload states no version"), "{why}");
}

#[test]
fn an_unknown_stage_port_or_node_is_refused_by_name() {
    let two = || json!([{ "stage": "Region" }, { "stage": "Boundary" }]);
    let wire = |from: Value, to: Value| json!([{ "from": from, "to": to }]);
    let mut extra = graph();
    extra["blend"] = json!(1);
    let cases = [
        (payload(json!([{ "stage": "Regoin" }]), json!([])), "node 0 names an unknown stage 'Regoin'"),
        (payload(json!([{ "stage": "Region", "parameters": { "leaves": 1 } }]), json!([])), "node 0 (Region) has no parameter 'leaves'"),
        (payload(two(), wire(json!([5, "region"]), json!([1, "region"]))), "wire 0 starts at a missing node 5"),
        (payload(two(), wire(json!([0, "region"]), json!([2, "region"]))), "wire 0 ends at a missing node 2"),
        (payload(two(), wire(json!([0, "area"]), json!([1, "region"]))), "wire 0: node 0 (Region) has no output 'area'"),
        (payload(two(), wire(json!([0, "region"]), json!([1, "area"]))), "wire 0: node 1 (Boundary) has no input 'area'"),
        (extra, "unknown field `blend`"),
    ];
    for (payload, want) in cases {
        let why = refusal(&custom_file(payload));
        assert!(why.contains("operation 'C1'") && why.contains(want), "{want}: {why}");
    }
}

/// The stage names are words of the file: a rename in the kernel catalogue
/// must fail here, because it makes a saved file unreadable.
#[test]
fn every_kernel_stage_name_opens() {
    let names = [
        "Recipe", "Region", "Boundary", "Distance", "Guide", "Order", "Load", "Hairpin", "Link", "Entry", "Exit",
        "Finish", "Fit",
    ];
    let nodes: Vec<Value> = names.iter().map(|stage| json!({ "stage": stage })).collect();
    opened(&custom_file(payload(json!(nodes), json!([]))));
}

#[test]
fn a_custom_op_refuses_to_generate_and_to_post() {
    let text = custom_file(graph());
    let world = opened(&text);
    let entity = model::find_by_name(&world, "C1").expect("op");
    let op = model::operation_of(&world, &entity).expect("operation");
    let stamp = operation::current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref());
    // The same file with a stamp of its own inputs, so that the path is
    // current and only the kind can refuse it.
    let mut doc: Value = serde_json::from_str(&text).expect("json");
    row(&mut doc)["operation"]["stamp"] = json!(stamp.expect("a stamp").0);
    let world = opened(&doc.to_string());
    let entity = model::find_by_name(&world, "C1").expect("op");
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok, "fixture: the path is current");
    let cached = model::toolpath_of(&world, &entity).expect("the file's cached path");
    assert!(!cached.path.moves.is_empty(), "fixture: the file holds a path");

    let Err(why) = GenerateOperation::new(&world, "C1") else { panic!("no path is made from a graph") };
    assert!(why.to_string().contains("this build stores a custom op but cannot generate it yet"), "{why}");

    posting::post_set(&world, &PostRef::Named("Haas".into()));
    let why = posting::post_setup_unwritten(&world).expect_err("the cached path never posts");
    assert!(why.contains("C1: a Custom Op operation cannot run on its setup's"), "{why}");
}

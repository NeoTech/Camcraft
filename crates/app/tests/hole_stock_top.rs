//! #10320: a hole pattern with no typed top starts its holes on the stock
//! top, and they follow that top when the stock changes, in the same undo
//! step. A typed top, a hole edited by hand and an older file stay.
//! Provenance: our own fixtures over our own hole and stock commands.
//!
//! Gate map (#10320): covers app::hole_stock_top, app::hole_pattern_op,
//! app::mcp::hole_pattern_tools, app::commands::set_stock (SetStock) and
//! app::project (stock_top_depth).

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

struct Client(Server);

impl Client {
    fn new() -> Self {
        let mut s = Server::new();
        let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
        s.handle(&init).expect("initialize");
        Self(s)
    }

    fn stocked(dz: f64) -> Self {
        let mut c = Self::new();
        c.stock(dz);
        c.ok("add_tool", json!({ "catalog": "DR-0600" }));
        c
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = self.0.handle(&msg).expect("a response");
        let result = &reply["result"];
        assert!(result["isError"] != json!(true), "{name} refused: {}", result["content"][0]["text"]);
        result["structuredContent"].clone()
    }

    fn stock(&mut self, dz: f64) {
        self.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 80.0, "dz": dz } }));
    }

    /// Two holes, 6 deep, named `name`; `more` overrides the call.
    fn pattern(&mut self, name: &str, more: Value) {
        let mut args = json!({ "kind": "Drill", "tool": "DR-0600", "name": name, "diameter": 6.0, "depth": 6.0,
            "pattern": { "points": [[20.0, 20.0], [50.0, 40.0]] } });
        args.as_object_mut().expect("object").extend(more.as_object().expect("object").clone());
        self.ok("add_hole_pattern", args);
    }

    fn op(&mut self, name: &str) -> Value {
        let job = self.ok("get_job", json!({}));
        let ops = job["operations"].as_array().expect("operations");
        ops.iter().find(|o| o["name"] == json!(name)).unwrap_or_else(|| panic!("no operation {name}: {job}")).clone()
    }

    /// (entry_z, floor_z) of each hole of `name`.
    fn holes(&mut self, name: &str) -> Vec<(f64, f64)> {
        let op = self.op(name);
        let params = op["params"].as_object().expect("params").values().next().expect("a kind");
        let holes = params["holes"].as_array().unwrap_or_else(|| panic!("holes: {op}"));
        holes.iter().map(|h| (h["entry_z"].as_f64().expect("entry"), h["floor_z"].as_f64().expect("floor"))).collect()
    }

    fn save_and_open(&mut self, tag: &str, edit: impl Fn(String) -> String) -> Self {
        let file = std::env::temp_dir().join(format!("camcraft-10320-{tag}-{}.camproj", std::process::id()));
        let path = file.display().to_string();
        self.ok("save_project", json!({ "path": path }));
        let text = std::fs::read_to_string(&file).expect("saved");
        std::fs::write(&file, edit(text)).expect("written");
        let mut back = Self::new();
        back.ok("open_project", json!({ "path": path }));
        let _ = std::fs::remove_file(&file);
        back
    }
}

const ON_20: [(f64, f64); 2] = [(20.0, 14.0); 2];
const ON_25: [(f64, f64); 2] = [(25.0, 19.0); 2];

#[test]
fn holes_and_the_spot_drill_follow_the_stock_top_in_one_undo_step() {
    let mut c = Client::stocked(20.0);
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.pattern("h", json!({ "spot": { "tool": "DR-0400", "depth": 1.5 } }));
    let before = c.op("h spot")["params"]["drill"]["bottom_z"].clone();
    assert_eq!(before, json!({ "reference": "fixed", "offset": 18.5 }));
    c.ok("generate", json!({}));

    c.stock(25.0);
    assert_eq!(c.holes("h"), ON_25);
    assert_eq!(c.holes("h spot"), [(25.0, 23.5); 2]);
    assert_eq!(c.op("h spot")["params"]["drill"]["bottom_z"], json!({ "reference": "fixed", "offset": 23.5 }));
    assert_eq!(c.op("h")["status"], json!("stale"), "the old path does not post");

    c.ok("undo", json!({}));
    assert_eq!(c.holes("h"), ON_20, "one undo returns stock and holes");
    assert_eq!(c.holes("h spot"), [(20.0, 18.5); 2]);
    assert_eq!(c.op("h spot")["params"]["drill"]["bottom_z"], before);
    assert_eq!(c.op("h")["status"], json!("ok"));
    c.ok("redo", json!({}));
    assert_eq!(c.holes("h"), ON_25, "and one redo moves them again");

    c.stock(18.0);
    assert_eq!(c.holes("h"), [(18.0, 12.0); 2], "a thinner board too");
    assert_eq!(c.holes("h spot"), [(18.0, 16.5); 2]);
}

#[test]
fn a_bore_and_a_thread_follow_too() {
    let mut c = Client::stocked(20.0);
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_tool", json!({ "catalog": "TM-0600-P125" }));
    c.pattern("b", json!({ "kind": "Bore", "tool": "EM-0600-4FL", "diameter": 12.0 }));
    c.pattern("t", json!({ "kind": "Thread", "tool": "TM-0600-P125", "diameter": 8.0, "params": { "pitch": 1.25 } }));
    c.stock(25.0);
    assert_eq!(c.holes("b"), ON_25);
    assert_eq!(c.holes("t"), ON_25);
}

#[test]
fn a_typed_top_stays_even_when_it_is_the_stock_top() {
    let mut c = Client::stocked(20.0);
    c.pattern("h", json!({ "top": 20.0 }));
    c.stock(25.0);
    assert_eq!(c.holes("h"), ON_20);
}

#[test]
fn a_hole_edited_by_hand_stays() {
    let mut c = Client::stocked(20.0);
    c.pattern("h", json!({ "pattern": { "points": [[20.0, 20.0], [50.0, 40.0], [70.0, 40.0]] } }));
    let mut holes = c.op("h")["params"]["drill"]["holes"].clone();
    holes[0]["floor_z"] = json!(10.0);
    holes[1]["entry_z"] = json!(19.0);
    holes[1]["floor_z"] = json!(13.0);
    c.ok("edit_operation", json!({ "name": "h", "params": { "holes": holes } }));
    c.stock(25.0);
    assert_eq!(c.holes("h"), [(20.0, 10.0), (19.0, 13.0), (25.0, 19.0)]);
}

/// A typed bottom of a drill stays. A spot drill whose holes were all moved
/// by hand keeps its bottom.
#[test]
fn a_typed_bottom_and_the_bottom_of_an_edited_spot_drill_stay() {
    let mut c = Client::stocked(20.0);
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    let typed = json!({ "reference": "fixed", "offset": 14.0 });
    c.pattern("h", json!({ "params": { "bottom_z": typed }, "spot": { "tool": "DR-0400", "depth": 6.0 } }));
    let mut holes = c.op("h spot")["params"]["drill"]["holes"].clone();
    for hole in holes.as_array_mut().expect("holes") {
        hole["floor_z"] = json!(17.0);
    }
    c.ok("edit_operation", json!({ "name": "h spot", "params": { "holes": holes } }));
    c.stock(25.0);
    assert_eq!(c.holes("h"), ON_25);
    assert_eq!(c.op("h")["params"]["drill"]["bottom_z"], typed);
    assert_eq!(c.holes("h spot"), [(20.0, 17.0); 2]);
    assert_eq!(c.op("h spot")["params"]["drill"]["bottom_z"], typed);
}

#[test]
fn a_saved_project_keeps_the_link_and_an_older_file_stays_as_it_is() {
    let mut c = Client::stocked(20.0);
    c.pattern("h", json!({}));
    let mut same = c.save_and_open("new", |text| {
        assert!(text.contains("stock_top_depth"), "the file holds the key");
        text
    });
    same.stock(25.0);
    assert_eq!(same.holes("h"), ON_25);

    let mut older = c.save_and_open("old", |text| text.replace("stock_top_depth", "unknown_to_this_file"));
    older.stock(25.0);
    assert_eq!(older.holes("h"), ON_20);
}

#[test]
fn a_change_that_keeps_the_top_moves_nothing() {
    let mut c = Client::stocked(20.0);
    c.pattern("h", json!({}));
    c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 80.0, "dz": 20.0 } }));
    assert_eq!(c.holes("h"), ON_20);
    c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 80.0, "dz": 20.0 }, "origin": [50.0, 40.0, 3.0] }));
    let moved = c.holes("h");
    assert_eq!(moved[0].0 - moved[0].1, 6.0, "a stock moved up takes the holes along: {moved:?}");
    assert!(moved[0].0 > 20.0, "{moved:?}");
}

/// Each setup keeps its own stock: a change of one block moves the holes of
/// its setup only. A setup that takes stock over is not linked.
#[test]
fn only_the_holes_of_the_changed_block_move() {
    let mut c = Client::stocked(20.0);
    c.ok("add_setup", json!({ "name": "A" }));
    c.stock(20.0);
    c.pattern("a", json!({}));
    c.ok("generate", json!({}));
    c.ok("add_setup", json!({ "name": "B" }));
    c.ok("set_setup_stock_source", json!({ "setup": "B", "source": "own" }));
    c.stock(20.0);
    c.pattern("b", json!({}));
    c.stock(25.0);
    assert_eq!(c.holes("a"), ON_20);
    assert_eq!(c.holes("b"), ON_25);

    c.ok("set_setup_stock_source", json!({ "setup": "B", "source": "from_previous" }));
    c.pattern("carried", json!({}));
    let carried = c.holes("carried");
    c.stock(30.0);
    assert_eq!(c.holes("carried"), carried, "holes on a carried stock stay");
    assert_eq!(c.holes("b"), ON_25, "the block of B is not what B reads now");

    // Back on its own block: the holes made on the carried stock were never linked.
    c.ok("set_setup_stock_source", json!({ "setup": "B", "source": "own" }));
    c.stock(carried[0].0);
    c.stock(40.0);
    assert_eq!(c.holes("carried"), carried);
}

#[test]
fn face_to_size_keeps_the_holes_at_their_program_z() {
    let mut c = Client::stocked(20.0);
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.pattern("h", json!({}));
    c.ok("face_to_size", json!({ "tool": "EM-0600-4FL", "stock": { "dx": 100.0, "dy": 80.0, "dz": 25.0 },
        "top_z": 25.0, "final_z": 20.0, "stepdown": 1.0, "stepover": 4.0 }));
    assert_eq!(c.holes("h"), ON_20);
}

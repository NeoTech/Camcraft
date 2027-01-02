//! Issue #9241, #9276: a ring arc that goes back to the lines of its
//! vertices changes no other thing of the job. Steps that come after the
//! ring fit read the finished path, and two of them could tell a line from
//! an arc: the start point law of the 2D Offset (it looked for the arc of
//! an Arc entry on the path, until #3325) and the step that plans the levels again from
//! the stock in a box round the path. Our own check of the change found
//! both jobs. Here they give what `main` gives, through the MCP doors:
//! import, setup, stock, WCS, tool, operation, picks, generate, verify,
//! post.
//!
//! Gate map (#9241): covers app::operation (generate's Offset arm,
//! generate/run_job, top_stock/level_stock), app::mcp (job),
//! motion::machining2d (arc_side, ring_arc_main, ring_arc_twin,
//! offset_picks).
//! Provenance: our own fixtures; no vendor material consulted.

mod common;
mod pocket_support;

use pocket_support::{block_with_pocket, write_stl};
use serde_json::{json, Value};

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::geometry::Mesh;
use camcraft_app::mcp::Server;
use camcraft_app::{model, project, world::new_world};

/// A pocket 8.7 mm long and 4.56 mm wide with one round end.
const ROUND_END: [(f64, f64); 10] = [
    (-4.0, -2.28), (4.0, -2.28), (4.344, -1.679), (4.579, -1.028), (4.698, -0.346),
    (4.698, 0.346), (4.579, 1.028), (4.344, 1.679), (4.0, 2.28), (-4.0, 2.28),
];

/// Half of the upper side of a pocket between two flat hollow walls.
const LENS: [(f64, f64); 8] = [
    (10.311473, 0.0), (9.08004, 0.48653), (7.825758, 0.910693), (6.551783, 1.271423),
    (5.261321, 1.567812), (3.957619, 1.799113), (2.643959, 1.964746), (1.323645, 2.064292),
];

/// The whole of [`LENS`], counter-clockwise.
fn lens() -> Vec<(f64, f64)> {
    let mut upper: Vec<(f64, f64)> = LENS.to_vec();
    upper.push((0.0, 2.097502));
    upper.extend(LENS[1..].iter().rev().map(|&(x, y)| (-x, y)));
    let lower: Vec<(f64, f64)> = upper.iter().map(|&(x, y)| (-x, -y)).collect();
    upper.extend(lower);
    upper
}

/// What a job gave: the refusal of the generation, the findings that hold
/// the post, whether it posted, and the moves.
struct Made {
    refused: Option<String>,
    held: Vec<String>,
    posted: bool,
    moves: Vec<Move>,
    notes: Vec<String>,
}

/// A 2D Offset with `params` on the pocket floor at Z 3 of `part` (its top
/// is at Z 5), in a stock wider by `sides`, after a Face with `ahead`.
fn job(tag: &str, part: &Mesh, diameter: f64, sides: [f64; 6], ahead: Option<Value>, params: Value) -> Made {
    let dir = std::env::temp_dir().join(format!("camcraft-9276-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (stl, saved, out) = (dir.join("part.stl"), dir.join("job.camproj"), dir.join("out.nc"));
    write_stl(part, &stl);
    let mut s = Server::new();
    let _ = s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} }));
    let mut id = 0;
    let mut call = |name: &str, args: Value| -> Result<Value, String> {
        id += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = s.handle(&line).expect("a reply");
        let res = &reply["result"];
        if res["isError"] == json!(true) { Err(res["content"][0]["text"].to_string()) } else { Ok(res["structuredContent"].clone()) }
    };
    let mch = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/grbl-3axis.mch");
    let mut steps = vec![
        ("load_machine", json!({ "path": mch.display().to_string() })),
        ("import_model", json!({ "name": "part", "path": stl.display().to_string() })),
        ("add_setup", json!({ "name": "Top" })),
        ("fit_stock", json!({ "sides": sides })),
        ("set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } })),
        ("add_tool", json!({ "name": "t", "definition": {
            "kind": "end_mill", "diameter": diameter, "corner_r": 0.0, "flutes": 2,
            "flute_len": 22.0, "shank_d": diameter, "shank_len": 40.0, "rpm": 12000.0,
            "feed": 1000.0, "material_group": "wood", "tool_material": "carbide",
            "holder_d": 20.0, "holder_len": 25.0
        } })),
    ];
    if let Some(face) = ahead {
        steps.push(("add_operation", json!({ "kind": "face", "tool": "t", "source": "part", "name": "A", "params": face })));
        steps.push(("generate", json!({ "name": "A" })));
    }
    steps.push(("add_operation", json!({ "kind": "offset2_d", "tool": "t", "source": "part", "name": "R", "params": params })));
    for (name, args) in steps {
        call(name, args).unwrap_or_else(|e| panic!("{tag}: {name}: {e}"));
    }
    let faces = call("list_features", json!({ "model": "part", "kinds": ["faces"], "limit": 3000 })).expect("the faces");
    let floor: Vec<Value> = faces["faces"].as_array().expect("faces").iter()
        .filter(|f| f["facing"] == json!("up") && f["bounds"]["min"][2].as_f64().is_some_and(|z| (z - 3.0).abs() < 1e-4))
        .map(|f| json!({ "model": "part", "id": f["id"] })).collect();
    assert_eq!(floor.len(), 1, "{tag}: the pocket floor");
    call("set_operation_geometry", json!({ "operation": "R", "picks": floor })).expect("the floor picked");
    let mut made = Made { refused: call("generate", json!({ "name": "R" })).err(), held: Vec::new(), posted: false, moves: Vec::new(), notes: Vec::new() };
    if made.refused.is_none() {
        let found = call("verify", json!({})).expect("verify");
        made.held = found["findings"].as_array().expect("its findings").iter()
            .filter(|f| f["blocks_post"] == json!(true)).map(|f| f["message"].to_string()).collect();
        made.posted = call("post", json!({ "output": out.display().to_string(), "post": "Grbl 1.1" })).is_ok() && out.exists();
        call("save_project", json!({ "path": saved.display().to_string() })).expect("saved");
        let world = new_world();
        project::load(&world, &saved).expect("load the saved job");
        let op = model::find_by_name(&world, "R").expect("the operation");
        let path = model::toolpath_of(&world, &op).expect("its path").path;
        (made.moves, made.notes) = (path.moves.to_vec(), path.notes.to_vec());
    }
    let _ = std::fs::remove_dir_all(&dir);
    made
}

fn arcs(moves: &[Move]) -> usize {
    moves.iter().filter(|m| m.arc.is_some()).count()
}

// The reader of the start point took the first arc of the ring for the arc of
// an Arc entry. With lines in its place it gave another answer than on `main`.
// Since #3325 it reads the record of the entry, and `main` refuses the first of
// these start points too. Each answer here is the one of `main` (120290aa79).
#[test]
fn a_start_point_gets_the_answer_of_main() {
    let part = block_with_pocket(9.0, 6.5, &ROUND_END, 3.0, 5.0);
    let at = |tag: &str, x: f64, y: f64| job(tag, &part, 1.0, [5.0, 5.0, 5.0, 5.0, 0.0, 1.0], None, json!({
        "stepdown": 2.0, "stock_to_leave": 0.005, "stepover": 0.4, "climb": true, "plunge_feed": 300.0,
        "entry": "helix", "pass_start": "outside", "blend_turns": false,
        "top_z": { "reference": "bottom_of_selection", "offset": 2.0 },
        "bottom_z": { "reference": "bottom_of_selection", "offset": 0.0 },
        "picks": { "start": [[x, y]] }
    }));
    let far = at("far", 3.844, -1.179).refused.expect("a start point far from the entry");
    assert!(far.contains("5.435 mm from it, farther than the 1.500 mm"), "{far}");
    for (x, y, moves) in [(4.1, 0.0, 132), (3.9, 1.0, 136), (-1.594, 0.592, 140), (-3.4, -1.7, 144)] {
        let made = at("start", x, y);
        assert_eq!(made.refused, None, "({x}, {y})");
        assert!(made.held.is_empty() && made.posted, "({x}, {y}): {:?}", made.held);
        assert_eq!((made.moves.len(), arcs(&made.moves)), (moves, 32), "({x}, {y}): the moves and the arcs of main");
    }
}

// A Face cuts the top of the part, a raw rim stands round it. On `main`
// the full circles of the two flat ring arcs reach over the rim, so the
// Offset keeps the level at its Top (Z 5). The lines in the place of the
// arcs do not reach it, and that level was left out. The levels are those
// of `main` now, and the arcs still go back to lines.
#[test]
fn the_levels_are_read_from_the_path_of_main() {
    let part = block_with_pocket(14.311473, 6.097502, &lens(), 3.0, 5.0);
    let face = json!({ "stepdown": 8.0, "stepover": 0.9 });
    let made = job("levels", &part, 3.0, [26.4, 26.4, 26.4, 26.4, 0.0, 4.0], Some(face), json!({
        "stepdown": 1.1, "stock_to_leave": 0.0, "stepover": 1.44, "climb": false, "plunge_feed": 300.0,
        "entry": "plunge", "pass_start": "auto", "blend_turns": true, "blend_radius": 0.317,
        "top_z": { "reference": "bottom_of_selection", "offset": 2.0 },
        "bottom_z": { "reference": "bottom_of_selection", "offset": 0.0 }
    }));
    assert_eq!(made.refused, None);
    assert!(made.held.is_empty() && made.posted, "{:?}", made.held);
    let levels: Vec<f64> = made.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| (m.to.z * 1e3).round() / 1e3).collect();
    assert_eq!(levels, [5.0, 3.9, 3.0], "the levels of main");
    // Read in the smaller box of the lines at first, the top would be too
    // low for the second plan, and the note of a plan that is given up
    // would say so.
    assert!(!made.notes.iter().any(|n| n.starts_with("Stock at start")), "{:?}", made.notes);
    // On main each level has the two flat arcs, in three moves, and the
    // two arcs at the ends.
    assert_eq!(arcs(&made.moves), 3 * 2, "the flat arcs are lines on each level");
}

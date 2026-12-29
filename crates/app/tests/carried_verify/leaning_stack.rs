//! A block turned 45 degrees in its second setup, on the stock the first one
//! leaves: a 5-axis pass leans square to its faces, clear of the turned stock.
//! Provenance: a made-up block, driven through our own tool surface.

use camcraft_app::geometry::{Point3, cube};
use camcraft_app::mcp::Server;
use serde_json::{Value, json};

struct Client(Server);

impl Client {
    fn ok(&mut self, name: &str, args: Value) -> Value {
        let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
        let r = self.0.handle(&ask).expect("response")["result"].clone();
        assert_ne!(r["isError"], json!(true), "{name}: {r}");
        r["structuredContent"].clone()
    }
}

/// The shank and holder findings of a 5-Axis Parallel on a 40 x 20 x 15 block,
/// with a `wall` across its end that stands that many mm over it, 1 mm of
/// stock round it all, and `stickout` mm from the ball's tip to a holder 32
/// across.
fn findings(tag: &str, wall: f64, stickout: f64) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("camcraft-leaning-stack-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut stl = String::from("solid part\n");
    let block = cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 15.0));
    let end = cube(Point3::new(20.0, -10.0, 0.0), Point3::new(30.0, 10.0, 15.0 + wall));
    let end = end.facets.iter().filter(|_| wall > 0.0);
    for t in block.facets.iter().chain(end) {
        let [a, b, c] = [t.a, t.b, t.c].map(|p| format!("vertex {} {} {}\n", p.x, p.y, p.z));
        stl.push_str(&format!("facet normal 0 0 0\nouter loop\n{a}{b}{c}endloop\nendfacet\n"));
    }
    stl.push_str("endsolid part\n");
    std::fs::write(dir.join("block.stl"), stl).expect("STL");
    let mut c = Client(Server::new());
    c.0.handle(&json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}));
    c.ok("import_model", json!({"path": dir.join("block.stl"), "name": "block"}));
    c.ok("add_setup", json!({"name": "Flat"}));
    c.ok("set_stock", json!({"box": {"dx": if wall > 0.0 { 52.0 } else { 42.0 }, "dy": 22.0, "dz": 16.0 + wall}, "origin": [0.0, 0.0, 0.0]}));
    c.ok("add_tool", json!({"name": "ball", "holder": "none", "definition": {
        "kind": "ball_nose", "diameter": 10.0, "corner_r": 5.0, "flutes": 2, "flute_len": 15.0,
        "shank_d": 10.0, "shank_len": stickout - 15.0, "holder_d": 32.0, "holder_len": 40.0,
        "nose_radius": 0.0, "pitch": 0.0, "tip_angle": 0.0, "width": 0.0, "rpm": 10000.0, "feed": 1000.0,
        "material_group": "aluminum", "tool_material": "carbide"}}));
    c.ok("add_setup", json!({"name": "Turned", "datum_from": "Flat"}));
    c.ok("turn_part", json!({"setup": "Turned", "deg": [45.0, 0.0, 0.0]}));
    c.ok("add_operation", json!({"kind": "parallel5d", "name": "Lean", "tool": "ball", "source": "block",
        "params": {"tolerance": 0.05, "stepover": 8.0, "feed": 1000.0, "plunge_feed": 500.0}}));
    c.ok("generate", json!({"name": "Lean"}));
    let v = c.ok("verify", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
    let said = v["findings"].as_array().expect("findings").iter().filter_map(|f| f["message"].as_str());
    said.filter(|m| m.starts_with("shank/holder at move")).map(str::to_owned).collect()
}

/// The setup's own copy of the stock is the upright box round the turned
/// block, and its corners are air. On main 1,104 such findings stood here.
#[test]
fn a_leaning_shank_clear_of_the_turned_stock_is_no_hit() {
    let said = findings("clear", 0.0, 60.0);
    assert!(said.is_empty(), "{} findings: {:?}", said.len(), said.first());
}

/// Beside a wall taller than the stickout, the holder does go through it.
#[test]
fn a_leaning_holder_in_the_turned_stock_stays_a_hit() {
    assert!(!findings("wall", 20.0, 16.0).is_empty());
}

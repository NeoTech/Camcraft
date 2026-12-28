//! #8922: a 3D Finish over a slope that is meshed as two facets. The hop
//! planner lowered each stepover hop over the stock, and Verify read the part
//! under the hop by the highest vertex of each facet near it. So the slope's
//! far corner held each hop as `rapid_in_stock`, and the post was blocked. The
//! same slope as 60 strips posted. The planner now rides over the bound that
//! Verify reads.
//!
//! Gate map: covers app::operation (finish_links, generate), app::mcp's
//! generate / verify / post, through sim::verify (prior_traverse).
//!
//! Provenance: the issue's own reproducer (#8922), a wedge made in code.

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = reply["result"].clone();
        (result["isError"] == json!(true), result)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, result) = self.call(name, args);
        assert!(!err, "{name} refused: {result}");
        result["structuredContent"].clone()
    }
}

type P = [f64; 3];

/// A closed 60 x 30 mm wedge. Its top rises from 2 to 15 mm along X, and
/// each long face is cut into `strips` strips along X.
fn wedge_stl(strips: usize) -> String {
    let at = |i: usize| i as f64 / strips as f64;
    let mut s = String::from("solid wedge\n");
    let mut quad = |a: P, b: P, c: P, d: P| {
        for tri in [[a, b, c], [a, c, d]] {
            s.push_str("facet normal 0 0 0\nouter loop\n");
            for v in tri {
                s.push_str(&format!("vertex {:.6} {:.6} {:.6}\n", v[0], v[1], v[2]));
            }
            s.push_str("endloop\nendfacet\n");
        }
    };
    for i in 0..strips {
        let (x0, x1) = (-30.0 + 60.0 * at(i), -30.0 + 60.0 * at(i + 1));
        let (z0, z1) = (2.0 + 13.0 * at(i), 2.0 + 13.0 * at(i + 1));
        let (a, b, c, d) = (
            [x0, -15.0, 0.0],
            [x1, -15.0, 0.0],
            [x1, 15.0, 0.0],
            [x0, 15.0, 0.0],
        );
        let (e, f, g, h) = (
            [x0, -15.0, z0],
            [x1, -15.0, z1],
            [x1, 15.0, z1],
            [x0, 15.0, z0],
        );
        quad(a, d, c, b);
        quad(e, f, g, h);
        quad(a, b, f, e);
        quad(c, d, h, g);
        if i == 0 {
            quad(d, a, e, h);
        }
        if i + 1 == strips {
            quad(b, c, g, f);
        }
    }
    s.push_str("endsolid wedge\n");
    s
}

/// The lowest and the highest Z of the hops in the 3D Finish part of `nc`:
/// each G0 after its first cut that moves in X or Y. The post writes X, Y
/// and Z on each of these lines.
fn hop_heights(nc: &str) -> (f64, f64) {
    let finish = nc.split_once("(OPERATION: Fin").expect("the finish").1;
    let (mut at, mut cuts, mut out) = (
        (f64::NAN, f64::NAN),
        false,
        (f64::INFINITY, f64::NEG_INFINITY),
    );
    for line in finish.lines() {
        let word = |c: char| {
            line.split_whitespace()
                .find_map(|w| w.strip_prefix(c))
                .and_then(|v| v.parse::<f64>().ok())
        };
        let (Some(x), Some(y), Some(z)) = (word('X'), word('Y'), word('Z')) else {
            continue;
        };
        if line.starts_with("G0 ") && cuts && (x, y) != at {
            out = (z.min(out.0), z.max(out.1));
        }
        cuts |= line.starts_with("G1 ");
        at = (x, y);
    }
    out
}

/// The issue's job over the wedge of `strips`: a 3D Pocket, then a Parallel
/// 3D Finish. Returns the moves that Verify holds as `rapid_in_stock`, and
/// the [`hop_heights`] of the posted program or the refusal of the post.
fn job(strips: usize) -> (Vec<Value>, Result<(f64, f64), String>) {
    let dir = std::env::temp_dir().join(format!("camcraft-8922-{}-{strips}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let model = dir.join("wedge.stl");
    std::fs::write(&model, wedge_stl(strips)).expect("write the fixture");
    let mut c = Client {
        server: Server::new(),
        next: 1,
    };
    c.ok(
        "import_model",
        json!({ "path": model.to_string_lossy(), "name": "wedge" }),
    );
    c.ok(
        "set_stock",
        json!({ "box": { "dx": 60, "dy": 30, "dz": 15 } }),
    );
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok(
        "add_tool",
        json!({ "name": "ball6", "definition": { "kind": "ball_nose", "diameter": 6, "corner_r": 3, "flutes": 2,
            "flute_len": 20, "shank_d": 6, "shank_len": 15, "rpm": 10000, "feed": 1500,
            "material_group": "wood", "tool_material": "carbide", "holder_d": 20, "holder_len": 25 } }),
    );
    c.ok(
        "add_operation",
        json!({ "kind": "3D Pocket", "name": "Rough", "tool": "EM-0600-4FL", "source": "wedge",
            "params": { "stepdown": 2, "stepover": 3, "stock_to_leave": 0.3, "bottom_z": 1.5 } }),
    );
    c.ok(
        "add_operation",
        json!({ "kind": "3D Finish", "name": "Fin", "tool": "ball6", "source": "wedge",
            "params": { "pattern": "parallel", "stepover": 1, "direction_angle": 0, "climb": true } }),
    );
    c.ok("generate", json!({}));
    let v = c.ok("verify", json!({}));
    assert!(v["gate"]["skipped"].is_null(), "the program check ran: {v}");
    let findings = v["findings"].as_array().expect("findings");
    let held = findings
        .iter()
        .filter(|f| f["kind"] == json!("rapid_in_stock"))
        .map(|f| f["move"].clone())
        .collect();
    let nc = dir.join("out.nc");
    let (refused, reply) = c.call(
        "post",
        json!({ "post": "Grbl 1.1", "output": nc.to_string_lossy() }),
    );
    let posted = if refused {
        Err(reply.to_string())
    } else {
        Ok(hop_heights(
            &std::fs::read_to_string(&nc).expect("the program"),
        ))
    };
    let _ = std::fs::remove_dir_all(&dir);
    (held, posted)
}

/// Red before #8922: 14 hops at Z6 held, and the post blocked. Each hop now
/// rides 1 mm over the slope's far corner (Z15), not at the clearance plane
/// (Z40).
#[test]
fn a_finish_over_a_two_facet_slope_holds_no_hop_of_its_own_and_posts() {
    let (held, posted) = job(1);
    assert!(
        held.is_empty(),
        "{} of the finish's own hops are held: {held:?}",
        held.len()
    );
    assert_eq!(posted, Ok((16.0, 16.0)));
}

/// The control: the same slope as 60 strips posted before too, and its hops
/// at the low end of the slope stay low.
#[test]
fn a_finish_over_the_same_slope_as_strips_posts() {
    let (held, posted) = job(60);
    assert!(held.is_empty(), "hops held: {held:?}");
    assert_eq!(posted, Ok((6.0, 16.0)));
}

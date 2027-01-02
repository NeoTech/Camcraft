//! #10348: Detect holes with a diameter filter on a counterbored plate. The
//! filter of a Bore reads the counterbore too, and a filter that leaves no
//! hole names the diameters of the model.
//!
//! Gate map: covers app::operation::hole_filter, app::operation::material_holes
//! (detect_holes) and app::operation::bore_rings, through the MCP tool.
//!
//! Provenance: the made-up plate of the issue (60 x 40 x 20 mm, two Ø6.5
//! holes with Ø11 counterbores 6 mm deep); no vendor material consulted.

use super::{fixture_dir, holes, Client, N, P};
use serde_json::{json, Value};

/// The walls of one hole from the top down: `(radius, z_high, z_low)`.
type Steps = [(f64, f64, f64)];

const TOP: f64 = 20.0;
const FROM_TOP: [(f64, f64, f64); 2] = [(5.5, TOP, 14.0), (3.25, 14.0, 0.0)];
const FROM_BELOW: [(f64, f64, f64); 2] = [(3.25, TOP, 6.0), (5.5, 6.0, 0.0)];

/// A closed plate of two 30 x 40 mm cells along X with one stepped hole at
/// the centre of each. The circle vertices lie on the nominal radius.
fn plate(steps: &Steps) -> Vec<[P; 3]> {
    let mut tris: Vec<[P; 3]> = Vec::new();
    let mut quad = |q: [P; 4], want: P| {
        for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            let u: P = std::array::from_fn(|k| t[1][k] - t[0][k]);
            let v: P = std::array::from_fn(|k| t[2][k] - t[0][k]);
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let dot = n[0] * want[0] + n[1] * want[1] + n[2] * want[2];
            tris.push(if dot >= 0.0 { t } else { [t[0], t[2], t[1]] });
        }
    };
    let (up, down) = ([0.0, 0.0, 1.0], [0.0, 0.0, -1.0]);
    for cx in [-15.0, 15.0] {
        let dir = |i: usize| {
            let a = std::f64::consts::TAU * (i % N) as f64 / N as f64;
            (a.cos(), a.sin())
        };
        let ring = |r: f64, i: usize, z: f64| [cx + r * dir(i).0, r * dir(i).1, z];
        let edge = |i: usize, z: f64| {
            let (x, y) = dir(i);
            let s = x.abs().max(y.abs());
            [cx + 15.0 * x / s, 20.0 * y / s, z]
        };
        let (first, last) = (steps[0].0, steps[steps.len() - 1].0);
        for i in 0..N {
            let j = i + 1;
            quad([ring(first, i, TOP), ring(first, j, TOP), edge(j, TOP), edge(i, TOP)], up);
            quad([ring(last, i, 0.0), ring(last, j, 0.0), edge(j, 0.0), edge(i, 0.0)], down);
            let (a, b) = (dir(i), dir(j));
            for &(r, hi, lo) in steps {
                quad([ring(r, i, hi), ring(r, j, hi), ring(r, j, lo), ring(r, i, lo)], [-a.0 - b.0, -a.1 - b.1, 0.0]);
            }
            for w in steps.windows(2) {
                let (r0, r1, z) = (w[0].0, w[1].0, w[1].1);
                quad([ring(r0, i, z), ring(r0, j, z), ring(r1, j, z), ring(r1, i, z)], if r1 < r0 { up } else { down });
            }
            // The outer wall, except the face between the two cells (x = 0).
            let (a, b) = (edge(i, TOP), edge(j, TOP));
            if a[0].abs() > 1e-9 || b[0].abs() > 1e-9 {
                quad([a, b, edge(j, 0.0), edge(i, 0.0)], [(a[0] + b[0]) * 0.5 - cx, (a[1] + b[1]) * 0.5, 0.0]);
            }
        }
    }
    tris
}

/// The plate imported, with the Bore operation "B" of the issue.
fn setup(tag: &str, steps: &Steps) -> Client {
    let dir = fixture_dir(tag);
    let path = dir.join("plate.stl");
    let mut s = String::from("solid plate\n");
    for t in plate(steps) {
        s.push_str("facet normal 0 0 0\nouter loop\n");
        for p in t {
            s.push_str(&format!("vertex {} {} {}\n", p[0], p[1], p[2]));
        }
        s.push_str("endloop\nendfacet\n");
    }
    s.push_str("endsolid plate\n");
    std::fs::write(&path, s).expect("write stl");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": path.display().to_string(), "name": "plate" }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL", "name": "EM6" }));
    c.ok("add_operation", json!({ "kind": "bore", "tool": "EM6", "source": "plate", "name": "B" }));
    let _ = std::fs::remove_dir_all(&dir);
    c
}

fn range(name: &str, min: f64, max: f64) -> Value {
    json!({ "name": name, "min_diameter": min, "max_diameter": max })
}

/// The text of a refused detect.
fn refused(c: &mut Client, args: Value) -> String {
    let (err, body) = c.call("detect_holes", args);
    assert!(err, "the filter leaves no hole to store: {body}");
    body.as_str().unwrap_or_default().to_owned()
}

/// The answer names two counterbores, and "B" stores their rings.
fn assert_two_rings(c: &mut Client, got: &Value) {
    assert_eq!(got["holes"], json!(2), "{got}");
    assert_eq!(got["counterbores"].as_array().map(Vec::len), Some(2), "{got}");
    let list = holes(c);
    assert_eq!(list.len(), 2, "{list:?}");
    for h in &list {
        let f = |k: &str| h[k].as_f64().unwrap_or(f64::NAN);
        assert!((f("radius") - 5.5).abs() < 1e-3, "the ring is stored: {h}");
        assert!((f("entry_z") - f("floor_z") - 6.0).abs() < 1e-3, "6 mm deep: {h}");
    }
}

#[test]
fn a_filter_on_the_counterbore_diameter_finds_the_two_counterbores() {
    let mut c = setup("cbore-ring", &FROM_TOP);
    let (err, got) = c.call("detect_holes", range("B", 10.5, 11.5));
    assert!(!err, "the filter reads the counterbores: {got}");
    assert_two_rings(&mut c, &got);
}

#[test]
fn a_filter_that_leaves_no_hole_names_the_diameters_of_the_model() {
    let mut c = setup("cbore-none", &FROM_TOP);
    let by_type = json!({ "name": "B", "hole_type": "blind" });
    for args in [range("B", 20.0, 30.0), by_type] {
        let msg = refused(&mut c, args);
        assert!(!msg.contains("no Z-axis holes found"), "the model has holes: {msg}");
        assert!(msg.contains("none passes the filter"), "{msg}");
        assert!(msg.contains("6.500 mm, 11.000 mm"), "{msg}");
    }
    // A Drill stores the narrow hole, so its filter reads that one only.
    c.ok("add_tool", json!({ "catalog": "DR-0400", "name": "DR4" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR4", "source": "plate", "name": "D" }));
    let msg = refused(&mut c, range("D", 10.5, 11.5));
    assert!(msg.contains("none passes the filter") && msg.contains("6.500 mm"), "{msg}");
    assert!(!msg.contains("11.000"), "{msg}");
}

#[test]
fn no_filter_and_the_narrow_filter_keep_their_answers() {
    let mut c = setup("cbore-same", &FROM_TOP);
    for args in [json!({ "name": "B" }), range("B", 6.0, 7.0)] {
        let got = c.ok("detect_holes", args);
        assert_two_rings(&mut c, &got);
    }
}

/// The filter matches the ring, but the ring opens at the bottom. The
/// narrow hole must not be stored in its place, and the text gives the
/// true reason: the filter did match.
#[test]
fn a_filter_on_a_ring_at_the_far_end_is_refused_by_its_side() {
    let mut c = setup("cbore-below", &FROM_BELOW);
    let msg = refused(&mut c, range("B", 10.5, 11.5));
    assert!(msg.contains("does not open at its mouth"), "{msg}");
    assert!(!msg.contains("passes the filter"), "{msg}");
    assert!(holes(&mut c).is_empty(), "nothing is stored");
}

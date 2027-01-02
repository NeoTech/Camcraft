//! #8738: a 2D Contour in a round hole of a coarse mesh beside two "Do not touch"
//! pins posts. An arc through the corners of the facets goes past the facets between
//! them, here 0.018 mm. That is in the tolerance of the operation (0.05 mm) and over
//! the gouge allowance (0.01 mm). Here the arcs of the wall touch the pins by a hair, so
//! the path has lines; with new arcs for these lines the program was refused.
//! Provenance: our own test geometry; no vendor material consulted.

use std::f64::consts::TAU;
use std::fmt::Write as _;

use super::super::do_not_touch_support::{Client, tmp_dir};
use serde_json::json;

type Tri = [[f64; 3]; 3];

fn write_stl(path: &std::path::Path, tris: &[Tri]) {
    let mut s = String::from("solid part\n");
    for t in tris {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for [x, y, z] in t {
            writeln!(s, "   vertex {} {} {}", *x as f32, *y as f32, *z as f32).expect("text");
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid part\n");
    std::fs::write(path, s).expect("write stl");
}

/// `n` points on the circle about X `x`, counter-clockwise.
fn round(x: f64, r: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|k| TAU * k as f64 / n as f64).map(|a| [x + r * a.cos(), r * a.sin()]).collect()
}

/// The solid from `z0` to `z1` between the rings `out` and `hole`, point by point. With
/// one point in `hole` it is a full solid.
fn between(out: &[[f64; 2]], hole: &[[f64; 2]], z0: f64, z1: f64) -> Vec<Tri> {
    let n = out.len();
    let quad = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| [[a, b, c], [a, c, d]];
    let at = |p: [f64; 2], z: f64| [p[0], p[1], z];
    (0..n)
        .flat_map(|k| {
            let (a, b, c, d) = (out[k], out[(k + 1) % n], hole[(k + 1) % hole.len()], hole[k % hole.len()]);
            [
                quad(at(a, z0), at(b, z0), at(b, z1), at(a, z1)),
                quad(at(c, z0), at(d, z0), at(d, z1), at(c, z1)),
                quad(at(a, z1), at(b, z1), at(c, z1), at(d, z1)),
                quad(at(d, z0), at(c, z0), at(b, z0), at(a, z0)),
            ]
            .concat()
        })
        .filter(|[a, b, c]| a != b && b != c && c != a)
        .collect()
}

#[test]
fn a_contour_in_a_coarse_round_hole_beside_two_pins_posts() {
    let dir = tmp_dir("round-hole");
    let mut c = Client::new();
    let import = |c: &mut Client, name: &str, tris: &[Tri]| {
        let path = dir.join(format!("{name}.stl"));
        write_stl(&path, tris);
        c.ok("import_model", json!({ "path": path.display().to_string(), "name": name }));
    };
    // A square plate with a hole R15 of 64 facets. Two pins D6 in it, 2.17 mm from the
    // wall: with the 6 mm tool and 1 mm clearance each one cuts the ring.
    let hole = round(0.0, 15.0, 64);
    let square: Vec<[f64; 2]> = hole.iter().map(|[x, y]| 45.0 / x.abs().max(y.abs())).zip(&hole).map(|(k, [x, y])| [k * x, k * y]).collect();
    import(&mut c, "plate", &between(&square, &hole, 0.0, 10.0));
    for (name, x) in [("pin0", 9.827555), ("pin1", -9.827555)] {
        import(&mut c, name, &between(&round(x, 3.0, 20), &[[x, 0.0]], -12.0, 20.0));
    }
    c.ok("set_stock", json!({ "from_model": "plate" }));
    c.ok("add_tool", json!({ "name": "D6", "definition": {
        "kind": "end_mill", "diameter": 6.0, "corner_r": 0.0, "flutes": 2, "flute_len": 16.0, "shank_d": 6.0, "shank_len": 30.0,
        "holder_d": 32.0, "holder_len": 35.0, "rpm": 9000.0, "feed": 900.0, "material_group": "aluminum", "tool_material": "carbide"
    } }));
    let at = |z: f64| json!({ "reference": "fixed", "offset": z });
    let op = c.ok("add_operation", json!({
        "kind": "2D Contour",
        "tool": "D6",
        "source": "plate",
        "params": {
            "stock_to_leave": 0.0, "stepdown": 5.0, "climb": true, "tolerance": 0.05, "tab_count": 0, "lead": "none", "entry": "plunge",
            "top_z": at(10.0), "bottom_z": at(0.0), "retract_z": at(12.0), "clearance_z": at(35.0)
        }
    }))["operation"].as_str().expect("op name").to_owned();
    let mut picks = Vec::new();
    for pin in ["pin0", "pin1"] {
        let found = c.ok("list_features", json!({ "model": pin, "compact": true, "limit": 1000 }));
        picks.extend(found["faces"].as_array().expect("faces").iter().map(|f| json!({ "model": pin, "id": f["id"] })));
    }
    c.ok("set_operation_do_not_touch", json!({ "operation": op, "clearance": 1.0, "picks": picks }));
    let made = c.ok("generate", json!({ "name": op }));
    assert_eq!(made["generated"][0]["status"], json!("ok"), "{made}");
    let seen = c.ok("verify", json!({ "name": op }));
    assert_eq!(seen["ok"], json!(true), "{seen}");
    let nc = dir.join("hole.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let _ = std::fs::remove_dir_all(&dir);
}

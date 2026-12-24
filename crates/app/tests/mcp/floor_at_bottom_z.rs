//! #8355: a flat pocket floor whose 32-bit STL height reads 3e-7 mm under
//! Bottom Z is finished through the whole app (import, generate, verify),
//! at Bottom Z and not under it; a Bottom Z that leaves the floor standing
//! inside the tolerance reads `incomplete` and names it.
//! Provenance: our own pocket block (the numbers of the issue).
//!
//! Gate map (#8355): covers app::operation (generate's Finish3D arm,
//! finish3d_boundary), app::mcp (generate, verify),
//! camcraft_motion::finishing3d (depth window law).

use super::{Client, tmp_dir};
use camcraft_app::cl::MoveKind;
use camcraft_app::{model, project, world};
use serde_json::{Value, json};

const TOP: f64 = 25.4;
const DEEP: f64 = 9.18;

/// A 30 mm block with an open 20 mm pocket, in binary STL.
fn write_pocket_stl(path: &std::path::Path) {
    let z = TOP - DEEP;
    let o = [(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
    let n = [(5.0, 5.0), (25.0, 5.0), (25.0, 25.0), (5.0, 25.0)];
    let mut quads: Vec<[(f64, f64, f64); 4]> = Vec::new();
    for k in 0..4 {
        let ((x, y), (u, v), (p, q), (s, t)) = (o[k], o[(k + 1) % 4], n[k], n[(k + 1) % 4]);
        quads.push([(x, y, 0.0), (u, v, 0.0), (u, v, TOP), (x, y, TOP)]);
        quads.push([(x, y, TOP), (u, v, TOP), (s, t, TOP), (p, q, TOP)]);
        quads.push([(p, q, TOP), (s, t, TOP), (s, t, z), (p, q, z)]);
    }
    quads.push(n.map(|(x, y)| (x, y, z)));
    quads.push([(0.0, 30.0, 0.0), (30.0, 30.0, 0.0), (30.0, 0.0, 0.0), (0.0, 0.0, 0.0)]);
    let mut out = vec![0u8; 80];
    out.extend((2 * quads.len() as u32).to_le_bytes());
    for [a, b, c, d] in quads {
        for t in [[a, b, c], [a, c, d]] {
            out.extend([0u8; 12]);
            for v in t.iter().flat_map(|p| [p.0, p.1, p.2]) {
                out.extend((v as f32).to_le_bytes());
            }
            out.extend([0u8; 2]);
        }
    }
    std::fs::write(path, out).expect("write the STL");
}

#[test]
fn a_pocket_floor_that_the_stl_rounds_under_bottom_z_is_finished_at_bottom_z() {
    let dir = tmp_dir("floor_at_bottom_z");
    let stl = dir.join("pocket.stl");
    write_pocket_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string(), "name": "box" }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    c.ok("fit_stock", json!({ "sides": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }));
    let height = |offset: f64| json!({ "reference": "top_of_stock", "offset": offset });
    c.ok("add_operation", json!({ "kind": "3D Finish", "name": "F", "tool": "BN-0600", "source": "box", "params": {
        "pattern": "parallel", "stepover": 1.0, "tolerance": 0.02, "top_z": height(0.0), "bottom_z": height(-DEEP),
    } }));
    let generate = |c: &mut Client| -> Value { c.ok("generate", json!({ "name": "F" }))["generated"][0].clone() };
    let left = |row: &Value| row["notes"].to_string().contains("under Bottom Z");

    let row = generate(&mut c);
    assert!(!left(&row), "{row}");
    let bottom = f64::from(TOP as f32) - DEEP;
    let saved = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": saved.display().to_string() }));
    let w = world::new_world();
    project::load(&w, &saved).expect("load the saved job");
    let e = model::find_by_name(&w, "F").expect("the operation");
    let moves = model::toolpath_of(&w, &e).expect("a path").path.moves;
    let low = moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!((low - bottom).abs() < 1e-9, "the lowest tip {low} stands at Bottom Z {bottom}");
    let inside = |q: camcraft_app::geometry::Point3| (9.0..21.0).contains(&q.x) && (9.0..21.0).contains(&q.y) && q.z < bottom + 0.01;
    let cut: f64 = moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && inside(m.from) && inside(m.to))
        .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
        .sum();
    assert!(cut > 100.0, "{cut} mm of cut on the middle of the floor");
    let v = c.ok("verify", json!({ "name": "F" }))["operations"][0].clone();
    assert_eq!(v["blocking"].as_array().map_or(0, Vec::len), 0, "{v}");

    // 0.012 mm higher the same floor is left, inside the tolerance: said.
    c.ok("edit_operation", json!({ "name": "F", "params": { "bottom_z": height(-DEEP + 0.012) } }));
    let row = generate(&mut c);
    assert!(left(&row), "{row}");
    assert_eq!(row["status"], json!("incomplete"), "{row}");
    assert!(row["lost_coverage"].to_string().contains("under Bottom Z"), "{row}");
    let _ = std::fs::remove_dir_all(&dir);
}

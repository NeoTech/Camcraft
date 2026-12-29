//! `set_fixture_fixed`: a fixture is marked as standing still while a
//! rotary turns the work, over MCP, with the Fixtures page's command
//! (`SetFixtureFixed`). One undo step, the flag in `get_job` and
//! `get_fixture_findings`, the state it already has a no-op with no undo
//! step, refusals by name - and end to end: on a rotary setup a block
//! beside the work posts when it is fixed, and the same block not fixed
//! is swept about the centre line and refused, as before.
//! Provenance: our own MCP contract over `SetFixtureFixed`; the block and
//! the bar are boxes this test writes.
//!
//! Gate map: covers app::mcp::fixture_fixed_tools, app::mcp::job (get_job),
//! app::commands::fixture (SetFixtureFixed), app::posting (index swing),
//! app::fixture, app::fixture_struck, app::fixture_clearance,
//! app::operation::generate, app::operation::job.

use super::super::{tmp_dir, Client};
use serde_json::{json, Value};
use std::path::Path;

/// A box from `lo` to `hi` as ASCII STL, wound outward.
pub(super) fn write_box(path: &Path, lo: [f64; 3], hi: [f64; 3]) {
    let v = |i: usize| -> [f64; 3] {
        [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]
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

/// The `fixed` flag `get_job` shows on a model row (`Null` when absent).
fn job_fixed(c: &mut Client, name: &str) -> Value {
    let job = c.ok("get_job", json!({}));
    job["models"]
        .as_array()
        .and_then(|ms| ms.iter().find(|m| m["name"] == json!(name)))
        .map(|m| m["fixed"].clone())
        .unwrap_or(Value::Null)
}

/// The `fixed` flag `get_fixture_findings` shows on a fixture.
fn findings_fixed(c: &mut Client, name: &str) -> Value {
    let f = c.ok("get_fixture_findings", json!({}));
    f["workholding"][0]["fixtures"]
        .as_array()
        .and_then(|fs| fs.iter().find(|x| x["name"] == json!(name)))
        .map(|x| x["fixed"].clone())
        .unwrap_or(Value::Null)
}

#[test]
fn a_fixture_is_marked_fixed_and_back_over_mcp_with_undo() {
    let dir = tmp_dir("fixture_fixed");
    write_box(&dir.join("block.stl"), [0.0; 3], [30.0, 20.0, 10.0]);
    write_box(&dir.join("loose.stl"), [50.0, 0.0, 0.0], [60.0, 10.0, 10.0]);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": dir.join("block.stl").display().to_string() }));
    c.ok("import_model", json!({ "path": dir.join("loose.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "block" }));
    assert_eq!(job_fixed(&mut c, "block"), json!(false), "a new fixture turns with the work");
    assert_eq!(job_fixed(&mut c, "loose"), Value::Null, "a model that is no fixture says nothing");

    let r = c.ok("set_fixture_fixed", json!({ "name": "block", "fixed": true }));
    assert_eq!(r, json!({ "fixture": "block", "fixed": true, "changed": true }));
    assert_eq!(job_fixed(&mut c, "block"), json!(true));
    assert_eq!(findings_fixed(&mut c, "block"), json!(true));

    // The state it already has: changed false, and no undo step.
    let same = c.ok("set_fixture_fixed", json!({ "name": "block", "fixed": true }));
    assert_eq!(same["changed"], json!(false), "{same}");

    // One undo takes back exactly the flag (the tag stays); redo sets it again.
    c.ok("undo", json!({}));
    assert_eq!(job_fixed(&mut c, "block"), json!(false), "one undo step");
    c.ok("redo", json!({}));
    assert_eq!(job_fixed(&mut c, "block"), json!(true));
    let back = c.ok("set_fixture_fixed", json!({ "name": "block", "fixed": false }));
    assert_eq!(back["changed"], json!(true), "{back}");
    assert_eq!(job_fixed(&mut c, "block"), json!(false));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_fixture_fixed_refuses_by_name_and_changes_nothing() {
    let dir = tmp_dir("fixture_fixed_refuse");
    write_box(&dir.join("block.stl"), [0.0; 3], [30.0, 20.0, 10.0]);
    write_box(&dir.join("loose.stl"), [50.0, 0.0, 0.0], [60.0, 10.0, 10.0]);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": dir.join("block.stl").display().to_string() }));
    c.ok("import_model", json!({ "path": dir.join("loose.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "block" }));
    let m = c.refused("set_fixture_fixed", json!({ "name": "Nope", "fixed": true }));
    assert!(m.contains("Nope"), "{m}");
    let m = c.refused("set_fixture_fixed", json!({ "name": "loose", "fixed": true }));
    assert!(m.contains("'loose' is not a fixture"), "{m}");
    let m = c.refused("set_fixture_fixed", json!({ "name": "Machine/Table", "fixed": true }));
    assert!(m.contains("machine table"), "{m}");
    let m = c.refused("set_fixture_fixed", json!({ "name": "block", "fixed": "yes" }));
    assert!(m.contains("\"fixed\" must be true or false"), "{m}");
    let m = c.refused("set_fixture_fixed", json!({ "name": "block" }));
    assert!(m.contains("\"fixed\" is required"), "{m}");
    assert_eq!(job_fixed(&mut c, "block"), json!(false), "nothing changed");
    // The last undo step is still the tag, not a flag change.
    c.ok("undo", json!({}));
    assert_eq!(job_fixed(&mut c, "block"), Value::Null, "the undo took back the tag");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rotary setup (the microARC), a 3/4 in bar on its A line, a flat
/// cut at A90, and a 400 mm block standing on the table behind the bar.
fn rotary_job(dir: &Path) -> Client {
    const IN: f64 = 25.4;
    let r = 0.375 * IN;
    let stick = 1.5 * IN;
    write_box(&dir.join("block.stl"), [-150.0, -30.0, 200.0], [-110.0, 30.0, 250.0]);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX + microARC 4" }));
    c.ok("set_stock", json!({ "box": { "dx": stick, "dy": 2.0 * r, "dz": 2.0 * r }, "origin": [-stick / 2.0, 0.0, -r] }));
    c.ok("add_setup", json!({ "name": "Setup1" }));
    c.ok("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": [0.0, 0.0, 0.0] }));
    c.ok("add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Flat", "source": "stock" }));
    c.ok("edit_operation", json!({ "name": "Flat", "params": { "tilt": { "a_deg": 90.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] } } }));
    c.ok("import_model", json!({ "path": dir.join("block.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "block" }));
    c.ok("generate", json!({}));
    c
}

#[test]
fn a_fixed_block_beside_a_rotary_posts_and_the_same_block_not_fixed_is_refused() {
    let dir = tmp_dir("fixture_fixed_swing");
    let mut c = rotary_job(&dir);
    let nc = dir.join("out.nc");
    let post = |c: &mut Client| c.call("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));

    // As today: not fixed, the block turns with the work, its corners sweep
    // 283 mm about the centre line and the post is refused by name.
    let (err, why) = post(&mut c);
    assert!(err && why.to_string().contains("index turns the work"), "{why}");
    assert!(!nc.exists(), "a refused post writes nothing");

    // Fixed: the block stands where it is, clear of the swinging bar.
    c.ok("set_fixture_fixed", json!({ "name": "block", "fixed": true }));
    let (err, body) = post(&mut c);
    assert!(!err, "the fixed block must post: {body}");
    let g = std::fs::read_to_string(&nc).expect("nc");
    assert!(g.contains("A90"), "the flat is cut at A90:\n{g}");

    // One undo puts the block back in the sweep: refused again.
    c.ok("undo", json!({}));
    let (err, why) = post(&mut c);
    assert!(err && why.to_string().contains("index turns the work"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Round bar along X as ASCII STL (`x0..x1`, radius `r`), wound outward.
fn write_round_bar_x(path: &Path, x0: f64, x1: f64, r: f64) {
    const N: usize = 24;
    let pt = |x: f64, k: usize| -> [f64; 3] {
        let a = std::f64::consts::TAU * (k as f64) / (N as f64);
        [x, r * a.cos(), r * a.sin()]
    };
    let mut s = String::from("solid bar\n");
    let mut tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [a, b, c] {
            s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
        }
        s.push_str("  endloop\n endfacet\n");
    };
    let (c0, c1) = ([x0, 0.0, 0.0], [x1, 0.0, 0.0]);
    for k in 0..N {
        let k1 = (k + 1) % N;
        let (p0, p1, q0, q1) = (pt(x0, k), pt(x0, k1), pt(x1, k), pt(x1, k1));
        tri(p0, q0, q1);
        tri(p0, q1, p1);
        tri(c0, p1, p0);
        tri(c1, q0, q1);
    }
    s.push_str("endsolid bar\n");
    std::fs::write(path, s).expect("write bar stl");
}

pub(super) fn tilting_bar_clamp_job(
    dir: &Path,
    machine_name: &str,
    clamp_bounds: ([f64; 3], [f64; 3]),
    fixed: bool,
    kind: &str,
) -> Client {
    write_round_bar_x(&dir.join("bar.stl"), -15.0, 15.0, 10.0);
    write_box(&dir.join("clamp.stl"), clamp_bounds.0, clamp_bounds.1);

    let mut c = Client::new();
    let stock_dia = if kind == "rotary_offset" { 36.0 } else { 22.0 };
    c.ok("load_machine", json!({ "builtin": machine_name }));
    c.ok("import_model", json!({ "path": dir.join("bar.stl").display().to_string() }));
    c.ok("set_stock", json!({
        "cylinder": { "diameter": stock_dia, "height": 30.0 },
        "angles_deg": { "pitch": 90.0 },
        "origin": [-15.0, 0.0, 0.0]
    }));
    c.ok("import_model", json!({ "path": dir.join("clamp.stl").display().to_string() }));
    c.ok("add_fixture", json!({ "model": "clamp" }));
    if fixed {
        c.ok("set_fixture_fixed", json!({ "name": "clamp", "fixed": true }));
    }
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let params = match kind {
        "rotary_contour" => json!({ "tolerance": 0.1, "max_tilt_deg": 90.0 }),
        "rotary_offset" => json!({ "stepover": 2.0, "stepdown": 2.0, "tolerance": 0.1, "max_tilt_deg": 90.0 }),
        _ => json!({ "stepover": 2.0, "tolerance": 0.1, "max_tilt_deg": 90.0 }),
    };
    c.ok("add_operation", json!({
        "kind": kind,
        "tool": "BN-0600",
        "name": "R1",
        "source": "bar",
        "params": params
    }));
    if kind == "rotary_flow" {
        let f = c.ok("list_features", json!({ "model": "bar", "kinds": ["chains"], "limit": 64 }));
        let picks: Vec<Value> = f["chains"]
            .as_array()
            .expect("chains")
            .iter()
            .take(2)
            .map(|ch| json!({ "model": "bar", "id": ch["id"] }))
            .collect();
        assert!(!picks.is_empty(), "bar exposes chains: {f}");
        c.ok("set_operation_geometry", json!({ "operation": "R1", "picks": picks }));
    }
    if machine_name == "LinuxCNC 4-axis" {
        c.ok("add_setup", json!({ "name": "Setup1" }));
        c.ok("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": [0.0, 0.0, 0.0] }));
    }
    c.ok("generate", json!({ "name": "R1" }));
    c
}

#[test]
fn tilting_head_rotary_parallel_reads_fixed_clamp_and_refuses_post() {
    for kind in ["rotary_parallel", "rotary_contour", "rotary_offset", "rotary_flow"] {
        let dir = tmp_dir(&format!("fixture_fixed_tilthead_{kind}"));
        let mut c = tilting_bar_clamp_job(
            &dir,
            "Tilt-head 5-axis",
            ([-15.0, 30.0, -30.0], [15.0, 45.0, 20.0]),
            true,
            kind,
        );
        let findings = c.ok("get_fixture_findings", json!({}));
        assert_eq!(findings["judged"], json!(true), "{kind}: {findings}");
        assert_ne!(
            findings["findings"],
            json!([]),
            "{kind}: leaning shank on Tilt-head 5-axis must strike fixed clamp: {findings}"
        );

        let nc = dir.join("out.nc");
        let (err, why) = c.call("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(
            err && why.to_string().contains("strikes a fixture"),
            "{kind}: expected fixture strike refusal, got err={err}: {why}"
        );
        assert!(!nc.exists(), "{kind}: a refused post writes nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn tilting_head_and_rotary_table_fixed_clamp_controls() {
    // Control 1: Tilt-head 5-axis with fixed=false still refuses post.
    {
        let dir = tmp_dir("fixture_fixed_ctrl_unfixed");
        let mut c = tilting_bar_clamp_job(
            &dir,
            "Tilt-head 5-axis",
            ([-15.0, 30.0, -30.0], [15.0, 45.0, 20.0]),
            false,
            "rotary_parallel",
        );
        let nc = dir.join("out.nc");
        let (err, why) = c.call("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(err && why.to_string().contains("strikes a fixture"), "unfixed clamp must still refuse: {why}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Control 2: LinuxCNC 4-axis (rotary table turning bar on A) + fixed=true clamp clears.
    {
        let dir = tmp_dir("fixture_fixed_ctrl_linuxcnc");
        let mut c = tilting_bar_clamp_job(
            &dir,
            "LinuxCNC 4-axis",
            ([-15.0, 30.0, -30.0], [15.0, 45.0, 20.0]),
            true,
            "rotary_parallel",
        );
        let findings = c.ok("get_fixture_findings", json!({}));
        assert_eq!(findings["findings"], json!([]), "rotary table turns part upright away from Y30..45 clamp: {findings}");
        let nc = dir.join("out.nc");
        c.ok("post", json!({ "output": nc.display().to_string(), "post": "LinuxCNC" }));
        assert!(nc.exists(), "LinuxCNC 4-axis fixed clamp control must post");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Control 3: Tilt-head 5-axis + fixed=true clamp standing well clear clears and posts.
    {
        let dir = tmp_dir("fixture_fixed_ctrl_clear");
        let mut c = tilting_bar_clamp_job(
            &dir,
            "Tilt-head 5-axis",
            ([90.0, 90.0, -30.0], [110.0, 110.0, 20.0]),
            true,
            "rotary_parallel",
        );
        // Restrict to the upper crown so Tilt-head's -120..120 deg A/B travel is respected.
        c.ok("edit_operation", json!({
            "name": "R1",
            "params": {
                "top_z": { "reference": "fixed", "offset": 11.0 },
                "bottom_z": { "reference": "fixed", "offset": 2.0 }
            }
        }));
        c.ok("generate", json!({ "name": "R1" }));
        let findings = c.ok("get_fixture_findings", json!({}));
        assert_eq!(findings["findings"], json!([]), "clear fixed clamp at X90..110 Y90..110 must pass: {findings}");
        let nc = dir.join("out.nc");
        c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(nc.exists(), "Tilt-head 5-axis clear fixed clamp control must post");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

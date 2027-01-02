//! #9883: when a tilting-head section ends past 90 degrees with
//! `PARAM TiltedExitDistance`, Fanuc and Doosan DNM back out along the tool
//! axis under G43.4 (checked against `machine.travel`) before G49, Z home
//! (`G28` or `G53`), and the head return to zero.
//!
//! Provenance: our synthetic streams and the two posts' own exit order.
//! Gate map: covers assets/posts/fanuc.cps, assets/posts/doosan-dnm.cps,
//! post::dialect::exits_along_tool.

use super::{p, read, tilthead, upright_path, word, Move, MoveKind, Toolpath};
use camcraft_post::post::{self, cnc, dialect, engine, Dump};
use serde_json::{json, Value};

fn lean_path(b_deg: f64) -> Toolpath {
    let (s, c) = b_deg.to_radians().sin_cos();
    let lean = [s, 0.0, c];
    Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p(0.0, 0.0, 50.0), p(10.0, 0.0, 20.0), None).with_axis(lean),
        Move::new(MoveKind::Feed, p(10.0, 0.0, 20.0), p(10.0, 0.0, 10.0), Some(300.0)).with_axis(lean),
        Move::new(MoveKind::Rapid, p(10.0, 0.0, 10.0), p(12.0, 0.0, 10.0), None).with_axis(lean),
    ])
}

fn stream_with_exit(path: &Toolpath, op: &str, tool: u32, dist: Option<f64>) -> Vec<cnc::Record> {
    let d = Dump {
        op_name: op, tool_number: tool, tool_name: "EM16", tool_diameter: 16.0,
        rpm: 6000.0, clearance_z: 50.0, retract_z: 50.0, stock_top_z: 20.0,
        ..Default::default()
    };
    let mut r = post::dump(path, &d);
    if let Some(dist) = dist {
        let at = r.iter().position(|x| matches!(x, cnc::Record::Section { begin: true, .. })).unwrap_or(0);
        r.insert(at, cnc::Record::Param { name: "TiltedExitDistance".into(), value: json!(dist) });
    }
    r
}

fn run(stem: &str, mch: &Value, r: &[cnc::Record], opts: Value) -> engine::PostOutput {
    engine::run_with(&read(&format!("assets/posts/{stem}.cps")), mch, &cnc::serialize(r), &opts)
        .unwrap_or_else(|e| panic!("{stem}: {e}"))
}

fn assert_exit_block(lines: &[&str], g49: usize, from: [f64; 3], b_deg: f64, dist: f64, label: &str) {
    let exit = lines[g49 - 1].trim();
    assert!(exit.starts_with("G00 "), "{label}: expected G00 exit before G49, got '{exit}'");
    let (s, c) = b_deg.to_radians().sin_cos();
    let want = [from[0] + dist * s, from[1], from[2] + dist * c];
    for (ch, w) in [('X', want[0]), ('Y', want[1]), ('Z', want[2])] {
        let got = word(exit, ch).unwrap_or_else(|| panic!("{label}: missing {ch} in '{exit}'"));
        assert!((got - w).abs() < 0.01, "{label}: {ch} got {got}, want {w} in '{exit}'");
    }
}

#[test]
fn both_posts_declare_tilted_exit_along_tool() {
    for stem in ["fanuc", "doosan-dnm"] {
        assert!(dialect::exits_along_tool(&read(&format!("assets/posts/{stem}.cps"))).expect("parse"), "{stem}");
    }
}

#[test]
fn g28_and_g53_exit_along_tool_before_g49_retract_and_b0() {
    let mch = tilthead();
    let path = lean_path(120.0);
    for stem in ["fanuc", "doosan-dnm"] {
        for (opts, retract) in [
            (json!({ "rotaryBrake": true }), "G28 Z0"),
            (json!({ "rotaryBrake": true, "safeRetract": "G53" }), "G53 G00 Z0."),
        ] {
            let out = run(stem, &mch, &stream_with_exit(&path, "Op1", 1, Some(25.0)), opts);
            assert!(out.warnings.is_empty(), "{stem} {retract}: {:?}", out.warnings);
            let lines: Vec<&str> = out.program.lines().collect();
            let m5 = lines.iter().rposition(|l| l.trim() == "M5").expect("M5");
            let g49 = lines[m5..].iter().position(|l| l.trim() == "G49").expect("G49") + m5;
            let up = lines[g49..].iter().position(|l| l.contains(retract)).expect("retract") + g49;
            let b0 = lines[up..].iter().position(|l| word(l, 'B').is_some_and(|v| v.abs() < 1e-6)).expect("B0") + up;
            assert!(g49 < up && up < b0, "{stem} {retract}:\n{}", out.program);
            assert_exit_block(&lines, g49, [12.0, 0.0, 10.0], 120.0, 25.0, &format!("{stem} {retract}"));
        }
    }
}

#[test]
fn two_tilted_sections_exit_before_tool_change_and_at_end() {
    let mch = tilthead();
    let mut r = stream_with_exit(&lean_path(120.0), "Op1", 1, Some(20.0));
    r.extend(stream_with_exit(&lean_path(120.0), "Op2", 2, Some(30.0)));
    for stem in ["fanuc", "doosan-dnm"] {
        let out = run(stem, &mch, &r, json!({ "rotaryBrake": true }));
        assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
        let lines: Vec<&str> = out.program.lines().collect();
        let m6 = lines.iter().position(|l| l.contains("T02 M6")).expect("T02 M6");
        let g49_1 = lines[..m6].iter().rposition(|l| l.trim() == "G49").expect("first G49");
        assert_exit_block(&lines, g49_1, [12.0, 0.0, 10.0], 120.0, 20.0, &format!("{stem} op1"));
        let g49_2 = lines.iter().rposition(|l| l.trim() == "G49").expect("second G49");
        assert_exit_block(&lines, g49_2, [12.0, 0.0, 10.0], 120.0, 30.0, &format!("{stem} op2"));
    }
}

#[test]
fn controls_at_or_under_90_plain_and_table_are_identical() {
    let mch = tilthead();
    let mut table_mch = tilthead();
    if let Some(rs) = table_mch.pointer_mut("/kinematics/static/rotaries").and_then(Value::as_array_mut) {
        for r in rs {
            r["turnsPart"] = json!(true);
        }
    }
    for (label, m, path) in [
        ("b90", &mch, lean_path(90.0)),
        ("b60", &mch, lean_path(60.0)),
        ("plain", &mch, upright_path()),
        ("table_b120", &table_mch, lean_path(120.0)),
    ] {
        for stem in ["fanuc", "doosan-dnm"] {
            let without = run(stem, m, &stream_with_exit(&path, "Op", 1, None), json!({ "rotaryBrake": true }));
            let with = run(stem, m, &stream_with_exit(&path, "Op", 1, Some(25.0)), json!({ "rotaryBrake": true }));
            assert_eq!(with.program, without.program, "{stem} {label}: program changed");
            assert_eq!(with.warnings, without.warnings, "{stem} {label}: warnings changed");
        }
    }
}

#[test]
fn short_machine_travel_is_refused_by_name() {
    let mut mch = tilthead();
    if let Some(axes) = mch.pointer_mut("/kinematics/static/axes").and_then(Value::as_array_mut) {
        for a in axes {
            if a.get("letter").and_then(Value::as_str) == Some("X") {
                a["travel"] = json!([-25.0, 25.0]);
            }
        }
    }
    let path = lean_path(120.0);
    for stem in ["fanuc", "doosan-dnm"] {
        let out = run(stem, &mch, &stream_with_exit(&path, "Op1", 1, Some(25.0)), json!({ "rotaryBrake": true }));
        assert!(out.warnings.iter().any(|w| w.contains("tilted retract along tool axis") && w.contains("X") && w.contains("travel")),
            "{stem}: expected travel refusal, got {:?}", out.warnings);
    }
}

//! The A axis and the high speed mode of `lnc-mill.cps` (#7094): the order
//! of a table turn, turned setups, a cut that turns A, G05, and refusals.
//!
//! Provenance: our own tests and synthetic streams. Where the tip stands on
//! the part is worked out here from the posted words alone: a table at A
//! holds the part's point Rx(A)·(X,Y,Z) under the tool.
//!
//! Gate map (#7094): covers assets/posts/lnc-mill.cps, camcraft_post::post::engine.

use crate::recorded;
use camcraft_post::post::engine;
use serde_json::{Value, json};

const HEAD: &str = "PARAM ClearancePlane 50\nPARAM RetractPlane 5\nPARAM WorkOffset 1\nPARAM SpindleSpeed 3000\n";
const CUT: &str = "Rapid X 0 Y 0 Z 40000\nFeed X 0 Y 0 Z 30000 F 200000\nFeed X 20000 Y 0 Z 30000 F 600000\nRapid X 20000 Y 0 Z 40000\n";
const TURNS: &str = "PARAM SectionMode simultaneous 5-axis\n";
/// PartTurn row by row: the part turned 90 degrees about X, and its shift.
const TURN_90: &str = "PARAM PartTurn 1 0 0 0 0 -1 0 1 0\nPARAM PartShift 0 0 0\n";

fn machine(convention: &str, travel: Value) -> Value {
    json!({
        "name": "LNC A TEST", "spindleMax": 12000, "safeRetractZ": 0, "feedRateMax": 20000,
        "kinematics": { "static": {
            "axes": [{ "letter": "X", "travel": [-500, 0] }, { "letter": "Y", "travel": [-400, 0] }, { "letter": "Z", "travel": [-400, 0] }],
            "rotaries": [{ "letter": "A", "direction": [1, 0, 0], "travel": travel, "turnsPart": true,
                "signConvention": convention, "speeds": { "normal": 10000, "rapid": 10000 } }],
        } },
        "coolants": [{ "name": "Flood", "mCode": "M08" }],
    })
}

fn free() -> Value {
    machine("tool_rh", Value::Null)
}

fn op(name: &str, tool: u32, extra: &str, body: &str) -> String {
    format!("PARAM OperationName {name}\n{HEAD}{extra}TOOL {tool} TOOL {tool}\nSECTION\n{body}ENDSECTION\n")
}

fn run_on(mch: &Value, stream: &str, options: &Value) -> engine::PostOutput {
    let cps = std::fs::read_to_string(recorded::repo().join("assets/posts/lnc-mill.cps")).expect("read lnc-mill.cps");
    engine::run_with(&cps, mch, stream, options).expect("the post runs")
}

fn posted(mch: &Value, stream: &str, options: &Value) -> String {
    let out = run_on(mch, stream, options);
    assert!(out.warnings.is_empty(), "no refusal expected: {:?}\n{}", out.warnings, out.program);
    out.program
}

fn refused(mch: &Value, stream: &str, options: &Value, why: &str) {
    let out = run_on(mch, stream, options);
    assert!(out.warnings.iter().any(|w| w.contains(why)), "refused for {why:?}, got {:?}\n{}", out.warnings, out.program);
}

fn in_order(program: &str, lines: &[&str]) {
    assert!(program.contains(&lines.join("\n")), "want\n{}\nin\n{program}", lines.join("\n"));
}

/// The part's point under a tool at `p` with the table at `a` degrees.
fn on_part(p: [f64; 3], a: f64) -> [f64; 3] {
    let (s, c) = a.to_radians().sin_cos();
    [p[0], c * p[1] - s * p[2], s * p[1] + c * p[2]]
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// The stream's own coordinates of a point given in the turned frame at `a`.
fn record(kind: &str, p: [f64; 3], a: f64, f: &str) -> String {
    let q = on_part(p, a).map(|v| (v * 1000.0).round());
    format!("{kind} X {} Y {} Z {} A {}{f}\n", q[0], q[1], q[2], (a * 1000.0).round())
}

/// Each motion block after a G43 as (X, Y, Z, A word, F, is G93), modal.
fn motions(program: &str) -> Vec<([f64; 3], f64, f64, bool)> {
    let (mut p, mut a, mut f, mut g93, mut live, mut out) = ([0.0; 3], 0.0, 0.0, false, false, Vec::new());
    for line in program.lines().filter(|l| !l.starts_with('(') && !l.contains("G53")) {
        let mut moved = false;
        for word in line.split(' ') {
            let value = word.get(1..).and_then(|v| v.parse::<f64>().ok());
            match (word.chars().next(), value) {
                (Some('G'), Some(93.0)) => g93 = true,
                (Some('G'), Some(94.0)) => g93 = false,
                (Some('G'), Some(43.0)) => live = true,
                (Some(c @ ('X' | 'Y' | 'Z')), Some(v)) => (p[(c as u8 - b'X') as usize], moved) = (v, true),
                (Some('A'), Some(v)) => (a, moved) = (v, true),
                (Some('F'), Some(v)) => f = v,
                _ => {}
            }
        }
        if moved && live {
            out.push((p, a, f, g93));
        }
    }
    out
}

#[test]
fn an_upright_section_turns_the_table_to_a0_before_coolant_and_x_y() {
    let text = posted(&free(), &op("TOP", 1, "PARAM Coolant flood\n", CUT), &Value::Null);
    in_order(&text, &["S3000 M03", "(A AXIS - G54 Y0 Z0 ON THE A CENTRE LINE)", "M11", "G00 A0.", "M10", "M08", "G00 X0. Y0.", "G00 G43 H01 Z50."]);
    let unclamped = posted(&free(), &op("TOP", 1, "", CUT), &json!({ "rotaryClamp": false }));
    assert!(unclamped.contains("G00 A0.") && !unclamped.contains("M11") && !unclamped.contains("M10"), "{unclamped}");
}

#[test]
fn a_tilted_operation_cuts_the_programmed_points_with_the_table_turned() {
    let at = [[0.0, 0.0, 40.0], [0.0, 0.0, 30.0], [20.0, 5.0, 30.0], [20.0, 5.0, 40.0]];
    for a in [90.0, -90.0, 37.5] {
        let body: String = at.iter().enumerate().map(|(i, p)| record(if i % 3 == 0 { "Rapid" } else { "Feed" }, *p, a, if i % 3 == 0 { "" } else { " F 600000" })).collect();
        for (convention, sign) in [("tool_rh", 1.0), ("table_rh", -1.0)] {
            let text = posted(&machine(convention, Value::Null), &op("SIDE", 1, "", &body), &Value::Null);
            let word = format!("G00 A{}{}", sign * a, if a.fract() == 0.0 { "." } else { "" });
            in_order(&text, &["M11", &word, "M10", "M08", "G00 X0. Y0.", "G00 G43 H01 Z40."]);
            let cuts: Vec<_> = motions(&text).iter().map(|m| on_part(m.0, sign * m.1)).collect();
            for p in at {
                assert!(cuts.iter().any(|c| dist(*c, on_part(p, a)) < 0.002), "{p:?} at A{a} {convention}\n{text}");
            }
            in_order(&text, &["M05", "G90 G53 G00 Z0.", "M11", "G00 A0.", "M10", "M30"]);
        }
    }
}

#[test]
fn an_upright_section_after_a_turned_one_goes_back_to_a0_with_z_up() {
    let side = record("Rapid", [0.0, 0.0, 40.0], 90.0, "") + &record("Feed", [0.0, 0.0, 30.0], 90.0, " F 200000");
    let text = posted(&free(), &(op("SIDE", 1, "", &side) + &op("SIDE2", 1, "", &side) + &op("TOP", 1, "", CUT)), &json!({ "parkXY": "-250,0" }));
    assert_eq!(text.matches("G00 A90.").count(), 1, "a held angle is not turned to again:\n{text}");
    let top = text.split("(OPERATION: TOP").nth(1).expect("TOP");
    assert!(top.find("G53 G00 Z0.").expect("Z up") < top.find("G00 A0.").expect("A0"), "{text}");
    assert_eq!(text.matches("G00 A0.").count(), 1, "the program ends where it stands, at A0:\n{text}");
}

#[test]
fn a_setup_that_turns_the_part_is_asked_about_and_then_drills_and_taps_at_its_angle() {
    let body = "Rapid X 5000 Y 6000 Z 40000\nCYCLE TAP X 5000 Y 6000 Z 20000 R 35000 Q 0 P 0 F 4500000\nRapid X 5000 Y 6000 Z 40000\nFeed X 5000 Y 0 Z 30000 F 200000\nArc CCW X -5000 Y 0 Z 30000 F 600000 I 0 J 0\nRapid X -5000 Y 0 Z 40000\n";
    let stream = op("FRONT", 1, TURN_90, body);
    refused(&free(), &stream, &Value::Null, "turnedSetups to index");
    let text = posted(&free(), &stream, &json!({ "turnedSetups": "index" }));
    in_order(&text, &["M11", "G00 A-90.", "M10", "M08", "G00 X5. Y6."]);
    in_order(&text, &["G99 G84 X5. Y6. Z20. R35. P0 F4500."]);
    in_order(&text, &["G03 X-5. Y0. Z30. I-5. J0. F600."]);
    // The setup's x' = R x: the point it cuts at is the part's R^T (X Y Z).
    let first = motions(&text)[0];
    assert!(dist(on_part([5.0, 6.0, 40.0], first.1), [5.0, 40.0, -6.0]) < 1e-9, "{text}");
    let by_hand = posted(&free(), &stream, &json!({ "turnedSetups": "clamp" }));
    in_order(&by_hand, &["M11", "G00 A0.", "M10"]);
    let two = op("TOP", 1, "", CUT) + &op("FRONT", 1, &TURN_90.replace("Shift 0 0 0", "Shift 0 0 7"), body);
    refused(&free(), &two, &json!({ "turnedSetups": "index" }), "from where it stood in operation TOP");
    let about_y = "PARAM PartTurn 0 0 1 0 1 0 -1 0 0\nPARAM PartShift 0 0 0\n";
    refused(&free(), &op("END", 1, about_y, CUT), &json!({ "turnedSetups": "index" }), "more than X");
}

/// A helix on a bar of radius 30: X runs 40 mm while A turns `turn` degrees.
fn wrapped(turn: f64, steps: u32) -> (String, Vec<[f64; 3]>) {
    let (mut body, mut points) = (record("Rapid", [0.0, 0.0, 40.0], 0.0, "") + &record("Feed", [0.0, 0.0, 30.0], 0.0, " F 200000"), Vec::new());
    for i in 1..=steps {
        let t = f64::from(i) / f64::from(steps);
        body += &record("Feed", [40.0 * t, 0.0, 30.0], turn * t, " F 600000");
        points.push(on_part([40.0 * t, 0.0, 30.0], turn * t));
    }
    (body + &record("Rapid", [40.0, 0.0, 40.0], turn, ""), points)
}

#[test]
fn a_cut_that_turns_a_is_timed_block_by_block_with_the_clamp_off() {
    for turn in [720.0, -720.0] {
        let (body, points) = wrapped(turn, 144);
        let text = posted(&free(), &op("WRAP", 1, TURNS, &body), &json!({ "highSpeedMode": "P3", "highSpeedOn": "all" }));
        assert!(!text.contains("G05"), "no high speed mode while A turns:\n{text}");
        let wrap = &text[text.find("G93").expect("G93")..text.find("M09").expect("M09")];
        assert!(!wrap.split("G94").next().expect("cut").contains("M10"), "the clamp stays off:\n{text}");
        in_order(&text, &["G94", "G00 Z40.", "M10", "M09"]);
        let moves = motions(text.split("M09").next().expect("the operation"));
        let mut last = moves[0];
        let mut reached = 0;
        for m in &moves[1..] {
            if m.3 && m.1 != last.1 {
                assert!((m.1 - last.1).abs() < 180.0, "{m:?}\n{text}");
                // The tip's path on the part, stepped finely, at the programmed 600 mm/min.
                let step = |k: i32| {
                    let t = f64::from(k) / 200.0;
                    on_part([0, 1, 2].map(|i| last.0[i] + t * (m.0[i] - last.0[i])), last.1 + t * (m.1 - last.1))
                };
                let length: f64 = (0..200).map(|k| dist(step(k), step(k + 1))).sum();
                let feed = length * m.2;
                assert!(feed <= 600.0 && feed > 590.0, "tip at {feed} mm/min: {m:?}\n{text}");
                let chord = [0, 1, 2].map(|i| (step(0)[i] + step(200)[i]) / 2.0);
                assert!(dist(step(100), chord) < 0.007, "bows off its path: {m:?}\n{text}");
            }
            if reached < points.len() && dist(on_part(m.0, m.1), points[reached]) < 0.003 {
                reached += 1;
            }
            last = *m;
        }
        assert_eq!(reached, points.len(), "every programmed point is cut\n{text}");
        assert!((last.1 - turn).abs() < 0.001, "A counts on past 360: {last:?}\n{text}");
    }
}

/// The usual order of a job: the top first, then a cut that turns A and starts where A stands.
#[test]
fn the_clamp_opens_with_z_up_also_when_a_already_stands_at_the_start_angle() {
    let text = posted(&free(), &(op("TOP", 1, "", CUT) + &op("WRAP", 1, TURNS, &wrapped(90.0, 9).0) + &op("TOP2", 1, "", CUT)), &Value::Null);
    let wrap = text.split("(OPERATION: ").nth(2).expect("WRAP");
    in_order(wrap, &["S3000 M03", "M11", "M08", "G00 X0. Y0.", "G00 G43 H01 Z50."]);
    assert_eq!((wrap.matches("M11").count(), wrap.matches("M10").count()), (1, 1), "off once, on once:\n{text}");
    in_order(wrap, &["G94", "G00 Z40.", "M10", "M09"]);
}

#[test]
fn g05_stands_before_the_first_x_y_and_ends_with_the_operation() {
    let p3 = json!({ "highSpeedMode": "P3" });
    let smooth = "PARAM OperationKind contour\nPARAM Smoothing 0.01\n";
    let text = posted(&free(), &op("FINISH", 1, smooth, CUT), &p3);
    in_order(&text, &["M08", "G05 P3", "G00 X0. Y0.", "G00 G43 H01 Z50."]);
    in_order(&text, &["G00 Z40.", "G05 P0", "M09", "M05"]);
    let rough = op("ROUGH", 1, "PARAM OperationKind contour\n", CUT);
    assert!(!posted(&free(), &rough, &p3).contains("G05"), "only where Smoothing is on");
    let all = json!({ "highSpeedMode": "P5", "highSpeedOn": "all" });
    assert!(posted(&free(), &rough, &all).contains("G05 P5\n"));
    assert!(!posted(&free(), &op("HOLES", 1, "PARAM OperationKind drill\nPARAM Smoothing 0.01\n", CUT), &all).contains("G05"));
    let cycle_first = "CYCLE DRILL X 0 Y 0 Z 20000 R 35000 Q 0 P 0 F 100000\n";
    let first = posted(&free(), &op("HOLE FIRST", 1, "PARAM OperationKind contour\n", cycle_first), &all);
    assert!(!first.contains("G05"), "not switched on and off before a canned cycle:\n{first}");
    let off = posted(&free(), &op("FINISH", 1, smooth, CUT), &Value::Null);
    assert!(!off.lines().any(|l| l.starts_with("G05")) && off.contains("PICK A G05 LEVEL"), "{off}");
}

#[test]
fn what_the_a_axis_cannot_do_is_refused_by_name() {
    let none = Value::Null;
    let start = record("Rapid", [0.0, 0.0, 40.0], 90.0, "");
    let cases = [
        (free(), start.clone() + "CYCLE DRILL X 0 Y -30000 Z 0 R 40000 Q 0 P 0 F 100000\n", "a canned cycle in operation BAD states no A angle"),
        (free(), start.clone() + "Rapid X 0 Y 0 Z 40000\n", "states no A angle"),
        (free(), "Rapid X 0 Y 0 Z 40000 B 30000\n".to_owned(), "cannot reach it"),
        (free(), record("Feed", [0.0, 0.0, 30.0], 90.0, " F 200000"), "opens with a feed"),
        (machine("tool_rh", json!([-30, 30])), start.clone(), "outside the A axis travel"),
    ];
    for (mch, body, why) in cases {
        refused(&mch, &op("BAD", 1, "", &body), &none, why);
    }
    let mut shifted = free();
    shifted["kinematics"]["static"]["rotaries"][0]["zeroOffset"] = json!(15);
    refused(&shifted, &op("TOP", 1, "", CUT), &none, "zero offset");
    let mut slow = free();
    slow["kinematics"]["static"]["rotaries"][0].as_object_mut().expect("A").remove("speeds");
    refused(&slow, &op("WRAP", 1, TURNS, &wrapped(90.0, 9).0), &none, "no A feed rate");
}

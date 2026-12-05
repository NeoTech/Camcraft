//! A touch probe kept on through probing, on a classic Haas with an A B
//! trunnion (haas.cps). probeArmedMoves writes every move of a touch-probe
//! operation as a G31 with M78, so the control alarms if anything touches
//! the probe; a solved simultaneous section keeps its inverse-time F as G93
//! G31. probeLinkSections runs a touch-probe operation on from the last when
//! it starts where that one was planned to end, on the table that one left:
//! no lift, no index, no move to its first point, the probe left on. Off,
//! the default, posts as before.
//!
//! Provenance: the Haas Mill Operator's Manual 96-8000 rev V (G31 feeds
//! X Y Z A B until the skip signal; M78 alarms if a skip signal is found;
//! G93 inverse time); our own made-up streams (round numbers, no real
//! machine's data) on the AB test trunnion.
//!
//! Gate map: covers haas.cps (moveBlock, armedForm, probeArm, probeDisarm,
//! linkJudge, tNear, startPreamble, trunFor, solvedMove, xyFirst, onClose),
//! post::engine.

use crate::ab_trunnion_pass::{blocks, num, trunnion};
use camcraft_post::post::engine;
use serde_json::{json, Value};

const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");

/// A touch-probe operation's parameters: tool 7, put in the spindle by hand.
fn op(name: &str) -> String {
    format!(
        "PARAM OperationName {name}\nPARAM ToolDiameter 4.000000\nPARAM ToolKind Touch probe\n\
         PARAM SpindleSpeed 0.000000\nPARAM WorkOffset 1.000000\nPARAM OriginX 0.000000\n\
         PARAM OriginY 0.000000\nPARAM OriginZ 0.000000\nPARAM ClearancePlane 40.000000\n\
         PARAM RetractPlane 40.000000\nTOOL 7 PROBE-4\n"
    )
}

/// A Z touch at (x, y) mm, the face expected at Z 18; it starts and ends at Z 30.
fn stop(name: &str, x: i64, y: i64) -> String {
    let (x, y) = (x * 1000, y * 1000);
    format!(
        "{}SECTION\nRapid X {x} Y {y} Z 30000\nGUARD {x} {y} 20000 F 120000\n\
         TOUCH {x} {y} 16000 EXPECT {x} {y} 18000 F 30000 M 0\n\
         RETREAT 0 0 2000 EXPECT {x} {y} 20000 F 60000\nGUARD {x} {y} 30000 F 120000\n\
         FOUND CONFIRM TOL 500 AXIS Z 18000 0\nENDSECTION\n",
        op(name)
    )
}

/// A simultaneous section with the probe held at (10, 5, 30), the tool axis
/// from upright through `axes` (the stream's A B C, degrees).
fn turn(name: &str, axes: &[[i64; 3]]) -> String {
    let mut s = format!("{}PARAM SectionMode simultaneous 5-axis\nSECTION\nRapid X 10000 Y 5000 Z 30000 A 0 B 0 C 0\n", op(name));
    for [a, b, c] in axes {
        s += &format!("Feed X 10000 Y 5000 Z 30000 A {} B {} C {} F 120000\n", a * 1000, b * 1000, c * 1000);
    }
    s + "ENDSECTION\n"
}

/// A touch, a turn out and back to upright, a touch where the turn ended,
/// then a touch somewhere else. Upright, a stated C turns the platter, so
/// the turn comes back at C0: the table the touches stand on.
fn chain() -> String {
    format!(
        "; HSMW-CNC v1\n{}{}{}{}",
        stop("Probe1", 10, 5),
        turn("Turn", &[[0, 20, -90], [0, 0, 0]]),
        stop("Probe2", 10, 5),
        stop("Probe3", -10, 5)
    )
}

fn post(text: &str, extra: Value) -> Result<String, String> {
    let mut o = json!({
        "Units": "mm", "probeSkipZ": "length", "probeOn": "G65 P9832", "probeOff": "G65 P9833",
        "probeTouchVar": 800, "probeResultVar": 890, "probeSkipAlarm": "mcode", "toolInSpindle": 7,
        "trunnionSetups": "index", "rotaryBrake": true
    });
    if let Value::Object(m) = extra {
        for (k, v) in m {
            o[k] = v;
        }
    }
    let out = engine::run_with(HAAS, &trunnion("B", "tool_rh"), text, &o).map_err(|e| e.to_string())?;
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    Ok(out.program)
}

fn head(w: &[String], h: &[&str]) -> bool {
    w.len() >= h.len() && w[..h.len()] == *h
}

fn count(b: &[Vec<String>], h: &[&str]) -> usize {
    b.iter().filter(|w| head(w, h)).count()
}

/// The program's lines from operation `name`'s comment to the next operation's.
fn section<'a>(p: &'a str, name: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = p.lines().collect();
    let s = lines.iter().position(|l| l.starts_with(&format!("(OPERATION: {name} "))).unwrap_or_else(|| panic!("{name}:\n{p}"));
    let e = lines[s + 1..].iter().position(|l| l.starts_with("(OPERATION:")).map_or(lines.len(), |k| s + 1 + k);
    lines[s..e].to_vec()
}

#[test]
fn armed_every_move_of_a_probe_operation_is_a_g31_that_alarms_on_a_touch() {
    let p = post(&chain(), json!({ "probeArmedMoves": "g93", "probeArmedFeed": 2000 })).expect("posts");
    let b = blocks(&p);
    let is = |w: &[String], s: &str| w.iter().any(|t| t == s);
    // The only G0 and G1 blocks left: the G53 lifts, the A B indexes and the back-offs after a touch.
    for w in b.iter().filter(|w| is(w, "G0") || is(w, "G1")) {
        let index = w[0] == "G0" && w[1..].iter().all(|t| t.starts_with('A') || t.starts_with('B'));
        assert!(head(w, &["G53", "G0"]) || index || head(w, &["G91", "G1"]), "{w:?} in\n{p}");
    }
    // Every G31 alarms: M78 on a move, M79 on a touch (one per stop).
    let g31: Vec<&Vec<String>> = b.iter().filter(|w| is(w, "G31")).collect();
    assert!(g31.iter().all(|w| w.last().is_some_and(|t| t == "M78" || t == "M79")), "{p}");
    assert_eq!(g31.iter().filter(|w| is(w, "M79")).count(), 3, "{p}");
    // A positioning move at the armed feed, a guarded one at its own.
    let mut feeds: Vec<&str> = g31.iter().filter(|w| num(w, 'A').is_none() && is(w, "M78")).filter_map(|w| w.iter().find(|t| t.starts_with('F')).map(String::as_str)).collect();
    feeds.sort_unstable();
    feeds.dedup();
    assert_eq!(feeds, ["F120.", "F2000."], "{p}");
    // The solved section: G93 G31 with A and B, the brakes released before it and set after.
    let first = b.iter().position(|w| head(w, &["G93", "G31"])).unwrap_or_else(|| panic!("no G93 G31:\n{p}"));
    let last = b.iter().rposition(|w| is(w, "G31") && num(w, 'B').is_some()).expect("a solved G31");
    assert!(b[first - 2] == ["M11"] && b[first - 1] == ["M13"], "{p}");
    assert!(b[last + 1] == ["G94"] && b[last + 2] == ["M10"] && b[last + 3] == ["M12"], "{p}");
    assert!(b[first..=last].iter().all(|w| is(w, "G31") && num(w, 'A').is_some() && is(w, "M78")), "{p}");
    // On once, before the first G31; off once, after the last and before the home.
    assert_eq!((count(&b, &["G65", "P9832"]), count(&b, &["G65", "P9833"])), (1, 1), "{p}");
    let at = |h: &[&str]| b.iter().position(|w| head(w, h)).unwrap_or_else(|| panic!("{h:?}:\n{p}"));
    let g31_at: Vec<usize> = b.iter().enumerate().filter(|(_, w)| is(w, "G31")).map(|(i, _)| i).collect();
    assert!(at(&["G65", "P9832"]) < g31_at[0] && at(&["G65", "P9833"]) > g31_at[g31_at.len() - 1], "{p}");
    assert!(at(&["G65", "P9833"]) < at(&["G91", "G28"]), "{p}");
}

#[test]
fn off_is_the_default_and_posts_as_before() {
    let unset = post(&chain(), json!({})).expect("posts");
    let off = post(&chain(), json!({ "probeArmedMoves": "off", "probeLinkSections": false })).expect("posts");
    assert_eq!(unset, off);
    // Every operation lifts and indexes, and each stop switches the probe on and off.
    let b = blocks(&unset);
    assert_eq!(count(&b, &["G53", "G0"]), 4, "{unset}");
    assert_eq!((count(&b, &["G65", "P9832"]), count(&b, &["G65", "P9833"])), (3, 3), "{unset}");
    assert!(count(&b, &["G93", "G1"]) == 1 && !b.iter().any(|w| w.iter().any(|t| t == "G31") && num(w, 'A').is_some()), "{unset}");
}

#[test]
fn armed_refuses_what_it_cannot_guard() {
    let err = |text: &str, extra: Value| post(text, extra).expect_err("refused");
    let e = err(&chain(), json!({ "probeArmedMoves": "g93" }));
    assert!(e.contains("probeArmedFeed"), "{e}");
    let e = err(&chain(), json!({ "probeArmedMoves": "g94", "probeArmedFeed": 2000 }));
    assert!(e.contains("probeArmedMoves") && e.contains("g94"), "{e}");
    let arc = format!(
        "; HSMW-CNC v1\n{}SECTION\nRapid X 10000 Y 0 Z 30000\nArc CCW X 0 Y 10000 Z 30000 F 120000 I 0 J 0\nENDSECTION\n",
        op("Arc")
    );
    let e = err(&arc, json!({ "probeArmedMoves": "g93", "probeArmedFeed": 2000 }));
    assert!(e.contains("an arc"), "{e}");
}

#[test]
fn linked_a_probe_operation_where_the_last_ended_runs_on_with_the_probe_on() {
    let p = post(&chain(), json!({ "probeLinkSections": true })).expect("posts");
    let b = blocks(&p);
    // Lifted once to start the run and once where it breaks; the probe on and off once for each run.
    assert_eq!(count(&b, &["G53", "G0"]), 2, "{p}");
    assert_eq!((count(&b, &["G65", "P9832"]), count(&b, &["G65", "P9833"])), (2, 2), "{p}");
    let moves = |s: &[&str]| s.iter().filter(|l| l.starts_with("G0 ") || l.starts_with("G53") || l.starts_with("G65")).count();
    // The turn starts at the touch's end on the table the touch left: straight into G93.
    let t = section(&p, "Turn");
    assert!(moves(&t) == 0 && t.iter().any(|l| l.starts_with("G93 G1")), "{t:#?}");
    // The touch where the turn ended: no lift, no index, no move to its first point.
    let s = section(&p, "Probe2");
    assert!(moves(&s) == 0 && s.iter().filter(|l| l.starts_with("G31")).count() == 3, "{s:#?}");
    // A touch somewhere else: the probe off, the lift and the index, then on again for its touch.
    let s = section(&p, "Probe3");
    let at = |h: &str| s.iter().position(|l| l.starts_with(h)).unwrap_or_else(|| panic!("{h}: {s:#?}"));
    assert!(at("G65 P9833") < at("G53 G0 Z") && at("G53 G0 Z") < at("G0 A0. B0.") && at("G0 A0. B0.") < at("G65 P9832"), "{s:#?}");
}

#[test]
fn linked_never_runs_on_from_a_back_off_whose_start_is_where_the_stylus_tripped() {
    // #5629: the touch is expected at Z18, but the trip check accepts a trip 0.5 mm off (Z17.75 say), and the
    // back-off is +2 from there (Z19.75). With no protected move after it, the tool's Z is not known: the turn
    // planned from Z20 must lift, index and move to its first point, not run on.
    let first = stop("Probe1", 10, 5).replace("GUARD 10000 5000 30000 F 120000\n", "");
    let next = turn("Turn", &[[0, 20, -90], [0, 0, 0]]).replace("Z 30000", "Z 20000");
    let p = post(&format!("; HSMW-CNC v1\n{first}{next}"), json!({ "probeLinkSections": true })).expect("posts");
    let t = section(&p, "Turn");
    let at = |h: &str| t.iter().position(|l| l.starts_with(h)).unwrap_or_else(|| panic!("{h}: {t:#?}"));
    assert!(at("G53 G0 Z") < at("G93 G1"), "{t:#?}");
    // The run ends at the touch-probe operation: the probe goes off before the turn's operation starts.
    let b = blocks(&p);
    assert_eq!((count(&b, &["G65", "P9832"]), count(&b, &["G65", "P9833"])), (1, 1), "{p}");
    let off = p.find("G65 P9833").expect("probe off");
    assert!(off < p.find("(OPERATION: Turn ").expect("turn"), "{p}");
}

#[test]
fn linked_a_touch_after_a_turn_that_leaves_the_platter_turned_indexes_first() {
    // Back upright at C-90 the platter stays turned, so the upright touch at B0 is not where the turn ended.
    let text = format!("; HSMW-CNC v1\n{}{}{}", stop("Probe1", 10, 5), turn("Turn", &[[0, 20, -90], [0, 0, -90]]), stop("Probe2", 10, 5));
    let p = post(&text, json!({ "probeLinkSections": true })).expect("posts");
    let s = section(&p, "Probe2");
    let at = |h: &str| s.iter().position(|l| l.starts_with(h)).unwrap_or_else(|| panic!("{h}: {s:#?}"));
    assert!(at("G65 P9833") < at("G53 G0 Z") && at("G53 G0 Z") < at("G0 A0. B0.") && at("G0 A0. B0.") < at("G65 P9832"), "{s:#?}");
}

#[test]
fn linked_an_upright_operation_after_a_turn_to_b360_stays_at_b360() {
    let mut sweep: Vec<[i64; 3]> = (0..=8).map(|k| [0, 10, -90 + 45 * k]).collect();
    sweep.push([0, 0, 360]); // upright, a stated C turns the platter: C360 is the whole turn
    let text = format!("; HSMW-CNC v1\n{}{}{}", stop("Probe1", 10, 5), turn("Round", &sweep), stop("Probe2", 10, 5));
    let off = post(&text, json!({})).expect("posts");
    let on = post(&text, json!({ "probeLinkSections": true })).expect("posts");
    let b = blocks(&on);
    let last = b.iter().rev().find(|w| w.iter().any(|t| t == "G1") && num(w, 'B').is_some()).and_then(|w| num(w, 'B')).expect("a solved B");
    assert!((last.abs() - 360.0).abs() < 1e-9, "the turn ends at B{last}:\n{on}");
    // Off, the upright touch indexes to B0: a whole turn back. Linked, it runs on at B360.
    assert!(section(&off, "Probe2").contains(&"G0 A0. B0."), "{off}");
    let s = section(&on, "Probe2");
    let home = s.iter().position(|l| l.starts_with("G91 G28")).unwrap_or(s.len());
    assert!(!s[..home].iter().any(|l| l.starts_with("G0 ") || l.starts_with("G53")), "{on}");
}

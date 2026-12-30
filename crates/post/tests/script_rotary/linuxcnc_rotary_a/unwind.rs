//! The unwind inside an operation: rings that turn A the same way stay
//! inside a stated travel, each unwind at the safe Z after a rapid,
//! and the cut in the part is the one of an A with room for every turn.
//!
//! Provenance: original record streams over our own machine files and
//! post. No vendor material.
//!
//! Gate map (M4.4): covers assets/posts/linuxcnc.cps,
//! assets/machines/linuxcnc-4axis.mch, camcraft_post::post::engine.

use super::refusals::{four_with, refused, TRAVEL};
use super::{on, post, section, words, POST};
use camcraft_post::cl::MoveKind;
use camcraft_post::post::{cnc, engine};
use serde_json::json;

/// `n` whole-turn rings on a 10 mm radius, 1 mm apart, turning A by `way`
/// (1 or -1). `lift`: linked as Rotary Contour links them, a feed out to a
/// 30 mm radius, one rapid across and a feed in; else by a feed in the cut.
fn rings(n: usize, way: f64, lift: bool) -> String {
    let mut moves = vec![on(MoveKind::Rapid, 0.0, 30.0, 0.0), on(MoveKind::Feed, 0.0, 10.0, 0.0)];
    for i in 0..n {
        let x = i as f64;
        for k in 1..=36 {
            moves.push(on(MoveKind::Feed, x, 10.0, way * 10.0 * k as f64));
        }
        if lift {
            moves.push(on(MoveKind::Feed, x, 30.0, 0.0));
            moves.push(on(MoveKind::Rapid, x + 1.0, 30.0, 0.0));
        }
        moves.push(on(MoveKind::Feed, x + 1.0, 10.0, 0.0));
    }
    cnc::serialize(&section("Rings", moves))
}

fn travel(lo: f64, hi: f64) -> serde_json::Value {
    four_with(TRAVEL, &format!(r#""travel": {{ "min": {lo:.1}, "max": {hi:.1} }}"#))
}

/// Every feed of a program as X Y Z and A inside one turn, read as a control
/// reads modal words, and the largest A turned with Z off the safe height by
/// one rapid.
fn cuts(program: &str) -> (Vec<[f64; 4]>, f64) {
    let (mut at, mut out, mut safe, mut turned) = ([0.0_f64; 4], Vec::new(), false, 0.0_f64);
    for line in program.lines().filter(|l| !l.starts_with('(')) {
        let w: Vec<&str> = line.split_whitespace().collect();
        if w.contains(&"G53") {
            safe = true;
            continue;
        }
        let before = at;
        for (i, letter) in ['X', 'Y', 'Z', 'A'].into_iter().enumerate() {
            if let Some(v) = w.iter().find_map(|s| s.strip_prefix(letter)).and_then(|v| v.parse().ok()) {
                at[i] = v;
                safe &= letter != 'Z';
            }
        }
        if w.contains(&"G0") && !safe {
            turned = turned.max((at[3] - before[3]).abs());
        }
        if w.contains(&"G1") {
            out.push([at[0], at[1], at[2], (at[3].rem_euclid(360.0) * 1e3).round() / 1e3 % 360.0]);
        }
    }
    (out, turned)
}

#[test]
fn rings_past_the_travel_unwind_at_the_safe_z_and_cut_the_same_part() {
    for way in [1.0, -1.0] {
        let wide = post(&travel(-36000.0, 36000.0), &rings(12, way, true));
        let tight = post(&travel(-720.0, 720.0), &rings(12, way, true));
        assert!(wide.warnings.is_empty() && tight.warnings.is_empty(), "{:?} {:?}", wide.warnings, tight.warnings);
        let a: Vec<f64> = words(&tight.program, 'A').iter().filter_map(|w| w[1..].parse().ok()).collect();
        assert!(a.iter().all(|a| a.abs() <= 720.0), "{a:?}");
        assert!(words(&wide.program, 'A').iter().any(|w| w[1..].parse::<f64>().is_ok_and(|a| a.abs() == 4320.0)));
        let ((want, _), (got, turned)) = (cuts(&wide.program), cuts(&tight.program));
        assert_eq!(want, got);
        assert!(turned < 1e-9, "a rapid turned A by {turned} below the safe Z");
    }
}

#[test]
fn the_unwind_goes_up_turns_and_comes_back_down_the_same_line() {
    let out = post(&travel(-720.0, 720.0), &rings(3, 1.0, true));
    let lines: Vec<&str> = out.program.lines().collect();
    let up = lines.iter().rposition(|l| *l == "G0 A0").expect("the unwind");
    assert_eq!(lines[up - 2..up + 4], ["G0 X2 Y0 Z30", "G53 G0 Z0", "G0 A0", "G0 X2 Y0", "G0 Z30", "G1 X2 Y0 Z10 F600"], "{}", out.program);
}

#[test]
fn inside_half_of_the_travel_nothing_unwinds() {
    let out = post(&travel(-3600.0, 3600.0), &rings(4, 1.0, true));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(words(&out.program, 'A').iter().filter(|w| *w == "A0").count(), 1, "{}", out.program);
}

#[test]
fn a_tool_that_stays_in_the_cut_or_has_no_safe_z_is_still_refused() {
    refused(&post(&travel(-720.0, 720.0), &rings(4, 1.0, false)), "A730 in operation Rings is beyond the A axis travel -720..720 degrees");
    let none = json!({"Units": "mm", "retractMode": "none"});
    let out = engine::run_with(POST, &travel(-720.0, 720.0), &rings(4, 1.0, true), &none).expect("the post runs");
    assert!(!out.warnings.is_empty(), "{}", out.program);
}

/// An indexed section holds one A: far from the middle of the travel it is
/// still not unwound, for no move of it turns A.
#[test]
fn an_indexed_section_is_not_unwound() {
    let held = |x: f64, r: f64, kind| on(kind, x, r, 10.0);
    let moves = vec![
        held(0.0, 30.0, MoveKind::Rapid),
        held(0.0, 10.0, MoveKind::Feed),
        held(5.0, 10.0, MoveKind::Feed),
        held(5.0, 30.0, MoveKind::Feed),
        held(6.0, 30.0, MoveKind::Rapid),
        held(6.0, 10.0, MoveKind::Feed),
    ];
    let out = post(&travel(0.0, 720.0), &cnc::serialize(&section("Held", moves)));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(words(&out.program, 'A'), ["A10"], "{}", out.program);
}

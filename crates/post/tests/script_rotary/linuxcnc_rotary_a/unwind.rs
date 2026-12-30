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
use super::{mirrored, on, post, section, words, FOUR, POST};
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

/// `n` rings from the angle `from`, linked by a rapid; the feed back in
/// turns A by `lead` more.
fn rings_from(from: f64, n: usize, lead: f64) -> String {
    let mut moves = vec![on(MoveKind::Rapid, 0.0, 30.0, from), on(MoveKind::Feed, 0.0, 10.0, from)];
    let mut a = from;
    for i in 0..n {
        let x = i as f64;
        for _ in 0..36 {
            a += 10.0;
            moves.push(on(MoveKind::Feed, x, 10.0, a));
        }
        moves.push(on(MoveKind::Feed, x, 30.0, a));
        moves.push(on(MoveKind::Rapid, x + 1.0, 30.0, a));
        a += lead;
        moves.push(on(MoveKind::Feed, x + 1.0, 10.0, a));
    }
    cnc::serialize(&section("Rings", moves))
}

/// Each unwind of a program: X Y Z before the lift are X Y Z after the
/// way back down, and A turned whole turns. Returns how many there are.
fn unwinds(program: &str, lift: &str) -> usize {
    let lines: Vec<&str> = program.lines().filter(|l| !l.starts_with('(')).collect();
    let word = |l: &str, c: char| l.split_whitespace().find_map(|w| w.strip_prefix(c)).and_then(|v| v.parse::<f64>().ok());
    let (mut at, mut n, mut i) = ([0.0_f64; 4], 0, 0);
    while i < lines.len() {
        if lines[i] == lift {
            let k = if lines[i + 1] == "G90" { i + 2 } else { i + 1 };
            let a = lines[k].strip_prefix("G0 A").and_then(|v| v.parse::<f64>().ok());
            // The first index of a section goes up and turns A too: it is no unwind.
            if let Some(a) = a.filter(|a| (a - at[3]).abs() >= 180.0) {
                let turns = (a - at[3]) / 360.0;
                assert!((turns - turns.round()).abs() < 1e-9, "A{} to A{a}", at[3]);
                let back = [word(lines[k + 1], 'X'), word(lines[k + 1], 'Y'), word(lines[k + 2], 'Z')];
                assert_eq!(back, [Some(at[0]), Some(at[1]), Some(at[2])], "line {k}\n{program}");
                assert!(lines[k + 1].starts_with("G0 X") && lines[k + 2].starts_with("G0 Z"), "{program}");
                at[3] = a;
                n += 1;
                i = k + 3;
                continue;
            }
        }
        if !lines[i].contains("G53") && !lines[i].contains("G91") {
            for (j, c) in ['X', 'Y', 'Z', 'A'].into_iter().enumerate() {
                if let Some(v) = word(lines[i], c) {
                    at[j] = v;
                }
            }
        }
        i += 1;
    }
    n
}

#[test]
fn a_travel_with_its_middle_off_zero_unwinds_while_a_whole_turn_still_fits() {
    for (lo, hi, way) in [(-100.0, 620.0, 1.0), (0.0, 540.0, 1.0), (-620.0, 100.0, -1.0)] {
        let wide = post(&travel(-36000.0, 36000.0), &rings(5, way, true));
        let tight = post(&travel(lo, hi), &rings(5, way, true));
        assert!(tight.warnings.is_empty(), "{lo}..{hi}: {:?}", tight.warnings);
        let a: Vec<f64> = words(&tight.program, 'A').iter().filter_map(|w| w[1..].parse().ok()).collect();
        assert!(a.iter().all(|a| (lo..=hi).contains(a)), "{lo}..{hi}: {a:?}");
        assert_eq!(cuts(&wide.program).0, cuts(&tight.program).0, "{lo}..{hi}");
        assert_eq!(unwinds(&tight.program, "G53 G0 Z0"), 5, "{}", tight.program);
    }
}

/// The 4-axis machine with its A axis about -X: the A word is minus the tool angle.
fn about_minus_x(lo: f64, hi: f64) -> serde_json::Value {
    let text = FOUR.replace(TRAVEL, &format!(r#""travel": {{ "min": {lo:.1}, "max": {hi:.1} }}"#));
    assert!(text.contains(r#""axis": [1.0, 0.0, 0.0]"#));
    mirrored(&text.replace(r#""axis": [1.0, 0.0, 0.0]"#, r#""axis": [-1.0, 0.0, 0.0]"#))
}

#[test]
fn an_a_axis_about_minus_x_unwinds_its_own_word() {
    for way in [1.0, -1.0] {
        let (wide, tight) =
            (post(&about_minus_x(-36000.0, 36000.0), &rings(12, way, true)), post(&about_minus_x(-720.0, 720.0), &rings(12, way, true)));
        assert!(wide.warnings.is_empty() && tight.warnings.is_empty(), "{:?} {:?}", wide.warnings, tight.warnings);
        assert!(words(&wide.program, 'A').iter().any(|w| w[1..].parse::<f64>().is_ok_and(|a| a == -way * 4320.0)), "{}", wide.program);
        assert!(words(&tight.program, 'A').iter().all(|w| w[1..].parse::<f64>().is_ok_and(|a| a.abs() <= 720.0)));
        assert_eq!(cuts(&wide.program).0, cuts(&tight.program).0);
        assert!(unwinds(&tight.program, "G53 G0 Z0") >= 5, "{}", tight.program);
    }
}

#[test]
fn an_inch_program_unwinds_in_degrees_and_comes_back_to_its_inch_point() {
    let inch = json!({"Units": "inch"});
    let run = |lo: f64, hi: f64| engine::run_with(POST, &travel(lo, hi), &rings(12, 1.0, true), &inch).expect("the post runs");
    let (wide, tight) = (run(-36000.0, 36000.0), run(-720.0, 720.0));
    assert!(wide.warnings.is_empty() && tight.warnings.is_empty(), "{:?} {:?}", wide.warnings, tight.warnings);
    assert!(tight.program.lines().any(|l| l.split_whitespace().any(|w| w == "G20")), "{}", tight.program);
    assert!(words(&tight.program, 'A').iter().all(|w| w[1..].parse::<f64>().is_ok_and(|a| a.abs() <= 720.0)));
    assert_eq!(cuts(&wide.program).0, cuts(&tight.program).0);
    assert!(unwinds(&tight.program, "G53 G0 Z0") >= 5, "{}", tight.program);
}

#[test]
fn the_g28_and_g30_retracts_go_up_and_the_way_back_is_absolute() {
    for (mode, lift) in [("g28", "G91 G28 Z0"), ("g30", "G91 G30 Z0")] {
        let opts = json!({"Units": "mm", "retractMode": mode});
        let out = engine::run_with(POST, &travel(-720.0, 720.0), &rings(3, 1.0, true), &opts).expect("the post runs");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let lines: Vec<&str> = out.program.lines().collect();
        let up = lines.iter().rposition(|l| *l == "G0 A0").expect("the unwind");
        assert_eq!(lines[up - 3..up + 4], ["G0 X2 Y0 Z30", lift, "G90", "G0 A0", "G0 X2 Y0", "G0 Z30", "G1 X2 Y0 Z10 F600"], "{}", out.program);
    }
}

#[test]
fn an_unwind_off_a_whole_turn_keeps_the_turned_point_and_the_turning_feed_after_it() {
    type Machine = fn(f64, f64) -> serde_json::Value;
    for mch in [travel as Machine, about_minus_x as Machine] {
        let (wide, tight) = (post(&mch(-36000.0, 36000.0), &rings_from(30.0, 6, 10.0)), post(&mch(-720.0, 720.0), &rings_from(30.0, 6, 10.0)));
        assert!(wide.warnings.is_empty() && tight.warnings.is_empty(), "{:?} {:?}", wide.warnings, tight.warnings);
        assert!(words(&tight.program, 'A').iter().all(|w| w[1..].parse::<f64>().is_ok_and(|a| a.abs() <= 720.0)));
        let ((want, _), (got, turned)) = (cuts(&wide.program), cuts(&tight.program));
        assert_eq!(want.len(), got.len());
        for (w, g) in want.iter().zip(&got) {
            assert!((0..3).all(|i| (w[i] - g[i]).abs() < 1e-9) && (w[3] - g[3]).abs() < 2e-3, "{w:?} {g:?}");
        }
        assert!(turned < 10.0 + 1e-9, "a rapid turned A by {turned} below the safe Z");
        assert!(unwinds(&tight.program, "G53 G0 Z0") >= 2, "{}", tight.program);
        assert!(tight.program.lines().any(|l| l.starts_with("G93 G1") && l.contains(" A")), "{}", tight.program);
    }
}

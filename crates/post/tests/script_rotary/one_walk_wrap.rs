//! THE one walk on a multi-turn A wrap (#5013, the review of e96edce6e):
//! a helix of 3 turns about X at R25, 10 deg for each feed, on the
//! shipped `doosan-dnm.mch` (A about X, no B). With its own stroke
//! (A -360000..360000) the walk counts A on past 630 and below -450 -
//! no turn back and no B swing - and Fanuc and Doosan post it clean.
//! With A -360..360 the wrap reaches the end of the stroke inside the
//! cut: the only in-stroke branch is a whole turn back in one feed, so
//! the record, the machine check and both posts refuse it by name.
//!
//! Provenance: RS-274 modal rotary words; the branch law is
//! `cl::pose`'s own. Gate map: covers `cl::pose::nearest_letters_in_travel`,
//! `cl::pose::turn_backs`, post::dump, the machine check, and
//! assets/posts/fanuc.cps and doosan-dnm.cps.

use camcraft_post::cl::{Move, MoveKind, Toolpath, angles_to_axis};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::{Machine, MachineCheck, parse_mch};
use camcraft_post::post::{cnc, engine, machine};
use serde_json::json;

use super::one_walk_letters::{dump_of, letters_of};

const DOOSAN: &str = include_str!("../../../../assets/machines/doosan-dnm.mch");
const POSTS: [(&str, &str); 2] = [
    ("fanuc", include_str!("../../../../assets/posts/fanuc.cps")),
    ("doosan-dnm", include_str!("../../../../assets/posts/doosan-dnm.cps")),
];

/// The shipped machine, its A stroke stated as `a` (None: as shipped).
fn doosan(a: Option<(f64, f64)>) -> Machine {
    let text = match a {
        None => DOOSAN.to_owned(),
        Some((lo, hi)) => {
            let shipped = r#""travel": { "min": -360000.0, "max": 360000.0 }"#;
            assert!(DOOSAN.contains(shipped), "the shipped A stroke");
            DOOSAN.replace(shipped, &format!(r#""travel": {{ "min": {lo:.1}, "max": {hi:.1} }}"#))
        }
    };
    parse_mch(&text).expect("the Doosan machine parses")
}

/// An upright rapid down to the bar, then `turns` turns of a helix about
/// X at R25, `sign` * 10 deg for each feed (the review's probe): the
/// tool stands radial, `kind` names the feeds' move kind.
fn helix(sign: f64, turns: usize, kind: MoveKind) -> Toolpath {
    let tip = |k: usize| {
        let ax = angles_to_axis([sign * 10.0 * k as f64, 0.0, 0.0]).expect("a direction");
        (Point3 { x: 0.028 * k as f64, y: 25.0 * ax[1], z: 25.0 * ax[2] }, ax)
    };
    let mut moves =
        vec![Move::new(MoveKind::Rapid, Point3 { x: 0.0, y: 0.0, z: 60.0 }, tip(0).0, None).with_axis([0.0, 0.0, 1.0])];
    for k in 1..=36 * turns {
        let feed = (kind != MoveKind::Rapid).then_some(400.0);
        moves.push(Move::new(kind, tip(k - 1).0, tip(k).0, feed).with_axis(tip(k).1));
    }
    Toolpath::new(moves)
}

fn warns(records: &[cnc::Record]) -> Vec<String> {
    records
        .iter()
        .filter_map(|r| match r {
            cnc::Record::Warn { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn post(cps: &str, m: &Machine, records: &[cnc::Record]) -> engine::PostOutput {
    engine::run_with(cps, &machine::mirror(m), &cnc::serialize(records), &json!({"Units": "mm"})).expect("the post runs")
}

/// The A words of a program, in order.
fn a_words(program: &str) -> Vec<f64> {
    program
        .lines()
        .filter(|l| !l.starts_with('('))
        .flat_map(str::split_whitespace)
        .filter_map(|w| w.strip_prefix('A').and_then(|a| a.parse().ok()))
        .collect()
}

#[test]
fn a_wrap_counts_a_on_past_630_and_below_minus_450() {
    let m = doosan(None);
    for sign in [1.0, -1.0] {
        let t = helix(sign, 3, MoveKind::Feed);
        let records = dump_of(&t, "Wrap", m.rotary_travel());
        let read = letters_of(&records);
        assert_eq!(read.len(), t.moves.len(), "one lettered record per move");
        for (k, q) in read.iter().enumerate() {
            let want = sign * 10.0 * k as f64;
            assert!(
                (q[0] - want).abs() < 1e-9 && q[1] == 0.0,
                "sign {sign}, move {k}: A counts on to {want}, B stays 0 - read {q:?}"
            );
        }
        assert!(warns(&records).is_empty(), "{:?}", warns(&records));
        let mut check = MachineCheck::default();
        check.check_path(&m, None, &t, [0.0; 3], [false; 3], true);
        assert!(check.problems.is_empty(), "sign {sign}: {:?}", check.problems);
        for (name, cps) in POSTS {
            let out = post(cps, &m, &records);
            // No refusal of the wrap: neither a B the machine lacks (the
            // B swing at A630 before the walk counted from the held
            // letters) nor a turn back. Doosan's clamp-code note is not
            // about the wrap.
            assert!(
                !out.warnings.iter().any(|w| w.contains("tilted move") || w.contains("far branch")),
                "{name}, sign {sign}: {:?}",
                out.warnings
            );
            // The cut's A words, up to the end of the wrap (the program's
            // own return home follows it).
            let a = a_words(&out.program);
            let end = a.iter().position(|v| *v == sign * 1080.0).unwrap_or(a.len());
            assert!(end < a.len(), "{name}: the wrap reaches A{}: {a:?}", sign * 1080.0);
            assert!(a[..=end].windows(2).all(|w| (w[1] - w[0]).abs() <= 10.0 + 1e-6), "{name}: no turn back: {a:?}");
        }
    }
}

#[test]
fn a_wrap_past_the_a_stroke_is_refused_inside_the_cut() {
    let m = doosan(Some((-360.0, 360.0)));
    let t = helix(1.0, 3, MoveKind::Feed);
    let records = dump_of(&t, "Wrap", m.rotary_travel());
    // The walk keeps the in-stroke branch A10 at move 37 (and 73): one
    // whole turn back inside a feed. The record names it.
    let read = letters_of(&records);
    assert_eq!(read[36][0], 360.0, "{:?}", read[36]);
    assert!((read[37][0] - 10.0).abs() < 1e-9, "{:?}", read[37]);
    let named = |text: &str, i: usize| text.contains(&format!("move {i} takes the far branch inside a cut"));
    let w = warns(&records);
    assert!(
        w.iter().any(|s| named(s, 37) && s.contains("A360.000 to A10.000") && s.contains("A370.000")),
        "the record refuses move 37 by name: {w:?}"
    );
    assert!(w.iter().any(|s| named(s, 73)), "and the second wrap: {w:?}");
    let mut check = MachineCheck::default();
    check.check_path(&m, None, &t, [0.0; 3], [false; 3], true);
    assert!(check.problems.iter().any(|s| named(s, 37)), "the check refuses move 37: {:?}", check.problems);
    assert!(check.problems.iter().any(|s| named(s, 73)), "and move 73: {:?}", check.problems);
    for (name, cps) in POSTS {
        let out = post(cps, &m, &records);
        assert!(out.warnings.iter().any(|s| named(s, 37)), "{name} refuses the wrap: {:?}", out.warnings);
    }
}

#[test]
fn a_rapid_keeps_the_in_stroke_turn() {
    // The same wrap as rapids: a stated rapid turns clear of the part,
    // so the in-stroke branch stands and nothing is refused for it.
    let m = doosan(Some((-360.0, 360.0)));
    let t = helix(1.0, 3, MoveKind::Rapid);
    let records = dump_of(&t, "Wrap", m.rotary_travel());
    assert!((letters_of(&records)[37][0] - 10.0).abs() < 1e-9);
    assert!(warns(&records).is_empty(), "{:?}", warns(&records));
    let mut check = MachineCheck::default();
    check.check_path(&m, None, &t, [0.0; 3], [false; 3], true);
    assert!(!check.problems.iter().any(|s| s.contains("far branch")), "{:?}", check.problems);
}

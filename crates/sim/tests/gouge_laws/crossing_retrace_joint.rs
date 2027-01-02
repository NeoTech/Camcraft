//! #8773: the crossing law (a) retrace shortcut over a bent joint where
//! the joint vertices stand under `VERTEX_SNAP_SHARE * chord_tol` apart
//! and both far points match within `CROSSING_TOUCH` on contiguous
//! straight flat `Feed` walks at the exact same Z. Split from
//! `crossing_joint.rs` to keep both modules well under 400 lines.
//!
//! Gate map (#8773): covers camcraft_sim::verify (crossing).
//!
//! Provenance: the orientation predicate (O'Rourke, "Computational
//! Geometry in C") the law already cites; our own fixtures (a reduced
//! path, no part data).

use camcraft_sim::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{crossed_pairs, crossed_pairs_all, verify_crossed_pairs, verify_crossed_pairs_all};

const Z: f64 = -21.25;
/// The gouge tolerance the pairs are read at (the operation layer's).
const TOL: f64 = 0.01;
const ORIGINS: [P; 3] = [(0.0, 0.0), (-40.671829, -39.631244), (1000.0, -500.0)];

type P = (f64, f64);

fn feed(a: P, za: f64, b: P, zb: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, za), Point3::new(b.0, b.1, zb), Some(1200.0))
}

fn flat(a: P, b: P) -> Move {
    feed(a, Z, b, Z)
}

fn add(p: P, d: P) -> P {
    (p.0 + d.0, p.1 + d.1)
}

/// Both readings of the verifier's law agree and give these pairs.
fn pairs(t: &Toolpath) -> Vec<[usize; 2]> {
    let all = verify_crossed_pairs_all(t, TOL);
    assert_eq!(verify_crossed_pairs(t, TOL), all, "bucketed == all-pairs");
    all
}

/// Both readings of the exact law the generators check by.
fn exact_pairs(t: &Toolpath) -> Vec<[usize; 2]> {
    let all = crossed_pairs_all(t, TOL);
    assert_eq!(crossed_pairs(t, TOL), all, "bucketed == all-pairs");
    all
}

/// The exact-sign predicate, to show a fixture is on its knife edge.
fn exact(a0: P, a1: P, b0: P, b1: P) -> bool {
    let o = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let (oa, ob, oc, od) = (o(a0, a1, b0), o(a0, a1, b1), o(b0, b1, a0), o(b0, b1, a1));
    oa != 0.0 && ob != 0.0 && oc != 0.0 && od != 0.0 && (oa > 0.0) != (ob > 0.0) && (oc > 0.0) != (od > 0.0)
}

/// An XY arc from `a` to `b` at `z` with signed bulge sagitta `sag`
/// (positive bulges to the left of `a -> b`).
fn xy_arc(a: P, b: P, z: f64, sag: f64) -> Move {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    let half = 0.5 * len;
    let abs_sag = sag.abs();
    let r = (half * half + abs_sag * abs_sag) / (2.0 * abs_sag);
    let d = r - abs_sag;
    let (nx, ny) = (-dy / len, dx / len);
    let sign = if sag >= 0.0 { 1.0 } else { -1.0 };
    let center = Point2::new(0.5 * (a.0 + b.0) - sign * d * nx, 0.5 * (a.1 + b.1) - sign * d * ny);
    let mut m = feed(a, z, b, z);
    m.arc = Some(ArcMove { center, ccw: sag < 0.0, plane: ArcPlane::Xy });
    m
}

/// #8773: a 3D Pocket Adaptive retrace across a bent joint (moves 19/20
/// and 75/76 of the prism repro) where the joint stands 0.11 um apart
/// and both far points match within `CROSSING_TOUCH`.
fn retrace_prism(shift_q: P, shift_far: P, reverse: bool) -> (Toolpath, [P; 4]) {
    let p = (-2.976163, -1.782692);
    let u = (-3.023617, -1.478967);
    let w = (-2.965847, -1.837057);
    let q = add(p, shift_q);
    let (v, x) = (add(w, shift_far), u);
    let leg_b = if reverse { vec![flat(x, q), flat(q, v)] } else { vec![flat(v, q), flat(q, x)] };
    let moves = [flat(w, p), flat(p, u)].into_iter().chain(leg_b).collect();
    (Toolpath { moves, ..Toolpath::default() }, [p, u, q, v])
}

#[test]
fn a_retrace_joint_under_a_micron_apart_does_not_warn() {
    // Exact #8773 prism offset (-0.000021, +0.000111) ~ 0.113 um.
    let prism_off = (-0.000021, 0.000111);
    for reverse in [true, false] {
        for shift_far in [(0.0, 0.0), (5e-10, 0.0)] {
            let (t, [a0, a1, b0, b1]) = retrace_prism(prism_off, shift_far, reverse);
            let pair = if reverse { [1, 3] } else { [1, 2] };
            assert!(exact(a0, a1, b0, b1), "reverse={reverse} far={shift_far:?}: fixture must cross");
            assert!(exact_pairs(&t).contains(&pair), "reverse={reverse} far={shift_far:?}: generator keeps exact");
            assert_eq!(pairs(&t), Vec::<[usize; 2]>::new(), "reverse={reverse} far={shift_far:?}");
        }
    }
    // Same law away from the origin, with a ~0.51 um joint offset.
    for o in ORIGINS {
        let p = o;
        let u = add(o, (1.0, 0.0));
        let w = add(o, (-0.2, -0.2));
        let q = add(o, (0.0005, 0.0001));
        let t = Toolpath { moves: vec![flat(w, p), flat(p, u), flat(u, q), flat(q, w)], ..Toolpath::default() };
        assert!(exact(p, u, q, w), "{o:?}: fixture must cross");
        assert!(exact_pairs(&t).contains(&[1, 3]), "{o:?}: generator keeps exact");
        assert_eq!(pairs(&t), Vec::<[usize; 2]>::new(), "{o:?}");
    }
}

#[test]
fn a_retrace_guard_keeps_exact_reading_when_far_point_reach_or_walk_breaks() {
    let prism_off = (-0.000021, 0.000111);
    // Far point offset by 0.3 um (under snap, over CROSSING_TOUCH): must keep warning.
    // (Also 2 nm, just over CROSSING_TOUCH.)
    for dx in [2e-9, 0.0003] {
        let (t, [a0, a1, b0, b1]) = retrace_prism(prism_off, (dx, 0.0), true);
        assert!(exact(a0, a1, b0, b1), "dx={dx}: fixture must cross");
        assert!(pairs(&t).contains(&[1, 3]), "dx={dx}: far point mismatch must keep warning");
    }
    // Joint 1.5 um apart (over snap = 1 um): must keep warning even with exact far points.
    let (t, _) = retrace_prism((-0.00028, 0.00148), (0.0, 0.0), true);
    assert!(exact_pairs(&t).contains(&[1, 3]), "past-snap fixture must cross");
    assert!(pairs(&t).contains(&[1, 3]), "joint past snap must keep warning");
    // Missing joined walk past the joint end: must keep warning.
    let (t, _) = retrace_prism(prism_off, (0.0, 0.0), true);
    let lone = Toolpath { moves: vec![t.moves[1], t.moves[3]], ..Toolpath::default() };
    assert_eq!(pairs(&lone), vec![[0, 1]], "no joined walk must keep warning");
    // Ray shorter than 2 * snap (~1.83 um from midpoint m): must keep warning.
    let p = (0.0, 0.0);
    let u = (1.0, 0.0);
    let w = (-0.0015, -0.0005);
    let q = (0.0005, 0.0001);
    let short = Toolpath { moves: vec![flat(w, p), flat(p, u), flat(u, q), flat(q, w)], ..Toolpath::default() };
    assert!(exact_pairs(&short).contains(&[1, 3]), "short-ray fixture must cross");
    assert!(pairs(&short).contains(&[1, 3]), "short ray must keep warning");
}

/// Pre-read #8192884131 / NeoTech request on PR #9889: a hairpin whose two ends
/// stand on different Z (across a Plunge or mid-ramp) must stay a finding.
#[test]
fn a_retrace_hairpin_across_a_plunge_or_ramp_still_warns() {
    // 1. Flat hairpin across a Plunge: Move 0 is at Z=0, Move 2/4 cross at Z=-10.
    let plunge = Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, -10.0), Some(300.0));
    let flat_hairpin = Toolpath {
        moves: vec![
            feed((10.0, 0.0005), 0.0, (0.0, 0.0), 0.0),
            plunge,
            feed((0.0, 0.0), -10.0, (10.0, 0.0), -10.0),
            feed((10.0, 0.0), -10.0, (0.0, -0.0005), -10.0),
            feed((0.0, -0.0005), -10.0, (10.0, 0.0005), -10.0),
        ],
        ..Toolpath::default()
    };
    assert!(exact_pairs(&flat_hairpin).contains(&[2, 4]), "plunge hairpin fixture must cross");
    assert!(pairs(&flat_hairpin).contains(&[2, 4]), "hairpin across a plunge must stay a finding");

    // 2. Ramp + hairpin crossing at mid-ramp Z=-5 while Move 0 was at Z=0.
    let ramp_hairpin = Toolpath {
        moves: vec![
            feed((10.0, 0.0005), 0.0, (0.0, 0.0), 0.0),
            feed((0.0, 0.0), 0.0, (10.0, 0.0), -10.0),
            feed((10.0, 0.0), -5.1, (0.0, -0.0005), -5.1),
            feed((0.0, -0.0005), -5.1, (10.0, 0.0005), -4.9),
        ],
        ..Toolpath::default()
    };
    assert!(exact_pairs(&ramp_hairpin).contains(&[1, 3]), "ramp hairpin fixture must cross");
    assert!(pairs(&ramp_hairpin).contains(&[1, 3]), "ramp hairpin at mismatched Z must stay a finding");
}

/// Comment 8294114427 + review SHOULD-FIX 2: a micro-stub (<= CROSSING_TOUCH)
/// between a plunge and a crossing move, a vertical-plane (XZ) arc whose last
/// chord start matches B's far leg, and a vertical `MoveKind::Feed` must all
/// keep the finding.
#[test]
fn a_retrace_hairpin_across_a_stub_vertical_arc_or_vertical_feed_still_warns() {
    // 1. Flat <= 1e-9 mm micro-stub at Z=-10 after a Plunge from Z=0.
    let plunge = Move::new(MoveKind::Plunge, Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, -10.0), Some(300.0));
    let stub_hairpin = Toolpath {
        moves: vec![
            feed((10.0, 0.0005), 0.0, (0.0, 0.0), 0.0),
            plunge,
            feed((0.0, 0.0), -10.0, (5e-10, 0.0), -10.0),
            feed((5e-10, 0.0), -10.0, (10.0, 0.0), -10.0),
            feed((10.0, 0.0), -10.0, (0.0, -0.0005), -10.0),
            feed((0.0, -0.0005), -10.0, (10.0, 0.0005), -10.0),
        ],
        ..Toolpath::default()
    };
    assert!(exact_pairs(&stub_hairpin).contains(&[3, 5]), "micro-stub fixture must cross");
    assert!(pairs(&stub_hairpin).contains(&[3, 5]), "micro-stub across plunge must stay a finding");

    // 2. Vertical-plane XZ arc with from.z == to.z == -10 (arching up to Z=-5).
    // End B's far leg at the XY of the arc's last chord start so `walk_ends`
    // matches the far point and the test genuinely pins the arc guard.
    let mut xz_arc = feed((10.0, 0.0005), -10.0, (0.0, 0.0), -10.0);
    xz_arc.arc = Some(ArcMove { center: Point2::new(5.0, -10.0), ccw: false, plane: ArcPlane::Xz });
    let last_start = xz_arc.chords(TOL).last().expect("xz arc has chords").0;
    let arc_hairpin = Toolpath {
        moves: vec![
            xz_arc,
            feed((0.0, 0.0), -10.0, (10.0, 0.0), -10.0),
            feed((10.0, 0.0), -10.0, (0.0, -0.0005), -10.0),
            feed((0.0, -0.0005), -10.0, (last_start.x, last_start.y), -10.0),
        ],
        ..Toolpath::default()
    };
    assert!(exact_pairs(&arc_hairpin).contains(&[1, 3]), "XZ arc fixture must cross");
    assert!(pairs(&arc_hairpin).contains(&[1, 3]), "XZ arc neighbour must stay a finding");

    // 3. Vertical MoveKind::Feed from Z=0 to Z=-10 (refused by zero XY span).
    let vfeed_hairpin = Toolpath {
        moves: vec![
            feed((10.0, 0.0005), 0.0, (0.0, 0.0), 0.0),
            feed((0.0, 0.0), 0.0, (0.0, 0.0), -10.0),
            feed((0.0, 0.0), -10.0, (10.0, 0.0), -10.0),
            feed((10.0, 0.0), -10.0, (0.0, -0.0005), -10.0),
            feed((0.0, -0.0005), -10.0, (10.0, 0.0005), -10.0),
        ],
        ..Toolpath::default()
    };
    assert!(exact_pairs(&vfeed_hairpin).contains(&[2, 4]), "vertical-Feed fixture must cross");
    assert!(pairs(&vfeed_hairpin).contains(&[2, 4]), "vertical Feed must stay a finding");
}

/// Review SHOULD-FIX 1: XY arc legs share chord ends with straight moves or
/// oppositely bulged arcs (9 um sagitta < 10 um `chord_tol`) yet stand 9-18 um
/// apart. Only straight legs may use the retrace shortcut.
#[test]
fn a_retrace_with_xy_arc_legs_still_warns() {
    let (z, sag) = (-10.0, 0.009);
    let (w, p, u, q) = ((10.0, 0.0), (0.0, 0.0), (0.0, 10.0), (-0.0005, 0.0003));
    let cases = [
        ("A arcs, B straight", vec![xy_arc(w, p, z, sag), xy_arc(p, u, z, sag), feed(u, z, q, z), feed(q, z, w, z)], true),
        // Passing `+sag` on the reversed legs `u -> q -> w` bulges to the opposite side of A.
        ("A arcs, B other bulge", vec![xy_arc(w, p, z, sag), xy_arc(p, u, z, sag), xy_arc(u, q, z, sag), xy_arc(q, w, z, sag)], true),
        ("A straight, B arcs", vec![feed(w, z, p, z), feed(p, z, u, z), xy_arc(u, q, z, sag), xy_arc(q, w, z, sag)], true),
        ("all straight control", vec![feed(w, z, p, z), feed(p, z, u, z), feed(u, z, q, z), feed(q, z, w, z)], false),
    ];
    for (name, moves, expect_warn) in cases {
        let t = Toolpath { moves, ..Toolpath::default() };
        assert!(exact_pairs(&t).contains(&[1, 3]), "{name}: fixture must cross");
        if expect_warn {
            assert!(pairs(&t).contains(&[1, 3]), "{name}: XY arc retrace must stay a finding");
        } else {
            assert_eq!(pairs(&t), Vec::<[usize; 2]>::new(), "{name}: straight retrace control must pass");
        }
    }
}

/// Review SHOULD-FIX 3: pins the neighbour Z check (`m.from.z == z && m.to.z == z`)
/// in `flat_retrace_side` using a sloping entry ramp into `p`.
#[test]
fn a_retrace_with_entry_ramp_neighbour_still_warns() {
    let z = -10.0;
    let (w, p, u, q) = ((10.0, 0.0), (0.0, 0.0), (0.0, 10.0), (-0.0005, 0.0003));
    for dz in [0.01, 5.0] {
        let t = Toolpath {
            moves: vec![
                feed(w, z + dz, p, z),
                feed(p, z, u, z),
                feed(u, z, q, z),
                feed(q, z, w, z),
            ],
            ..Toolpath::default()
        };
        assert!(exact_pairs(&t).contains(&[1, 3]), "dz={dz}: fixture must cross");
        assert!(pairs(&t).contains(&[1, 3]), "dz={dz}: entry ramp neighbour must stay a finding");
    }
}

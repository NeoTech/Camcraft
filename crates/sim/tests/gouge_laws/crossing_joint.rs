//! #7035: the crossing law (a) reads two chord ends a fraction of a
//! micron apart as one vertex where the walks through them only touch
//! there: the reach is a tenth of the gouge tolerance (1 um at the
//! 0.01 mm the operation layer verifies at). A zigzag 3D Pocket seated
//! the end of one ring and the start of the next 0.57 um apart; the
//! chord that left the later one crossed the first chord of the earlier
//! one 3 um (and 30 um) from that point, over floor both had cut, and
//! the post was held. A walk that passes through the other at the joint,
//! a joint past the reach, an end with no joined walk, a ray shorter
//! than two reaches and a crossing away from every end keep warning.
//!
//! Gate map (#7035): covers camcraft_sim::verify (crossing).
//!
//! Provenance: the orientation predicate (O'Rourke, "Computational
//! Geometry in C") the law already cites; our own fixtures (a reduced
//! path, no part data).

use camcraft_sim::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{VERTEX_SNAP_SHARE, crossed_pairs, crossed_pairs_all, verify_crossed_pairs, verify_crossed_pairs_all};

const Z: f64 = -21.25;
/// The gouge tolerance the pairs are read at (the operation layer's).
const TOL: f64 = 0.01;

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

/// The reduced case at vertex `v`: ring A is entered by a ramp along it
/// that comes back to `v` (`ramp`: the last ramp chord descends onto the
/// plane, else it is flat) and cuts away from `v`; ring B arrives along
/// the same edge to `v + off` and leaves it by the chord to `v + off +
/// out`. Moves: 0 ramp back, 1 A's first cut, 2 B's arrival, 3 B's leave.
fn joint(v: P, off: P, out: P, ramp: bool, arrive: P) -> (Toolpath, [P; 4]) {
    joint_at(v, off, out, ramp, arrive, 1.0)
}

/// [`joint`] with every ray but the joint's offset `k` times as long.
fn joint_at(v: P, off: P, out: P, ramp: bool, arrive: P, k: f64) -> (Toolpath, [P; 4]) {
    let (out, arrive) = ((out.0 * k, out.1 * k), (arrive.0 * k, arrive.1 * k));
    let a1 = add(v, (0.279 * k, 0.0002 * k));
    let q = add(v, off);
    let (b0, b1) = (add(q, arrive), add(q, out));
    let moves = vec![feed(a1, if ramp { Z + 0.015 } else { Z }, v, Z), flat(v, a1), flat(b0, q), flat(q, b1)];
    (Toolpath { moves, ..Toolpath::default() }, [v, a1, q, b1])
}

/// The two leave chords of the case (2 mm up and 4.3 mm along).
const OUTS: [P; 2] = [(1.994, 0.34), (4.272, 0.084)];
/// B's arrival along the edge, 18 um long.
const ARRIVE: P = (-0.0182, 0.00066);
/// The case's joint: B's end 1 nm along and 0.573 um below A's start.
const OFF: P = (1e-6, -0.000573);
const ORIGINS: [P; 3] = [(0.0, 0.0), (-40.671829, -39.631244), (1000.0, -500.0)];

#[test]
fn the_reach_is_a_tenth_of_the_gouge_tolerance() {
    assert!((VERTEX_SNAP_SHARE * TOL - 1e-3).abs() < 1e-15, "1 um at 0.01 mm");
}

#[test]
fn a_ring_joint_under_a_micron_apart_that_only_touches_does_not_warn() {
    for v in ORIGINS {
        for out in OUTS {
            for ramp in [true, false] {
                let (t, [a0, a1, b0, b1]) = joint(v, OFF, out, ramp, ARRIVE);
                // The knife edge is real: the exact sign reads a crossing.
                assert!(exact(a0, a1, b0, b1), "{v:?} {out:?}: the fixture does not cross");
                assert_eq!(pairs(&t), Vec::<[usize; 2]>::new(), "{v:?} {out:?} ramp {ramp}");
            }
        }
    }
}

#[test]
fn a_walk_through_the_other_at_a_joint_under_a_micron_apart_still_warns() {
    // A runs straight through its vertex along +X; B comes up from below
    // to the same joint and leaves upward: it passes through A there.
    for v in ORIGINS {
        let q = add(v, OFF);
        let moves = vec![
            flat(add(v, (-1.0, 0.0)), v),
            flat(v, add(v, (1.0, 0.0))),
            flat(add(q, (0.0, -1.0)), q),
            flat(q, add(q, (0.3, 1.0))),
        ];
        let got = pairs(&Toolpath { moves, ..Toolpath::default() });
        assert!(got.contains(&[1, 3]), "{v:?}: the pass-through was hidden: {got:?}");
    }
}

#[test]
fn a_joint_one_to_two_microns_apart_keeps_the_exact_reading() {
    // The walks only touch, but the ends stand past the reach. The rays
    // are also 300 times as long (the shortest 5.5 mm), so no reach up to
    // 2.7 mm can stand the joint down by the short-ray rule instead.
    for v in ORIGINS {
        for dy in [-0.0011, -0.0015, -0.002] {
            for out in OUTS {
                for k in [1.0, 300.0] {
                    let (t, [a0, a1, b0, b1]) = joint_at(v, (1e-6, dy), out, true, ARRIVE, k);
                    assert!(exact(a0, a1, b0, b1), "{v:?} {dy} {out:?} x{k}: the fixture does not cross");
                    assert_eq!(pairs(&t), vec![[1, 3]], "{v:?} {dy} {out:?} x{k}");
                }
            }
        }
    }
}

#[test]
fn a_joint_with_no_walk_past_an_end_keeps_the_exact_reading() {
    // Only A's first cut and B's leave: no joined walk shows a touch.
    for v in ORIGINS {
        let (t, _) = joint(v, OFF, OUTS[0], true, ARRIVE);
        let lone = Toolpath { moves: t.moves[1..2].iter().chain(&t.moves[3..4]).cloned().collect(), ..Toolpath::default() };
        assert_eq!(pairs(&lone), vec![[0, 1]], "{v:?}");
    }
}

#[test]
fn a_ray_shorter_than_two_reaches_keeps_the_exact_reading() {
    // B arrives by a 1.5 um chord: its direction says nothing at a 1 um reach.
    for v in ORIGINS {
        let (t, _) = joint(v, OFF, OUTS[0], true, (-0.0015, 0.0));
        assert_eq!(pairs(&t), vec![[1, 3]], "{v:?}");
    }
}

#[test]
fn a_crossing_through_uncut_floor_away_from_every_end_still_warns() {
    // Two rows at cutting depth crossing mid-chord, each walk joined on
    // both sides: no end is near, the exact sign is the law.
    for v in ORIGINS {
        let moves = vec![
            flat(add(v, (-1.0, 0.0)), v),
            flat(v, add(v, (10.0, 0.0))),
            flat(add(v, (10.0, 0.0)), add(v, (11.0, 1.0))),
            flat(add(v, (4.0, -6.0)), add(v, (5.0, -5.0))),
            flat(add(v, (5.0, -5.0)), add(v, (5.0, 5.0))),
            flat(add(v, (5.0, 5.0)), add(v, (6.0, 6.0))),
        ];
        assert_eq!(pairs(&Toolpath { moves, ..Toolpath::default() }), vec![[1, 4]], "{v:?}");
    }
}

#[test]
fn the_generators_exact_check_keeps_reading_the_joint_as_a_crossing() {
    // The joint rule is the verifier's only: the trochoidal and pocket
    // generators refuse or lift by `crossed_pairs`, so their output does
    // not move with it.
    for v in ORIGINS {
        for out in OUTS {
            let (t, _) = joint(v, OFF, out, true, ARRIVE);
            assert_eq!(exact_pairs(&t), vec![[1, 3]], "{v:?} {out:?}");
        }
    }
}

#[test]
fn a_walk_from_above_through_a_short_ray_still_warns() {
    // B arrives 0.05 um above A's line, its end 1 um (the reach) from A's,
    // crosses A's first cut at 1 um and leaves below. Seen from the
    // joint's midpoint, B's arrival reads on the side of its leave; the
    // band keeps the exact reading.
    for o in ORIGINS {
        let at = |x: f64, y: f64| add(o, (x, y));
        let moves = vec![
            flat(at(-0.003, 0.0), at(0.0, 0.0)),
            flat(at(0.0, 0.0), at(1.0, 0.0)),
            flat(at(-0.0022, 0.00005), at(0.0, 0.001)),
            flat(at(0.0, 0.001), at(0.002, -0.001)),
            flat(at(0.002, -0.001), at(0.5, -0.5)),
        ];
        let t = Toolpath { moves, ..Toolpath::default() };
        assert!(exact_pairs(&t).contains(&[1, 3]), "{o:?}: the fixture does not cross");
        assert!(pairs(&t).contains(&[1, 3]), "{o:?}: the pass-through was hidden: {:?}", pairs(&t));
    }
}

/// A seeded xorshift: the same joints on every run and every host.
struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A ray from `base` along `dir`, 2.5 um to 10 mm long (log-uniform).
fn ray(rng: &mut Rng, base: P, dir: f64) -> P {
    let len = 10f64.powf(-2.6 + 3.6 * rng.unit());
    add(base, (len * dir.cos(), len * dir.sin()))
}

/// Which side of the wedge at `o` (rays to `r0`, `r1`) point `t` stands on.
fn wedge_side(o: P, r0: P, r1: P, t: P) -> bool {
    let ang = |q: P| (q.1 - o.1).atan2(q.0 - o.0);
    let turn = |q: P| (ang(q) - ang(r0)).rem_euclid(std::f64::consts::TAU);
    turn(t) < turn(r1)
}

#[test]
fn no_random_joint_hides_a_walk_that_passes_through() {
    // The oracle reads the sides exactly, from each walk's own vertex: B's
    // far points against A's wedge at p, and A's against B's at q. Half
    // the joints lay B's rays within 1e-6..0.1 rad of A's (the near-along
    // case); every joint stands within the reach.
    let snap = VERTEX_SNAP_SHARE * TOL;
    let mut rng = Rng(0x7035_7035_7035_7035);
    let (mut through, mut excused, mut hidden) = (0usize, 0usize, Vec::new());
    for n in 0..60_000 {
        let p = ((rng.unit() - 0.5) * 2000.0, (rng.unit() - 0.5) * 2000.0);
        let (r, a) = (snap * rng.unit(), std::f64::consts::TAU * rng.unit());
        let q = add(p, (r * a.cos(), r * a.sin()));
        let (da, dw) = (std::f64::consts::TAU * rng.unit(), std::f64::consts::TAU * rng.unit());
        let (u, w) = (ray(&mut rng, p, da), ray(&mut rng, p, dw));
        let near = n % 2 == 0;
        let dir = |rng: &mut Rng, of: f64| {
            if near {
                let tilt = 10f64.powf(-6.0 + 5.0 * rng.unit());
                of + if rng.unit() < 0.5 { tilt } else { -tilt }
            } else {
                std::f64::consts::TAU * rng.unit()
            }
        };
        let (dv, dx) = (dir(&mut rng, da), dir(&mut rng, dw));
        let (v, x) = (ray(&mut rng, q, dv), ray(&mut rng, q, dx));
        let t = Toolpath { moves: vec![flat(w, p), flat(p, u), flat(x, q), flat(q, v)], ..Toolpath::default() };
        let passes = wedge_side(p, u, w, v) != wedge_side(p, u, w, x) || wedge_side(q, v, x, u) != wedge_side(q, v, x, w);
        let exact_hit = !crossed_pairs(&t, TOL).is_empty();
        let verify_hit = !verify_crossed_pairs(&t, TOL).is_empty();
        if passes && exact_hit {
            through += 1;
            if !verify_hit {
                hidden.push(format!("p {p:?} u {u:?} w {w:?} q {q:?} v {v:?} x {x:?}"));
            }
        } else if exact_hit && !verify_hit {
            excused += 1;
        }
    }
    eprintln!("joints 60000: pass-throughs the exact law reports {through}, hidden {}, touches excused {excused}", hidden.len());
    assert!(hidden.is_empty(), "{} of {through} pass-throughs hidden, first: {:?}", hidden.len(), &hidden[..hidden.len().min(3)]);
    assert!(through > 1000, "the sample holds pass-throughs: {through}");
    assert!(excused > 100, "the rule still reads touching joints: {excused}");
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

/// Comment 8294114427: a micro-stub (<= CROSSING_TOUCH) between a plunge/vertical-Feed
/// and a crossing move, a vertical-plane (XZ) arc whose endpoints share Z, and a
/// vertical `MoveKind::Feed` must all keep the finding.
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
    let mut xz_arc = feed((10.0, 0.0005), -10.0, (0.0, 0.0), -10.0);
    xz_arc.arc = Some(ArcMove { center: Point2::new(5.0, -10.0), ccw: false, plane: ArcPlane::Xz });
    let arc_hairpin = Toolpath {
        moves: vec![
            xz_arc,
            feed((0.0, 0.0), -10.0, (10.0, 0.0), -10.0),
            feed((10.0, 0.0), -10.0, (0.0, -0.0005), -10.0),
            feed((0.0, -0.0005), -10.0, (10.0, 0.0005), -10.0),
        ],
        ..Toolpath::default()
    };
    assert!(exact_pairs(&arc_hairpin).contains(&[1, 3]), "XZ arc fixture must cross");
    assert!(pairs(&arc_hairpin).contains(&[1, 3]), "XZ arc neighbour must stay a finding");

    // 3. Vertical MoveKind::Feed from Z=0 to Z=-10 (pins the Z check in flat_retrace_side).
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

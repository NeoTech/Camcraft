//! #8061: the floor strips between the march's questions are cut, and
//! nothing that was cut before moves. "Before" is the same raster with the
//! second look off (`strips: false`), which is the code as it stood.
//!
//! Provenance: our own fixtures (a block with a drafted pocket, a plate with
//! holes, a rippled relief with grooves, a roofed pocket) and our own exact
//! ball-to-facet measure.

use std::cell::Cell;

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

use super::params::{validate, Finish3DParams, FinishPattern, GapLink};
use super::raster::{parallel_with_angle, raster_pass_seamed, rings_and_tail};
use super::raster_seam::RasterSeam;
use super::raster_strips::{fill, Look};
use super::support::{build_sups, dist2_pt_tri};

const D: f64 = 3.175;
pub(super) const R: f64 = D / 2.0;
const TOP: f64 = 12.0;
const FLOOR: f64 = 10.0;

pub(super) fn params(pattern: FinishPattern) -> Finish3DParams {
    Finish3DParams {
        pattern,
        stepover: Some(0.6),
        tool_diameter: D,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        gap_link: GapLink::Jump,
        top_z: TOP,
        bottom_z: 0.0,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

pub(super) fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn quad(f: &mut Vec<Triangle>, q: [Point3; 4]) {
    f.push(Triangle::new(q[0], q[1], q[2]));
    f.push(Triangle::new(q[0], q[2], q[3]));
}

/// The four quads between the rectangles `a` and `b` (corners in order).
fn band(f: &mut Vec<Triangle>, a: [Point3; 4], b: [Point3; 4]) {
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(f, [a[i], a[j], b[j], b[i]]);
    }
}

fn rect((x0, x1): (f64, f64), (y0, y1): (f64, f64), z: f64) -> [Point3; 4] {
    [p3(x0, y0, z), p3(x1, y0, z), p3(x1, y1, z), p3(x0, y1, z)]
}

/// A 20 x 16 x 12 block with one pocket 2 mm deep: `w` wide at the mouth
/// (X, centred on 10), 12 long (Y 2..14), walls `deg` degrees from flat.
pub(super) fn pocket(w: f64, deg: f64) -> Vec<Triangle> {
    let run = (TOP - FLOOR) / deg.to_radians().tan();
    let (x, y) = ((10.0 - w / 2.0, 10.0 + w / 2.0), (2.0, 14.0));
    let (out, mouth) = (rect((0.0, 20.0), (0.0, 16.0), TOP), rect(x, y, TOP));
    let floor = rect((x.0 + run, x.1 - run), (y.0 + run, y.1 - run), FLOOR);
    let under = rect((0.0, 20.0), (0.0, 16.0), 0.0);
    let mut f = Vec::new();
    band(&mut f, out, mouth);
    band(&mut f, mouth, floor);
    quad(&mut f, floor);
    band(&mut f, under, out);
    quad(&mut f, [under[3], under[2], under[1], under[0]]);
    f
}

/// Half the width of the strip on which the ball rests on the floor of
/// [`pocket`]: the mouth's half width less the wall's run and the ball's
/// reach into the corner.
fn strip_half(w: f64, deg: f64) -> f64 {
    let a = deg.to_radians();
    w / 2.0 - (TOP - FLOOR) / a.tan() - R * (a / 2.0).tan()
}

/// A height map's top on a `s` mm grid, with four walls down to z 0.
fn relief(n: usize, s: f64, h: &dyn Fn(f64, f64) -> f64) -> Vec<Triangle> {
    let v = |i: usize, j: usize| p3(i as f64 * s, j as f64 * s, h(i as f64 * s, j as f64 * s));
    let mut f = Vec::new();
    for i in 0..n {
        for j in 0..n {
            quad(&mut f, [v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1)]);
        }
    }
    let low = |p: Point3| p3(p.x, p.y, 0.0);
    for k in 0..n {
        for (a, b) in [(v(k, 0), v(k + 1, 0)), (v(k + 1, n), v(k, n)), (v(0, k + 1), v(0, k)), (v(n, k), v(n, k + 1))] {
            quad(&mut f, [low(a), low(b), b, a]);
        }
    }
    f
}

/// Issue #7666's ripple with three straight grooves, 3.4 to 4.6 mm wide.
fn grooved() -> Vec<Triangle> {
    relief(60, 0.4, &|x, y| {
        let rip = 0.5 * (x / 1.75).sin() * (y / 1.43).cos() + 0.25 * ((x + y) / 0.8).sin();
        let cut = [(4.0, 3.4), (11.0, 4.0), (19.0, 4.6)]
            .iter()
            .map(|(c, w)| ((w / 2.0 - (x - c).abs()).min(8.0 - (y - 12.0).abs()) * 2.75).clamp(0.0, 1.5))
            .fold(0.0, f64::max);
        9.0 + rip - cut
    })
}

/// The plate with one square through hole `w` wide.
fn holed(w: f64) -> Vec<Triangle> {
    let (out, hole) = (|z| rect((0.0, 20.0), (0.0, 16.0), z), |z| rect((10.0 - w / 2.0, 10.0 + w / 2.0), (8.0 - w / 2.0, 8.0 + w / 2.0), z));
    let mut f = Vec::new();
    band(&mut f, out(TOP), hole(TOP));
    band(&mut f, hole(TOP), hole(0.0));
    band(&mut f, hole(0.0), out(0.0));
    band(&mut f, out(0.0), out(TOP));
    f
}

/// The raster as it stood: no second look.
pub(super) fn before(f: &[Triangle], p: &Finish3DParams, deg: f64) -> Toolpath {
    validate(p, f).expect("params");
    let sups = build_sups(f, R);
    let mut b = PathBuilder::approached(p3(0.0, 0.0, p.clearance_z));
    let (s, d) = (RasterSeam::default(), std::f64::consts::FRAC_1_SQRT_2);
    let pass = |b: &mut PathBuilder, dir, on| raster_pass_seamed(b, p, R, &sups, dir, on, p.tolerance, &s, None, None, false).expect("pass").is_some();
    let on = match p.pattern {
        FinishPattern::Scallop => {
            let one = pass(&mut b, (d, d), false);
            pass(&mut b, (d, -d), one) || one
        }
        _ => pass(&mut b, super::finish_seam::parallel_direction(deg), false),
    };
    rings_and_tail(b, p, R, f, on).expect("before")
}

/// The cutting moves of a path that change its plan position or go down:
/// every sample of the raster's runs and of the rings, by the move's end.
fn cuts(t: &Toolpath) -> Vec<&Move> {
    let up = |m: &Move| m.kind == MoveKind::Feed && m.from.x == m.to.x && m.from.y == m.to.y;
    t.moves.iter().filter(|m| m.kind != MoveKind::Rapid && !up(m)).collect()
}

/// `new` cuts the sample of `old`, bit for bit. A run's first sample can
/// be reached by a straight link in one path and by a plunge in the other
/// (the run before it is another one): the place is the same, the way in
/// is the link's.
fn same(old: &Move, new: &Move) -> bool {
    let bits = |m: &Move| (m.to.x.to_bits(), m.to.y.to_bits(), m.to.z.to_bits());
    let entry = old.kind == MoveKind::Plunge || new.kind == MoveKind::Plunge;
    bits(old) == bits(new) && (entry || (old.kind == new.kind && old.feed == new.feed && old.arc == new.arc))
}

/// How many of `new`'s cuts are not in `old`; panics unless `old`'s cuts
/// are a subsequence of `new`'s.
pub(super) fn added(old: &Toolpath, new: &Toolpath, what: &str) -> usize {
    let (a, b) = (cuts(old), cuts(new));
    let mut it = b.iter();
    for (i, c) in a.iter().enumerate() {
        assert!(it.any(|n| same(c, n)), "{what}: cut {i} of {} is gone or moved: {c:?}", a.len());
    }
    b.len() - a.len()
}

/// The deepest the ball stands into the model along every feed and plunge.
fn deepest(t: &Toolpath, f: &[Triangle]) -> f64 {
    let mut worst = f64::NEG_INFINITY;
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none()) {
        let d = m.to - m.from;
        let n = (d.dot(d).sqrt() / 0.1).ceil().max(1.0) as usize;
        for k in 0..=n {
            let s = k as f64 / n as f64;
            let c = p3(m.from.x + d.x * s, m.from.y + d.y * s, m.from.z + d.z * s + R);
            let near = f.iter().map(|t| dist2_pt_tri(c, &[t.a, t.b, t.c])).fold(f64::INFINITY, f64::min);
            worst = worst.max(R - near.sqrt());
        }
    }
    worst
}

/// The rows (Y) whose raster cuts the floor in the middle of the pocket.
fn floor_rows(t: &Toolpath) -> usize {
    let on = |p: Point3| (p.z - FLOOR).abs() < 1e-6 && (p.x - 10.0).abs() < 1.0 && (5.0..=11.0).contains(&p.y);
    let mut ys: Vec<i64> = t
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && on(m.from) && on(m.to) && m.from.x != m.to.x)
        .map(|m| (m.to.y * 1e4).round() as i64)
        .collect();
    ys.dedup();
    ys.len()
}

#[test]
fn a_floor_strip_the_march_stepped_over_is_cut() {
    let p = params(FinishPattern::Parallel);
    for w in [4.0, 4.6] {
        let f = pocket(w, 72.0);
        let (old, new) = (before(&f, &p, 0.0), parallel_with_angle(&f, &p, 0.0).expect("new"));
        assert_eq!(floor_rows(&old), 0, "mouth {w}: the march alone steps over the strip");
        // Every row of the 6 mm looked at (stepover 0.6) cuts the strip.
        assert!(floor_rows(&new) >= 10, "mouth {w}: only {} rows cut the floor", floor_rows(&new));
        assert!(added(&old, &new, "pocket") > 0);
        let bite = deepest(&new, &f);
        assert!(bite <= deepest(&old, &f).max(1e-6), "mouth {w}: the new runs bite {bite}");
    }
}

#[test]
fn a_strip_is_cut_at_every_width_whatever_the_march_asked() {
    let p = params(FinishPattern::Parallel);
    let mut missed_before = 0;
    for k in 0..40 {
        let w = 3.7 + 0.05 * f64::from(k);
        // A strip narrower than the second look's stride can still fall
        // between two questions, or leave the point contact of a corner.
        if 2.0 * strip_half(w, 72.0) <= p.tolerance {
            continue;
        }
        let f = pocket(w, 72.0);
        missed_before += usize::from(floor_rows(&before(&f, &p, 0.0)) == 0);
        let rows = floor_rows(&parallel_with_angle(&f, &p, 0.0).expect("new"));
        assert!(rows >= 10, "mouth {w:.2}: {rows} rows cut the floor");
    }
    assert!(missed_before >= 10, "the march alone missed only {missed_before} widths");
}

#[test]
fn every_cut_of_the_march_stays_bit_for_bit() {
    let mut total = 0;
    let models = [
        ("pocket 4.0", pocket(4.0, 72.0)),
        ("pocket 6.0", pocket(6.0, 50.0)),
        ("gentle pocket", pocket(4.0, 40.0)),
        ("grooved relief", grooved()),
        ("hole 2.0", holed(2.0)),
        ("hole 3.6", holed(3.6)),
    ];
    for (name, f) in &models {
        for pattern in [FinishPattern::Parallel, FinishPattern::Scallop, FinishPattern::SteepShallow] {
            for deg in [0.0, 37.0, 90.0] {
                for link in [GapLink::Jump, GapLink::Straight] {
                    // The rings follow the raster unchanged: one model shows it, the others skip their cost.
                    let p = Finish3DParams { gap_link: link, waterlines: *name == "pocket 4.0", ..params(pattern) };
                    if pattern != FinishPattern::Parallel && (deg != 0.0 || link != GapLink::Jump) {
                        continue;
                    }
                    let what = format!("{name} {pattern:?} {deg} {link:?}");
                    let (old, new) = (before(f, &p, deg), parallel_with_angle(f, &p, deg).expect("new"));
                    let n = added(&old, &new, &what);
                    eprintln!("{what}: {} cuts, {n} added; plunges {} -> {}", cuts(&old).len(), plunges(&old), plunges(&new));
                    total += n;
                }
            }
        }
    }
    assert!(total > 0, "no fixture has a strip: the test proves nothing");
}

fn plunges(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count()
}

#[test]
fn a_bridged_hole_and_a_whole_cut_keep_every_move() {
    let p = params(FinishPattern::Parallel);
    // A hole narrower than the ball (#2431), and a pocket that the march
    // cuts whole: the same moves, links included.
    for (name, f) in [("hole 2.0", holed(2.0)), ("gentle pocket", pocket(4.0, 40.0))] {
        assert_eq!(before(&f, &p, 0.0).moves, parallel_with_angle(&f, &p, 0.0).expect("new").moves, "{name}");
    }
    // A slot narrower than the ball whose floor the ball touches from its
    // rims: the bridge crosses it, and the floor strip stays the bridge's.
    let mut shallow = pocket(2.4, 89.0);
    for t in &mut shallow {
        for v in [&mut t.a, &mut t.b, &mut t.c] {
            if v.z == FLOOR {
                v.z = TOP - 0.3; // 0.3 deep: the ball reaches the floor between the rims
            }
        }
    }
    let new = parallel_with_angle(&shallow, &p, 0.0).expect("new");
    let old = before(&shallow, &p, 0.0);
    let crossed = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.x - 10.0) * (m.to.x - 10.0) < 0.0 && m.from.z == TOP && m.to.z == TOP && (5.0..11.0).contains(&m.to.y)).count();
    assert!(crossed(&old) >= 10, "the fixture's slot is bridged: {}", crossed(&old));
    assert_eq!(crossed(&new), crossed(&old), "each bridge stays");
}

#[test]
fn a_strip_under_a_roof_is_not_entered() {
    // The pocket of the first test under a tent along it, its underside at
    // z 16 and its two faces 70 degrees steep: no raster answer stands on
    // the tent, so the ball's rest on the floor is the answer there, and
    // only the descent column refuses it. No underside: the buried ground
    // over it would answer beside the floor.
    let mut f = pocket(4.0, 72.0);
    f.retain(|t| t.a.z + t.b.z + t.c.z > 0.0);
    let lo = rect((8.0, 12.0), (-1.0, 17.0), 16.0);
    let (a, b) = (p3(10.0, -1.0, 21.5), p3(10.0, 17.0, 21.5));
    quad(&mut f, [lo[3], lo[2], lo[1], lo[0]]);
    quad(&mut f, [lo[0], a, b, lo[3]]);
    quad(&mut f, [lo[1], lo[2], b, a]);
    f.push(Triangle::new(lo[0], lo[1], a));
    f.push(Triangle::new(lo[2], lo[3], b));
    let sups = build_sups(&f, R);
    assert_eq!(super::support::support_at(10.0, 8.0, R, 0.0, &sups), Some(FLOOR + R), "the floor answers under the tent");
    let p = Finish3DParams { clearance_z: 25.0, waterlines: false, ..params(FinishPattern::Parallel) };
    let t = parallel_with_angle(&f, &p, 0.0).expect("roofed");
    assert_eq!(floor_rows(&t), 0, "a run went under the roof");
    let (old, new) = (before(&f, &p, 0.0), &t);
    assert_eq!(old.notes, new.notes, "the second look's questions are no notes of the pass");
}

/// A ground of `strips` (u intervals) at height 0 over a line along +X,
/// with a counter of the questions asked, and its march.
fn asked(span: f64, pieces: Vec<(f64, f64)>, strips: &[(f64, f64)], tol: f64) -> (usize, Vec<(f64, f64)>) {
    let sups = build_sups(&[Triangle::new(p3(-50.0, -50.0, -R), p3(500.0, -50.0, -R), p3(-50.0, 500.0, -R))], R);
    let n = Cell::new(0usize);
    let ground = |u: f64| {
        n.set(n.get() + 1);
        strips.iter().any(|(a, b)| (*a..=*b).contains(&u)).then_some(0.0)
    };
    let marched = Cell::new(0.0);
    let march = |a: f64, b: f64| {
        marched.set(marched.get() + b - a);
        strips.iter().filter(|s| s.1 > a && s.0 < b).map(|s| vec![(Point2::new(s.0.max(a), 0.0), 0.0), (Point2::new(s.1.min(b), 0.0), 0.0)]).collect()
    };
    let have = pieces.iter().map(|(a, b)| vec![(Point2::new(*a, 0.0), 0.0), (Point2::new(*b, 0.0), 0.0)]).collect();
    let look = Look { span: (0.0, span), dir: (1.0, 0.0), ground: &ground, march: &march, outer: false, r: R, tol, chord: 0.005, sups: &sups };
    let out = fill(have, &look).iter().map(|pc| (pc[0].0.x, pc[pc.len() - 1].0.x)).collect();
    assert!(marched.get() <= span, "a stretch was marched twice: {} mm of a {span} mm line", marched.get());
    (n.get(), out)
}

#[test]
fn the_second_look_asks_one_question_a_stride_and_only_in_the_gaps() {
    // No gap: no question.
    assert_eq!(asked(100.0, vec![(0.0, 100.0)], &[], 0.05), (0, vec![(0.0, 100.0)]));
    // A 20 mm gap at 0.05: at most 400 questions, and none on the 80 mm cut.
    let (n, out) = asked(100.0, vec![(0.0, 40.0), (60.0, 100.0)], &[], 0.05);
    assert!((390..=400).contains(&n), "{n} questions for a 20 mm gap");
    assert_eq!(out.len(), 2);
    // A tiny tolerance asks at the finest stride, 0.01 mm, not finer.
    let (n, _) = asked(100.0, vec![(0.0, 40.0), (60.0, 100.0)], &[], 1e-6);
    assert!(n <= 2000, "{n} questions at a tolerance of a nanometre");
    // Two strips in the gap are both found, in order.
    let (_, out) = asked(100.0, vec![(0.0, 40.0), (60.0, 100.0)], &[(45.0, 45.2), (52.0, 52.4)], 0.05);
    assert_eq!(out, vec![(0.0, 40.0), (45.0, 45.2), (52.0, 52.4), (60.0, 100.0)]);
    // Many strips in one gap cost no more questions than none (they are
    // near enough on this flat ground for the bridge law to join them).
    let many: Vec<(f64, f64)> = (0..19).map(|k| (41.0 + f64::from(k), 41.3 + f64::from(k))).collect();
    let (n, out) = asked(100.0, vec![(0.0, 40.0), (60.0, 100.0)], &many, 0.05);
    assert!(n <= 400, "{n} questions");
    assert_eq!(out, vec![(0.0, 100.0)]);
}

#[test]
fn ground_within_the_tolerance_of_the_gaps_ends_gets_no_run() {
    // A 0.5 mm gap in flat ground: the balls at its ends leave
    // r - sqrt(r^2 - 0.25^2) = 0.02 mm on it, under the tolerance.
    let (_, out) = asked(100.0, vec![(0.0, 40.0), (40.5, 100.0)], &[(40.1, 40.4)], 0.05);
    assert_eq!(out.len(), 2, "a hairline gap bought a plunge: {out:?}");
    // The same strip where the ends leave more than 0.005 mm gets its run
    // (joined by the bridge law, as the ground is flat).
    let (_, out) = asked(100.0, vec![(0.0, 40.0), (40.5, 100.0)], &[(40.1, 40.4)], 0.005);
    assert_eq!(out, vec![(0.0, 100.0)]);
}

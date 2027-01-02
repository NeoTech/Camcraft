//! The rule of `contour_avoid_arcs` on random jobs (#8738), read by its own code:
//! the path beside the items before and after the new arcs, and the path without
//! the items. Each move is main's move or a new arc from vertex to vertex over a
//! run of its lines. A new arc comes no nearer to an item than the lines of its
//! cut, goes no deeper into the wall than its lines, and leaves no more stock on
//! them than the tolerance and than the arc that the path without the items has
//! there. Where that path has a line, there is no new arc.
//! Provenance: our own test geometry; no vendor material.

use std::cell::Cell;

use super::super::contour::{Lead, Side};
use super::super::contour_avoid::contour_avoid;
use super::tests::{block, params, spec};
use super::*;
use crate::geo2d::{Loop, Region};
use camcraft_sim::verify::AvoidItem;

thread_local! {
    /// The path that `refit` got last.
    pub(super) static GIVEN: Cell<Option<Toolpath>> = const { Cell::new(None) };
}

struct Rnd(u64);

impl Rnd {
    fn f(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        lo + (hi - lo) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn of<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.f(0.0, list.len() as f64) as usize]
    }
}

fn round(c: Point2, r: f64, a: f64, sweep: f64, n: usize) -> Vec<Point2> {
    (0..=n).map(|k| a + sweep * k as f64 / n as f64).map(|a| Point2::new(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

/// A disc, a disc with one flat, a plate with one bowed wall, or an ellipse.
fn shape(g: &mut Rnd) -> Vec<Point2> {
    let (r, n) = (g.f(15.0, 30.0), g.f(60.0, 200.0) as usize);
    let zero = Point2::new(0.0, 0.0);
    let mut pts = match g.of(&[0, 1, 2, 3]) {
        0 => round(zero, r, g.f(0.0, 6.0), TAU, n),
        1 => round(zero, r, 0.6, TAU - 1.2, n),
        2 => {
            let (bow, half) = (r * g.f(1.3, 3.0), 0.8 * r);
            let a = (half / bow).asin();
            let mut pts = round(Point2::new(r - bow * a.cos(), 0.0), bow, -a, 2.0 * a, n / 3);
            pts.extend([Point2::new(-r, half), Point2::new(-r, -half)]);
            pts
        }
        _ => round(zero, r, 0.0, TAU, n).into_iter().map(|p| Point2::new(p.x, 0.7 * p.y)).collect(),
    };
    pts.dedup_by(|a, b| dist(*a, *b) < 1e-6);
    if dist(pts[0], pts[pts.len() - 1]) < 1e-6 {
        pts.pop();
    }
    pts
}

/// One to three items about the wall: through all levels, with the top just under a
/// level, or just over the holder.
fn items(g: &mut Rnd, wall: &[Point2]) -> Vec<AvoidItem> {
    let one = |g: &mut Rnd| {
        let (at, h) = (g.of(wall), g.f(1.0, 4.0));
        let out = g.f(-1.0, 6.0) / at.x.hypot(at.y);
        let (x, y) = (at.x * (1.0 + out), at.y * (1.0 + out));
        let (lo, hi) = match g.of(&[0, 0, 1, 2]) {
            0 => (-5.0, 20.0),
            1 => (-12.0, g.of(&[0.0, 5.0]) - g.f(0.0, 2.0)),
            _ => (g.of(&[80.0, 85.0]) + g.f(0.0, 2.0), 120.0),
        };
        block([x - h, y - h, lo], [x + h, y + h, hi])
    };
    // The first one always cuts the wall: main posts lines beside it.
    let at = g.of(wall);
    let first = block([at.x - 2.0, at.y - 2.0, -5.0], [at.x + 2.0, at.y + 2.0, 20.0]);
    std::iter::once(first).chain((0..g.of(&[0, 1, 2])).map(|_| one(g))).collect()
}

/// How far the arc `m` is off `lines`: the farthest one of 400 points of it.
fn off(m: &Move, lines: &[Move]) -> f64 {
    let c = m.arc.expect("an arc").center;
    let r = (m.from.x - c.x).hypot(m.from.y - c.y);
    let a = (m.from.y - c.y).atan2(m.from.x - c.x);
    let ccw = m.arc.is_some_and(|x| x.ccw);
    let turn = ((m.to.y - c.y).atan2(m.to.x - c.x) - a) * if ccw { 1.0 } else { -1.0 };
    let sweep = turn.rem_euclid(TAU) * if ccw { 1.0 } else { -1.0 };
    round(c, r, a, sweep, 400).iter().map(|q| lines.iter().map(|l| to_line(*q, l)).fold(f64::INFINITY, f64::min)).fold(0.0, f64::max)
}

fn to_line(q: Point2, l: &Move) -> f64 {
    let (dx, dy) = (l.to.x - l.from.x, l.to.y - l.from.y);
    let t = (((q.x - l.from.x) * dx + (q.y - l.from.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (q.x - l.from.x - t * dx).hypot(q.y - l.from.y - t * dy)
}

/// The most that a circle stands out of the lines, and into them, at their ends
/// and middles.
fn sides(c: Point2, r: f64, lines: &[Move]) -> (f64, f64) {
    let q = lines.iter().flat_map(|l| [xy(l.from), Point2::new(0.5 * (l.from.x + l.to.x), 0.5 * (l.from.y + l.to.y)), xy(l.to)]);
    q.map(|q| r - dist(q, c)).fold((0.0, 0.0), |m: (f64, f64), v| (m.0.max(v), m.1.max(-v)))
}

/// Check one job. The number of its new arcs.
fn check(name: &str, part: &Region, p: &ContourParams, avoid: &AvoidSpec) -> usize {
    let Ok(new) = contour_avoid(part, p, avoid) else {
        return 0;
    };
    let old = GIVEN.take().expect("each path goes through refit");
    if old == new {
        return 0;
    }
    let free = contour_avoid(part, p, &AvoidSpec { items: vec![], ..avoid.clone() }).expect("the job without the items");
    assert!(old.comps.is_empty() && new.comps.is_empty() && old.notes == new.notes, "{name}: the notes stay");
    let (mut at, mut arcs) = (0, 0);
    for m in &new.moves {
        if old.moves.get(at) == Some(m) {
            at += 1;
            continue;
        }
        arcs += 1;
        let arc = m.arc.unwrap_or_else(|| panic!("{name}: move {at} changed and is no arc"));
        let n = 1 + old.moves[at..].iter().position(|l| l.to == m.to).unwrap_or_else(|| panic!("{name}: no vertex at the end"));
        let lines = &old.moves[at..at + n];
        assert_eq!(m.from, lines[0].from, "{name}: no vertex at the start");
        assert_eq!((m.kind, m.feed, m.axis, m.rotary), (MoveKind::Feed, lines[0].feed, None, None), "{name}");
        assert!(lines.iter().all(|l| l.kind == MoveKind::Feed && l.arc.is_none() && l.feed == m.feed && l.from.z == m.from.z && l.to.z == m.to.z), "{name}: not a run of flat lines");
        let far = off(m, lines);
        assert!(far <= p.tolerance + 1e-9, "{name}: {far} mm off the lines at the tolerance {}", p.tolerance);
        // The path without the items at this height: no such line, and an arc over
        // the same lines that leaves as much stock on them.
        let level: Vec<&Move> = free.moves.iter().filter(|f| f.kind == MoveKind::Feed && f.from.z == m.from.z && f.to.z == m.to.z).collect();
        assert!(!level.iter().any(|f| f.arc.is_none() && lines.iter().any(|l| (l.from, l.to) == (f.from, f.to))), "{name}: a line without the items is a new arc");
        // Into the wall, and away from it: for climb the wall is right of the travel.
        let of_wall = |(out, inward): (f64, f64)| if p.climb == arc.ccw { (out, inward) } else { (inward, out) };
        let (deep, left) = of_wall(sides(arc.center, dist(xy(m.from), arc.center), lines));
        assert!(deep <= 5.01e-4, "{name}: a new arc goes {deep} mm deeper into the wall than its lines");
        let as_far = |f: &&Move| {
            let c = f.arc.expect("an arc");
            let own = of_wall(sides(c.center, dist(xy(f.from), c.center), lines));
            c.ccw == arc.ccw && own.0.max(own.1) <= 1.51 * p.tolerance && left <= own.1 + 1.01e-4
        };
        assert!(level.iter().filter(|f| f.arc.is_some()).any(as_far), "{name}: Z{} the new arc leaves {left} mm on its lines, more than each arc without the items", m.from.z);
        // The whole cut: the flat lines of one height and feed about these.
        let flat = |l: &&Move| l.kind == MoveKind::Feed && l.arc.is_none() && l.from.z == m.from.z && l.to.z == m.from.z && l.feed == m.feed;
        let before = old.moves[..at].iter().rev().take_while(flat).count();
        let after = old.moves[at..].iter().take_while(flat).count();
        nearer(name, &old.moves[at - before..at + after], m, avoid);
        at += n;
    }
    assert_eq!(at, old.moves.len(), "{name}: a move is left over");
    arcs
}

/// `m` is no nearer to an item than `lines`: it passes at the largest clearance
/// that they pass.
fn nearer(name: &str, lines: &[Move], m: &Move, avoid: &AvoidSpec) {
    for it in &avoid.items {
        let one = |moves: &[Move], c: f64| {
            let s = AvoidSpec { items: vec![it.clone()], cutter: avoid.cutter, clearance: c };
            s.hits_named(&Toolpath::new(moves.to_vec()), 0.0).expect("a verdict").is_empty()
        };
        let (mut lo, mut hi) = (0.0, 150.0);
        while hi - lo > 1e-6 {
            let c = 0.5 * (lo + hi);
            if one(lines, c) { lo = c } else { hi = c }
        }
        assert!(one(&[*m], lo - 1e-6), "{name}: a new arc is nearer to an item than its cut, {lo} mm");
    }
}

#[test]
fn each_new_arc_keeps_the_rule_on_random_jobs() {
    let mut g = Rnd(0x2545_f491_4f6c_dd1d);
    let (mut jobs, mut arcs) = (0, 0);
    for k in 0..200 {
        let wall = shape(&mut g);
        let part = Region::new(vec![Loop::new(wall.clone()).expect("the ring")]).expect("the part");
        let tabs = g.of(&[0, 2, 3]);
        let p = ContourParams {
            climb: g.of(&[true, false]),
            side: g.of(&[Side::Outside, Side::Outside, Side::Inside]),
            lead: g.of(&[Lead::None, Lead::None, Lead::Arc { radius: 1.5 }]),
            tab_count: tabs,
            blend_turns: tabs == 0 && g.of(&[true, false]),
            blend_radius: None,
            ..params(g.of(&[0.001, 0.01, 0.03, 0.1]))
        };
        let avoid = spec(items(&mut g, &wall));
        let n = check(&format!("job {k}"), &part, &p, &avoid);
        jobs += usize::from(n > 0);
        arcs += n;
    }
    // 11 jobs have 39 new arcs.
    assert!(jobs >= 8 && arcs >= 25, "{jobs} jobs with {arcs} new arcs");
}

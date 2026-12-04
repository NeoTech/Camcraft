//! #4652: the start side of the kernel 2D Pocket keeps the meaning of the
//! old planner. Inside starts at the islands or the part, Outside at the
//! outer edge, and Auto keeps the old Auto start (core first in a closed
//! pocket, the stock edge round a part in open air). Each ring is cut with
//! the uncut stock on the side that climb or conventional asks: on the
//! right of the travel for climb, on the left for conventional.
//! The readings come from the moves (`move_compare::pieces`): the first
//! ring of each path, and for each ring the material on its two sides just
//! outside the tool disc, against the area that the moves before it swept.
//! Provenance: our own design record (#4024, L7 "a move that migrates
//! keeps its output"); climb milling with the material on the right of a
//! clockwise spindle, as in any machining handbook. No vendor material
//! consulted.


use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::pathkernel::guide::Curve;

use super::fixture::R;
use super::move_compare::{Case, SAME_RING, breaches, cases_with, pieces};

/// Where the first ring of a path lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    /// On the inner walls: an island or the part.
    Inner,
    /// On the outer edge: the pocket wall or the stock edge.
    Outer,
    /// Away from each wall: the core of the area.
    Core,
}

/// The first ring of each case, by the name of its area and start side.
fn expected(name: &str) -> Start {
    let side = name.rsplit(' ').next().unwrap_or("");
    let closed = name.starts_with("square pocket") || name.starts_with("pocket with an island");
    match (side, closed) {
        ("Inside", true) if name.starts_with("square pocket") => Start::Core,
        ("Inside", _) => Start::Inner,
        ("Outside", _) => Start::Outer,
        ("Auto", true) => Start::Core,
        _ => Start::Outer,
    }
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

/// The distance of `p` to the loops `ls` (infinite for no loop).
fn to_loops(p: Point2, ls: &[&Loop]) -> f64 {
    ls.iter()
        .flat_map(|l| {
            let q = l.points();
            (0..q.len()).map(move |i| seg_dist(p, q[i], q[(i + 1) % q.len()]))
        })
        .fold(f64::INFINITY, f64::min)
}

/// The inner loops (holes) and the outer loops of `area`.
fn walls(area: &Region) -> (Vec<&Loop>, Vec<&Loop>) {
    area.loops().iter().partition(|l| !l.is_ccw())
}

fn pts(c: &Curve) -> Vec<Point2> {
    c.pts().iter().map(|q| q.at()).collect()
}

/// Where the ring `c` lies in the material `area`: on a wall when its mean
/// distance to that wall is at most the tool radius (a ring at the wall
/// runs one tool radius from it, or on the stock edge), else in the core.
fn start_of(c: &Curve, area: &Region) -> Start {
    let (inner, outer) = walls(area);
    let p = pts(c);
    let mean = |ls: &[&Loop]| p.iter().map(|q| to_loops(*q, ls)).sum::<f64>() / p.len().max(1) as f64;
    let (i, o) = (mean(&inner), mean(&outer));
    let near = R + 0.25;
    if i <= near && i < o {
        Start::Inner
    } else if o <= near {
        Start::Outer
    } else {
        Start::Core
    }
}

/// The two points just outside the tool disc on the left and the right of
/// each step of `c` (the closing step included when closed), after the
/// index of the step. On a closed
/// ring a step counts only where one point is inside the ring and the
/// other outside: on a ring narrower than the tool disc the two points
/// cross it and do not read its sides.
fn sides(c: &Curve) -> Vec<(usize, Point2, Point2)> {
    let p = pts(c);
    let n = p.len();
    let steps = if c.closed() { n } else { n.saturating_sub(1) };
    let off = 1.1 * R;
    let inside = c.closed().then(|| Loop::new(p.clone()).ok().and_then(|l| Region::new(vec![l]).ok())).flatten();
    (0..steps)
        .filter_map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let len = (b.x - a.x).hypot(b.y - a.y);
            (len > 1e-6).then(|| {
                let (nx, ny) = (-(b.y - a.y) / len * off, (b.x - a.x) / len * off);
                let m = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
                (i, Point2::new(m.x + nx, m.y + ny), Point2::new(m.x - nx, m.y - ny))
            })
        })
        .filter(|(_, l, r)| inside.as_ref().is_none_or(|g| g.contains(*l) != g.contains(*r)))
        .collect()
}

/// The polyline of a cut curve (a closed curve ends at its start).
fn walk(c: &Curve) -> Vec<Point2> {
    let mut p = pts(c);
    if c.closed() {
        p.extend(p.first().copied());
    }
    p
}

/// The steps of a cut that one swept area serves: a curve that comes back
/// near itself (a spiral) is read in chunks, each against the discs of the
/// chunks before it.
const CHUNK: usize = 16;

/// The uncut stock on the two sides of the cut `i` of `cuts`: the count of
/// its steps with the uncut stock only on the asked side (right for climb,
/// left for conventional) and only on the other side. The stock is the
/// material less the discs of the cuts before it and of the part of the
/// cut before the chunk of the step.
fn sides_of(cuts: &[Curve], i: usize, material: &Region, climb: bool) -> (usize, usize) {
    let sweep = |lines: &[Vec<Point2>]| if lines.is_empty() { Region::empty() } else { Region::sweep(lines, R * (1.0 - 1e-3)).expect("the swept area") };
    let base = sweep(&cuts[..i].iter().map(walk).collect::<Vec<_>>());
    let own = walk(&cuts[i]);
    // The discs of the part of the cut before each chunk, one area for
    // each chunk, added as the reading goes along the cut.
    let mut done: Vec<Region> = Vec::new();
    let mut from = 0usize;
    let (mut asked, mut other) = (0usize, 0usize);
    for chunk in sides(&cuts[i]).chunks(CHUNK) {
        let upto = chunk.first().map_or(0, |s| s.0 + 1).min(own.len());
        if upto >= from + 2 {
            done.push(sweep(&[own[from..upto].to_vec()]));
            from = upto - 1;
        }
        let uncut = |q: Point2| material.contains(q) && !base.contains(q) && !done.iter().any(|d| d.contains(q));
        for &(_, left, right) in chunk {
            let (want, not) = if climb { (right, left) } else { (left, right) };
            match (uncut(want), uncut(not)) {
                (true, false) => asked += 1,
                (false, true) => other += 1,
                _ => {}
            }
        }
    }
    (asked, other)
}

/// The cuts that run with the uncut stock on the wrong side: more steps
/// with the uncut stock only on the other side than on the asked side.
fn wrong_side(cuts: &[Curve], material: &Region, climb: bool) -> Vec<String> {
    (0..cuts.len())
        .filter_map(|i| {
            let (asked, other) = sides_of(cuts, i, material, climb);
            (other > asked).then(|| format!("cut {i} (k {}): uncut on the asked side {asked}, on the other side {other}", cuts[i].k()))
        })
        .collect()
}

/// The breaches of the start side law in `cases`, one line each.
fn read(cases: &[Case], climb: bool) -> Vec<String> {
    let mut bad = Vec::new();
    for c in cases {
        let want = expected(&c.name);
        let (Some(o), Some(k)) = (pieces(&c.old).0.into_iter().next().map(|r| r.curve), c.cuts.first()) else {
            bad.push(format!("{}: a path cuts no ring", c.name));
            continue;
        };
        let (so, sk) = (start_of(&o, &c.material), start_of(k, &c.material));
        let (asked, other) = sides_of(&c.cuts, 0, &c.material, climb);
        let dir = breaches(&c.old, &c.new).into_iter().filter(|b| b.1.contains("direction")).count();
        let wk = wrong_side(&c.cuts, &c.material, climb);
        eprintln!(
            "{} (climb {climb}): first ring old {so:?} kernel {sk:?} (expected {want:?}), its uncut stock on the asked side {asked}, on the other {other}; direction breaches {dir} (one ring within {SAME_RING} mm); kernel cuts on the wrong side {} of {}",
            c.name,
            wk.len(),
            c.cuts.len()
        );
        if so != want || sk != want {
            bad.push(format!("{}: the first ring is old {so:?}, kernel {sk:?}, not {want:?}", c.name));
        }
        // A first ring at a wall has the uncut stock on the asked side
        // only; a core ring has it on its two sides, or more on the asked
        // side (the turns of a spiral from the core).
        if other > asked || (want != Start::Core && (asked == 0 || other > 0)) {
            bad.push(format!("{}: the kernel's first ring has the uncut stock on the asked side {asked}, on the other side {other}", c.name));
        }
        if dir > 0 {
            bad.push(format!("{}: {dir} ring(s) of the old planner run the other way in the kernel's path", c.name));
        }
        bad.extend(wk.into_iter().map(|w| format!("{}: kernel {w}", c.name)));
    }
    bad
}

fn check(keep: impl Fn(&str) -> bool, climb: bool, count: usize) {
    let c = cases_with(keep, climb);
    assert_eq!(c.len(), count, "the cases");
    let bad = read(&c, climb);
    assert!(bad.is_empty(), "the start side law breaks:\n{}", bad.join("\n"));
}

#[test]
#[ignore = "heavy lane: motion heavy: kernel_laws (#4652: 24 old and 24 kernel pockets, a swept area for each ring; minutes in debug)"]
fn the_kernel_pocket_starts_each_side_where_the_old_planner_starts() {
    check(|_| true, true, 24);
}

#[test]
#[ignore = "heavy lane: motion heavy: kernel_laws (#4652: 12 old and 12 kernel pockets, conventional; minutes in debug)"]
fn the_kernel_pocket_starts_each_side_where_the_old_planner_starts_conventional() {
    check(|n| n.contains("Waterline"), false, 12);
}

#[test]
#[ignore = "light lane: the pocket with an island and the disc, Waterline, climb"]
fn the_kernel_pocket_starts_each_side_where_the_old_planner_starts_light() {
    check(|n| n.starts_with("pocket with an island Waterline") || n.starts_with("disc Waterline"), true, 6);
}

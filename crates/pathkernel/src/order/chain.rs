//! The sequence of the curves in the order stage (#4177): the levels of the
//! ring index in the walk's sense, and the chain order of the split pieces
//! of a band walked from the stock edge (#3934): the runs of consecutive
//! levels in one open region form a chain, and the chains are cut one
//! after the other.
//! Provenance: the chain order is ported from the Adaptive air plan of
//! `camcraft-motion` (`machining2d/adaptive/air_chain.rs`, `chains`), as
//! the design record decided for #3934; it is the return pass of
//! contour-parallel pocketing (Held, "On the Computational Geometry of
//! Pocket Machining", 1991). Our own design record
//! (`RECOMMENDED.md`, `## #4024`) "Stage 4: Order".

use crate::guide::Curve;
use crate::{Point2, seg_dist};

/// The curve indices grouped by ring index and sense, the groups in the
/// walk's order: first the curves cut before their deeper neighbours
/// (`deep[i]` false), the lowest index first; then the curves cut after
/// them, the deepest first (#4652). Each group is in the order of the
/// guide set.
pub(super) fn levels(curves: &[Curve], deep: &[bool]) -> Vec<Vec<usize>> {
    let sense = |i: usize| deep.get(i).copied().unwrap_or(false);
    let mut keys: Vec<(bool, u32)> = curves.iter().enumerate().map(|(i, c)| (sense(i), c.k())).collect();
    keys.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(if a.0 { b.1.cmp(&a.1) } else { a.1.cmp(&b.1) }));
    keys.dedup();
    keys.into_iter()
        .map(|(d, k)| (0..curves.len()).filter(|&i| sense(i) == d && curves.get(i).is_some_and(|c| c.k() == k)).collect())
        .collect()
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The chain of each run: each run of a level joins the nearest chain
/// whose last run ends within `reach` of both of its ends (one run for
/// each chain and level), else it starts a new chain. The result gives the
/// chain number of each run (chains numbered in the order they start).
/// `ends[i]` are the first and the last point of run `i` as it will be cut.
pub(super) fn chains(levels: &[Vec<usize>], ends: &[(Point2, Point2)], reach: f64) -> Vec<usize> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for runs in levels {
        let mut taken = vec![false; out.len()];
        for &run in runs {
            let Some(&(a, b)) = ends.get(run) else {
                continue;
            };
            let near = |c: &Vec<usize>| c.last().and_then(|&l| ends.get(l)).map(|&(la, lb)| dist(la, a).max(dist(lb, b)));
            let best = out
                .iter()
                .enumerate()
                .filter(|(i, _)| !taken.get(*i).copied().unwrap_or(true))
                .filter_map(|(i, c)| near(c).map(|d| (i, d)))
                .filter(|&(_, d)| d <= reach)
                .min_by(|x, y| x.1.total_cmp(&y.1));
            match best.and_then(|(i, _)| out.get_mut(i).map(|c| (i, c))) {
                Some((i, c)) => {
                    c.push(run);
                    if let Some(t) = taken.get_mut(i) {
                        *t = true;
                    }
                }
                None => out.push(vec![run]),
            }
        }
    }
    let mut id = vec![usize::MAX; ends.len()];
    for (c, runs) in out.iter().enumerate() {
        for &r in runs {
            if let Some(slot) = id.get_mut(r) {
                *slot = c;
            }
        }
    }
    id
}

/// True when the curves `a` and `b` come within `reach` of each other.
fn near(a: &Curve, b: &Curve, reach: f64) -> bool {
    let bounds = |c: &Curve| {
        c.pts().iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |m, p| {
            let q = p.at();
            (m.0.min(q.x), m.1.min(q.y), m.2.max(q.x), m.3.max(q.y))
        })
    };
    let (x, y) = (bounds(a), bounds(b));
    if x.0 > y.2 + reach || y.0 > x.2 + reach || x.1 > y.3 + reach || y.1 > x.3 + reach {
        return false;
    }
    let segs = |c: &Curve| -> Vec<(Point2, Point2)> {
        let p: Vec<Point2> = c.pts().iter().map(|q| q.at()).collect();
        let close = if c.closed() { p.first().zip(p.last()).map(|(f, l)| (*l, *f)) } else { None };
        p.windows(2).map(|w| (w[0], w[1])).chain(close).collect()
    };
    let one = |from: &Curve, to: &[(Point2, Point2)]| from.pts().iter().any(|q| to.iter().any(|(s, e)| seg_dist(q.at(), *s, *e) <= reach));
    one(a, &segs(b)) || one(b, &segs(a))
}

/// The runs that each run waits for: the runs of its own sense and of the
/// level before it in the walk (`k + 1` when `deep[i]`, the deepest first,
/// else `k - 1`) that come within `reach` of it. A ring is cut only when
/// its neighbours on the side the walk comes from are cut (the order of
/// the offset tree, Held 1991). A run never waits for a run of the other
/// sense: the walk cuts all the runs of one sense first (#4652).
pub(super) fn needs(runs: &[Curve], deep: &[bool], reach: f64) -> Vec<Vec<usize>> {
    let sense = |i: usize| deep.get(i).copied().unwrap_or(false);
    runs.iter()
        .enumerate()
        .map(|(i, c)| {
            let before = if sense(i) { c.k().checked_add(1) } else { c.k().checked_sub(1) };
            (0..runs.len())
                .filter(|&j| sense(j) == sense(i) && runs.get(j).is_some_and(|o| Some(o.k()) == before && near(c, o, reach)))
                .collect()
        })
        .collect()
}

//! Sliver blocks out of the text of a wear-compensated span (#9911).
//!
//! The centre walk is an offset polyline fitted at the operation's
//! tolerance. Between two real blocks the fit can leave a run of blocks a
//! few microns to a few hundredths long: chords at the end of a corner
//! arc, or a blend across a shallow corner. With no compensation they cut
//! nothing wrong. Under compensation the control offsets each of them, and
//! one shorter than its own offset turns about: an interference alarm, or
//! a dig. This pass removes such a run and carries its two neighbours on
//! to where they cross or touch, or sets one corner arc on two lines,
//! only when every point of the walk stays within the fit's own error.
//! What it cannot prove stays as it came.
//!
//! Provenance: plane line and circle intersection; our own bounds.

use super::contour_comp_true::{V, add, cross, dot, left, len, sub, unit};
use crate::cl::{ArcMove, ArcPlane, Move};
use crate::geo2d::Point2;
use std::f64::consts::TAU;

/// The most wear a person enters, mm (0.010 in): a block it would turn
/// about is a sliver.
const WEAR_MOST: f64 = 0.254;
/// The longest run taken out at once, blocks.
const RUN_MOST: usize = 8;

type Circle = (V, f64, bool);

/// One block, and the moves of the walk as it came that it stands for.
#[derive(Clone, Copy)]
struct Block {
    a: V,
    b: V,
    arc: Option<Circle>,
    span: (usize, usize),
    /// Original move index whose feed/kind this block preserves.
    src: usize,
    /// Tried, and nothing better was proved.
    kept: bool,
}

impl Block {
    fn new(a: V, b: V, arc: Option<Circle>, span: (usize, usize), src: usize) -> Self {
        Self { a, b, arc, span, src, kept: false }
    }

    fn tangent(&self, at: V) -> Option<V> {
        match self.arc {
            None => unit(sub(self.b, self.a)),
            Some((c, _, ccw)) => unit(sub(at, c)).map(|u| if ccw { left(u) } else { Point2::new(u.y, -u.x) }),
        }
    }

    /// The angle from the arc's start round to `p`, its own way.
    fn round_to(c: V, ccw: bool, a: V, p: V) -> f64 {
        let (u, w) = (sub(a, c), sub(p, c));
        let t = cross(u, w).atan2(dot(u, w));
        (if ccw { t } else { -t }).rem_euclid(TAU)
    }

    fn sweep(&self) -> f64 {
        self.arc.map_or(0.0, |(c, _, ccw)| Self::round_to(c, ccw, self.a, self.b))
    }

    fn length(&self) -> f64 {
        self.arc.map_or_else(|| len(sub(self.b, self.a)), |(_, r, _)| r * self.sweep())
    }

    fn points(&self) -> Vec<V> {
        let Some((c, r, ccw)) = self.arc else {
            let d = sub(self.b, self.a);
            return (0..=8).map(|i| add(self.a, d, f64::from(i) / 8.0)).collect();
        };
        let u = sub(self.a, c);
        let (t, w) = (u.y.atan2(u.x), self.sweep() * if ccw { 1.0 } else { -1.0 });
        let n = (self.length() / 0.5).ceil().clamp(8.0, 64.0) as i32;
        (0..=n)
            .map(|i| {
                let q = t + w * f64::from(i) / f64::from(n);
                Point2::new(c.x + r * q.cos(), c.y + r * q.sin())
            })
            .collect()
    }

    fn distance(&self, p: V) -> f64 {
        match self.arc {
            None => {
                let d = sub(self.b, self.a);
                let l = dot(d, d);
                let t = if l < 1e-18 { 0.0 } else { (dot(sub(p, self.a), d) / l).clamp(0.0, 1.0) };
                len(sub(p, add(self.a, d, t)))
            }
            Some((c, r, ccw)) => {
                let ends = len(sub(p, self.a)).min(len(sub(p, self.b)));
                if Self::round_to(c, ccw, self.a, p) <= self.sweep() { ends.min((len(sub(p, c)) - r).abs()) } else { ends }
            }
        }
    }
}

fn turn(a: &Block, b: &Block) -> f64 {
    match (a.tangent(a.b), b.tangent(b.a)) {
        (Some(t), Some(u)) => cross(t, u).atan2(dot(t, u)),
        _ => 0.0,
    }
}

/// Would [`WEAR_MOST`], one way or the other, turn block `k` about, or is
/// it a chord the fit left at the end of an arc? Setting that arc tangent
/// to its own chord would only make the sliver later.
fn sliver(v: &[Block], k: usize) -> bool {
    let l = v[k].length();
    if l < 2.5e-5 || v[k].arc.is_some_and(|a| a.1 <= 1.05 * WEAR_MOST) {
        return true;
    }
    let turns = [turn(&v[k - 1], &v[k]), turn(&v[k], &v[k + 1])];
    let by = |j: usize, t: f64| v[j].arc.is_some() && t.abs() > 1e-3 && t.abs() < 0.2;
    if v[k].arc.is_none() && l < 4.0 * WEAR_MOST && (by(k - 1, turns[0]) || by(k + 1, turns[1])) {
        return true;
    }
    [1.0, -1.0].iter().any(|s| {
        let taken: f64 = turns.iter().filter(|t| **t * s > 0.0).map(|t| WEAR_MOST * (0.5 * t.abs().min(3.0)).tan()).sum();
        l <= 1.1 * taken + 5e-3
    })
}

/// Where the lines or circles of two blocks cross, or all but touch.
fn meets(a: &Block, b: &Block, near: f64) -> Vec<V> {
    match (a.arc, b.arc) {
        (None, None) => {
            let (Some(d), Some(e)) = (a.tangent(a.a), b.tangent(b.a)) else { return Vec::new() };
            let den = cross(d, e);
            if den.abs() < 0.02 { Vec::new() } else { vec![add(a.a, d, cross(sub(b.a, a.a), e) / den)] }
        }
        (Some((c, r, _)), Some((k, q, _))) => {
            let d = sub(k, c);
            let (l, Some(u)) = (len(d), unit(d)) else { return Vec::new() };
            let x = (l * l + r * r - q * q) / (2.0 * l);
            let h = r * r - x * x;
            if h >= 0.0 {
                let m = add(c, u, x);
                return vec![add(m, left(u), h.sqrt()), add(m, left(u), -h.sqrt())];
            }
            let gap = (l - r - q).abs().min((l - (r - q).abs()).abs());
            if gap <= near { vec![add(c, u, r.copysign(x))] } else { Vec::new() }
        }
        (Some((c, r, _)), None) | (None, Some((c, r, _))) => {
            let line = if a.arc.is_none() { a } else { b };
            let Some(d) = line.tangent(line.a) else { return Vec::new() };
            let foot = add(line.a, d, dot(sub(c, line.a), d));
            let off = len(sub(foot, c));
            let h = r * r - off * off;
            let mut out = if h > 0.0 { vec![add(foot, d, h.sqrt()), add(foot, d, -h.sqrt())] } else { Vec::new() };
            if (r - off).abs() <= near {
                out.push(foot);
            }
            out
        }
    }
}

/// One arc touching two lines, as close to their corner as the run came.
fn corner(a: &Block, b: &Block, run: &[Block]) -> Option<[Block; 3]> {
    if a.arc.is_some() || b.arc.is_some() {
        return None;
    }
    let (d, e) = (a.tangent(a.a)?, b.tangent(b.a)?);
    let den = cross(d, e);
    if den.abs() < 0.05 {
        return None;
    }
    let p = add(a.a, d, cross(sub(b.a, a.a), e) / den);
    let u = unit(sub(e, d))?;
    let s = cross(d, u).abs();
    let m = run.iter().flat_map(Block::points).map(|q| len(sub(q, p))).fold(f64::INFINITY, f64::min);
    if s > 0.9999 || !m.is_finite() {
        return None;
    }
    let r = m * s / (1.0 - s);
    if !(r.is_finite() && r > 1.05 * WEAR_MOST) {
        return None;
    }
    let c = add(p, u, r / s);
    let (q, w) = (add(p, d, dot(sub(c, p), d)), add(p, e, dot(sub(c, p), e)));
    if len(sub(q, w)) <= 1e-6 {
        return None;
    }
    let (i, j) = (run[0].span.0, b.span.0);
    Some([
        Block::new(a.a, q, None, (a.span.0, i), a.src),
        Block::new(q, w, Some((c, r, den > 0.0)), (i, j), run[0].src),
        Block::new(w, b.b, None, b.span, b.src),
    ])
}

/// Does `new` stand for `a`, the run and `b`, everywhere within `near`?
fn stands(new: &[Block], a: &Block, b: &Block, walk: &[Block], near: f64) -> bool {
    for (n, o) in [(&new[0], a), (&new[new.len() - 1], b)] {
        let on = match (n.arc, n.tangent(n.a), o.tangent(o.a)) {
            (Some(_), _, _) => n.sweep() <= o.sweep() + 1.0,
            (None, Some(t), Some(u)) => dot(t, u) > 0.0,
            _ => false,
        };
        if !on || n.length() < 2.5e-4 {
            return false;
        }
    }
    let was = &walk[a.span.0..b.span.1];
    let far = |p: V, v: &[Block]| v.iter().map(|b| b.distance(p)).fold(f64::INFINITY, f64::min) > near;
    !was.iter().flat_map(Block::points).any(|p| far(p, new)) && !new.iter().flat_map(Block::points).any(|p| far(p, was))
}

/// The first proved way to do without the shortest run about block `k`.
fn without(v: &[Block], k: usize, walk: &[Block], near: f64, min_blocks: usize) -> Option<(usize, usize, Vec<Block>)> {
    for m in 1..=RUN_MOST.min(v.len().saturating_sub(2)) {
        for i in (k + 1).saturating_sub(m).max(1)..=k.min(v.len() - 1 - m) {
            let (a, b, run) = (&v[i - 1], &v[i + m], &v[i..i + m]);
            let mid = run[m / 2].points();
            let mid = if m % 2 == 1 { mid[mid.len() / 2] } else { mid[0] };
            let mut at = meets(a, b, near);
            at.sort_by(|p, q| len(sub(*p, mid)).total_cmp(&len(sub(*q, mid))));
            let joint = run[0].span.0;
            let two = at.into_iter().filter(|_| v.len() >= m + min_blocks).map(|x| {
                vec![
                    Block::new(a.a, x, a.arc, (a.span.0, joint), a.src),
                    Block::new(x, b.b, b.arc, (joint, b.span.1), b.src),
                ]
            });
            // One arc in place of one arc of the same size is no gain.
            let three = corner(a, b, run)
                .filter(|_| v.len() + 1 >= m + min_blocks)
                .filter(|n| m > 1 || run[0].arc.zip(n[1].arc).is_none_or(|(p, q)| (p.1 - q.1).abs() > 2.5e-3))
                .map(|n| n.to_vec());
            if let Some(new) = two.chain(three).find(|n| stands(n, a, b, walk, near)) {
                return Some((i - 1, i + m + 1, new));
            }
        }
    }
    None
}

/// Like [`without_slivers`], keeping at least `min_blocks` blocks so
/// flanking lead arcs and at least one wall block always remain (#9911).
pub(super) fn without_slivers_min(moves: &[Move], near: f64, min_blocks: usize) -> Vec<Move> {
    let xy = |q: crate::geometry::Point3| Point2::new(q.x, q.y);
    let walk: Vec<Block> = moves
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let arc = m.arc.map(|a| (a.center, len(sub(xy(m.from), a.center)), a.ccw));
            Block::new(xy(m.from), xy(m.to), arc, (i, i + 1), i)
        })
        .collect();
    let mut v = walk.clone();
    let mut k = 1;
    let edit_cap = walk.len().saturating_mul(4);
    let mut edits = 0;
    while k + 1 < v.len() && edits < edit_cap {
        if v[k].kept || !sliver(&v, k) {
            k += 1;
        } else if let Some((i, j, new)) = without(&v, k, &walk, near, min_blocks) {
            v.splice(i..j, new);
            edits += 1;
            k = i.saturating_sub(1).max(1);
        } else {
            v[k].kept = true;
            k += 1;
        }
    }
    if v.len() == moves.len() && v.iter().zip(&walk).all(|(a, b)| a.a == b.a && a.b == b.b) {
        return moves.to_vec();
    }
    v.iter()
        .map(|b| {
            let mut m = moves[b.src];
            (m.from.x, m.from.y, m.to.x, m.to.y) = (b.a.x, b.a.y, b.b.x, b.b.y);
            m.arc = b.arc.map(|(center, _, ccw)| ArcMove { center, ccw, plane: ArcPlane::Xy });
            m
        })
        .collect()
}

/// The wall's `moves` (one plane, one feed, no leads) without slivers.
/// `near` is the fit's error. Its first and last points never move.
#[cfg(test)]
pub(super) fn without_slivers(moves: &[Move], near: f64) -> Vec<Move> {
    without_slivers_min(moves, near, 1)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::geometry::Point3;

    fn line(a: (f64, f64), b: (f64, f64)) -> Move {
        Move::new(MoveKind::Feed, Point3::new(a.0, a.1, -1.0), Point3::new(b.0, b.1, -1.0), Some(100.0))
    }

    pub(in super::super) fn slivers(v: &[Move]) -> usize {
        let xy = |q: Point3| Point2::new(q.x, q.y);
        let b: Vec<Block> = v
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let arc = m.arc.map(|a| (a.center, len(sub(xy(m.from), a.center)), a.ccw));
                Block::new(xy(m.from), xy(m.to), arc, (0, 0), i)
            })
            .collect();
        (1..b.len().saturating_sub(1)).filter(|k| sliver(&b, *k)).count()
    }

    #[test]
    fn chords_at_the_end_of_a_corner_arc_go() {
        // Down x = 0, round a 0.8 mm corner, and three chords of it before the straight.
        let at = |deg: f64| (0.8 - 0.8 * deg.to_radians().cos(), 1.0 - 0.8 * deg.to_radians().sin());
        let v = [
            line((0.0, 5.0), at(0.0)),
            line(at(0.0), at(88.8)).with_arc(Point2::new(0.8, 1.0), true),
            line(at(88.8), at(89.2)),
            line(at(89.2), at(89.6)),
            line(at(89.6), at(90.0)),
            line(at(90.0), (6.0, 0.2)),
        ];
        assert_eq!(slivers(&v), 3);
        let t = without_slivers(&v, 0.015);
        assert_eq!((t.len(), slivers(&t)), (3, 0), "{t:?}");
        assert_eq!((t[0].from, t[2].to), (v[0].from, v[5].to));
        assert!(t.windows(2).all(|w| w[0].to == w[1].from));
    }

    #[test]
    fn a_stub_across_a_corner_goes_and_the_corner_is_square() {
        let v = [line((0.0, 5.0), (0.0, 0.01)), line((0.0, 0.01), (0.01, 0.0)), line((0.01, 0.0), (6.0, 0.0))];
        let t = without_slivers(&v, 0.0151);
        assert_eq!(t.len(), 2, "{t:?}");
        assert!(t[0].to.x.abs() < 1e-9 && t[0].to.y.abs() < 1e-9);
    }

    #[test]
    fn a_real_small_step_and_a_real_small_radius_stay() {
        // A 0.1 mm step in the wall, and a 0.2 mm corner radius: the drawing's, not the fit's.
        let v = [
            line((0.0, 5.0), (0.0, 0.2)),
            line((0.0, 0.2), (0.2, 0.0)).with_arc(Point2::new(0.2, 0.2), true),
            line((0.2, 0.0), (6.0, 0.0)),
            line((6.0, 0.0), (6.0, 0.1)),
            line((6.0, 0.1), (12.0, 0.1)),
        ];
        assert_eq!(without_slivers(&v, 0.0151), v);
    }

    #[test]
    fn a_tilted_synthetic_pocket_corner_loses_its_chords() {
        // Synthetic pocket corner: wall at 12 deg into an R=0.8 corner arc, three short
        // fitted chords along the end of that arc, a vertical wall, and a second R=0.8 corner.
        let r = 0.8_f64;
        let a0 = 12.0_f64.to_radians();
        let c1 = (12.0, 2.0);
        let on = |c: (f64, f64), deg: f64| (c.0 + r * deg.to_radians().cos(), c.1 + r * deg.to_radians().sin());
        let start_deg = -90.0 + 12.0;
        let p0 = on(c1, start_deg);
        let w0 = (p0.0 - 15.0 * a0.cos(), p0.1 - 15.0 * a0.sin());
        let p1 = on(c1, -9.0);
        let p2 = on(c1, -6.0);
        let p3 = on(c1, -3.0);
        let p4 = on(c1, 0.0);
        let c2 = (12.0, 3.2);
        let p5 = on(c2, 0.0);
        let p6 = on(c2, 60.0);
        let v = [
            line(w0, p0),
            line(p0, p1).with_arc(Point2::new(c1.0, c1.1), true),
            line(p1, p2),
            line(p2, p3),
            line(p3, p4),
            line(p4, p5),
            line(p5, p6).with_arc(Point2::new(c2.0, c2.1), true),
        ];
        let t = without_slivers(&v, 0.0151);
        assert!(slivers(&v) > 0 && slivers(&t) == 0, "{} {} {t:?}", slivers(&v), slivers(&t));
        assert_eq!((t[0].from, t[t.len() - 1].to), (v[0].from, v[v.len() - 1].to));
        assert!(t.windows(2).all(|w| w[0].to == w[1].from));
    }
}

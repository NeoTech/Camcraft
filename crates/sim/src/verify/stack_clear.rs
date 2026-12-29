//! Which cuts carry their shank and holder clear of the real solids. Law (c)
//! and its sweep (c3) read a height field: a column no cut has opened stands
//! as material up to the ONE top of the stock, and a part column up to that
//! top too. For a part that lies turned in its setup that is the prism over
//! its shadow, so a tool that leans over the part's own slope was convicted in
//! open air. An upright shank no wider than the cutter is never asked; a
//! leaning one always is.
//!
//! **The proof.** The bands are cylinders about the tool axis. A move is
//! clear when, over its whole reachable set (every tip position under every
//! pose of its turn, the set (c3) names), no facet of any solid comes within
//! `radius + growth + excess` of a band. The set is read by halving: at the
//! middle of a piece every point of the stack stands within `slack` of where
//! it stands anywhere in the piece (half the tip's way, plus half the turn
//! times the reach of the stack), so a facet farther than that clears the
//! whole piece, and only the others are asked again of its halves. A facet is
//! farther when its distance to the band's axis line is, or when it lies
//! whole past one of the band's end planes.
//!
//! Clear of every facet, the stack stands whole on one side of each closed
//! surface; one end of it says which. So the proof needs
//! bands that join end to end and solids that are closed shells
//! ([`super::stock_top_shell::closed_shell`]). Every doubt - no solid, an open
//! one, an arc, a rotary word, a piece still unproved at the budget - proves
//! nothing, and laws (c) and (c3) read the move as they always did.
//!
//! Provenance: swept clearance by a motion bound and bisection is textbook
//! collision checking (Ericson, "Real-Time Collision Detection", 5.5); the
//! derivation above is our own. No vendor material consulted.

use super::stock_top_shell::closed_shell;
use super::types::VerifyContext;
use crate::cl::{Move, MoveKind, Toolpath, angles_to_axis};
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::dist_seg_tri;

/// Pieces one move may be halved into before it is left unproved.
const PIECES: usize = 512;
/// Bands closer than this join, mm.
const JOIN: f64 = 1e-6;

/// The solids of [`VerifyContext::stack_solids`] that passed the gate, and
/// the tool's bands, each `(bottom over the tip, grown radius, length)`.
struct Proof<'a> {
    solids: &'a [&'a [Triangle]],
    facets: Vec<(&'a Triangle, Point3, f64)>,
    boxes: Vec<(Point3, Point3)>,
    bands: Vec<(f64, f64, f64)>,
    reach: f64,
    top: f64,
    grow: f64,
}

/// One piece of a move's reachable set: spans of the way and of the turn.
#[derive(Clone, Copy)]
struct Piece {
    way: (f64, f64),
    turn: (f64, f64),
}

/// The proof over one path, built when it is first asked.
pub(super) struct StackClear<'p, 'a> {
    path: &'p Toolpath,
    cx: &'p VerifyContext<'a>,
    proof: std::cell::OnceCell<Option<Proof<'a>>>,
    /// The letters before and after each move, as (c3) threads them.
    letters: Vec<([f64; 3], [f64; 3])>,
}

impl<'p, 'a> StackClear<'p, 'a> {
    pub(super) fn new(path: &'p Toolpath, cx: &'p VerifyContext<'a>) -> Self {
        let mut held = [0.0f64; 3];
        let letters = path.moves.iter().map(|m| {
            let next = super::sweep::held_after(m, held);
            (std::mem::replace(&mut held, next), next)
        });
        Self { path, cx, proof: std::cell::OnceCell::new(), letters: letters.collect() }
    }

    /// Whether the shank and the holder are proved clear of every solid over
    /// all of the cut at `at`.
    pub(super) fn proves(&self, at: usize) -> bool {
        let Some((m, &(from, to))) = self.path.moves.get(at).zip(self.letters.get(at)) else { return false };
        m.kind != MoveKind::Rapid
            && m.arc.is_none()
            && m.rotary.is_none()
            && self.proof.get_or_init(|| Proof::of(self.cx)).as_ref().is_some_and(|p| p.clears(m, from, to))
    }

    /// For each move: whether it leans at one of its ends and is proved
    /// clear. The laws would convict most of these, so they are asked first;
    /// an upright cut is asked only once a law names it.
    pub(super) fn leaning(&self) -> Vec<bool> {
        let leans = |(from, to): &([f64; 3], [f64; 3])| *from != [0.0; 3] || *to != [0.0; 3];
        self.letters.iter().enumerate().map(|(at, l)| leans(l) && self.proves(at)).collect()
    }
}

impl<'a> Proof<'a> {
    fn of(cx: &VerifyContext<'a>) -> Option<Self> {
        let solids = cx.stack_solids;
        let grow = cx.band_growth() + cx.model_excess;
        if solids.is_empty() || !(grow.is_finite() && grow >= 0.0) || !solids.iter().all(|s| closed_shell(s)) {
            return None;
        }
        let cutter = super::Cutter::judged(cx.tool, cx.cutter);
        let mut bands: Vec<(f64, f64, f64)> =
            cutter.shank_bands().into_iter().chain(cutter.holder_bands()).filter(|b| b.1 > 0.0 && b.2 > 0.0).collect();
        bands.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut top = bands.first()?.0;
        for &(above, r, len) in &bands {
            if !(above.is_finite() && above >= 0.0 && r.is_finite() && len.is_finite()) || above > top + JOIN {
                return None;
            }
            top = top.max(above + len);
        }
        let wide = bands.iter().fold(0.0f64, |w, b| w.max(b.1));
        for b in &mut bands {
            b.1 += grow;
        }
        let facets = solids
            .iter()
            .flat_map(|s| s.iter())
            .map(|t| {
                let c = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
                (t, c, [t.a, t.b, t.c].iter().fold(0.0f64, |w, &p| w.max(far(p, c))))
            })
            .collect();
        let boxes = solids.iter().map(|s| box_of(s)).collect();
        Some(Self { solids, facets, boxes, bands, reach: top.hypot(wide), top, grow })
    }

    /// Whether the bands clear every solid at every tip of `m` under every
    /// pose of the turn between the letters `from` and `to`.
    fn clears(&self, m: &Move, from: [f64; 3], to: [f64; 3]) -> bool {
        let long = far(m.from, m.to);
        let turn: f64 = (0..3).map(|k| (to[k] - from[k]).abs().to_radians()).sum();
        if !(long.is_finite() && turn.is_finite()) {
            return false;
        }
        let pose = |g: f64| angles_to_axis(std::array::from_fn(|k| from[k] + (to[k] - from[k]) * g));
        let mut asked = 0;
        let whole = Piece { way: (0.0, 1.0), turn: (0.0, 1.0) };
        let mut open = vec![(whole, (0..self.facets.len()).collect::<Vec<usize>>())];
        while let Some((piece, near)) = open.pop() {
            asked += 1;
            if asked > PIECES {
                return false;
            }
            let (u, g) = ((piece.way.0 + piece.way.1) / 2.0, (piece.turn.0 + piece.turn.1) / 2.0);
            let tip = along(m.from, Point3::new(m.to.x - m.from.x, m.to.y - m.from.y, m.to.z - m.from.z), u);
            let Some(a) = pose(g) else { return false };
            let a = Point3::new(a[0], a[1], a[2]);
            if asked == 1 && !self.ends_outside(along(tip, a, self.top)) {
                return false;
            }
            let (walk, swing) = (long * (piece.way.1 - piece.way.0) / 2.0, turn * (piece.turn.1 - piece.turn.0) / 2.0 * self.reach);
            let mut left = Vec::new();
            for k in near {
                match self.farther(k, tip, a, walk + swing) {
                    Some(true) => {}
                    Some(false) => left.push(k),
                    None => return false,
                }
            }
            if left.is_empty() {
                continue;
            }
            let halves = |(lo, hi): (f64, f64)| [(lo, f64::midpoint(lo, hi)), (f64::midpoint(lo, hi), hi)];
            if walk >= swing {
                open.extend(halves(piece.way).map(|way| (Piece { way, ..piece }, left.clone())));
            } else {
                open.extend(halves(piece.turn).map(|turn| (Piece { turn, ..piece }, left.clone())));
            }
        }
        true
    }

    /// How facet `k` stands to the bands at one pose: `Some(true)` farther
    /// than `slack` from every one, `Some(false)` clear but nearer, `None`
    /// where it touches one or gives no number.
    fn farther(&self, k: usize, tip: Point3, a: Point3, slack: f64) -> Option<bool> {
        let (t, mid, round) = self.facets[k];
        let mut all = true;
        for &(above, r, len) in &self.bands {
            let lo = along(tip, a, above);
            // The facet's own ball first: most facets are far.
            let s = (mid - lo).dot(a).clamp(0.0, len);
            if far(mid, along(lo, a, s)) - round - r > slack {
                continue;
            }
            let st = [t.a, t.b, t.c].map(|p| (p - lo).dot(a));
            let under = -st.iter().fold(f64::NEG_INFINITY, |w, &s| w.max(s));
            let over = st.iter().fold(f64::INFINITY, |w, &s| w.min(s)) - len;
            let ends = under.max(over) - self.grow;
            if ends > slack {
                continue;
            }
            let d = (dist_seg_tri(lo, along(lo, a, len), t) - r).max(ends);
            if d.is_nan() || d <= 0.0 {
                return None;
            }
            all &= d > slack;
        }
        Some(all)
    }

    /// Whether the stack's top end `p` stands outside every solid: past its
    /// box, or its facets wind about `p` less than half a turn of the sphere.
    fn ends_outside(&self, p: Point3) -> bool {
        self.solids.iter().zip(&self.boxes).all(|(s, (lo, hi))| {
            p.x < lo.x || p.y < lo.y || p.z < lo.z || p.x > hi.x || p.y > hi.y || p.z > hi.z || winding(s, p).abs() < 0.5
        })
    }
}

/// How often the closed shell `s` winds about `p`: 1 inside, 0 outside (the
/// solid angles of its facets, Van Oosterom and Strackee 1983, over the
/// sphere's).
fn winding(s: &[Triangle], p: Point3) -> f64 {
    let angle = |t: &Triangle| {
        let (a, b, c) = (t.a - p, t.b - p, t.c - p);
        let (la, lb, lc) = (far(t.a, p), far(t.b, p), far(t.c, p));
        2.0 * a.dot(b.cross(c)).atan2(la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb)
    };
    s.iter().map(angle).sum::<f64>() / (4.0 * std::f64::consts::PI)
}

fn along(p: Point3, d: Point3, s: f64) -> Point3 {
    Point3::new(p.x + d.x * s, p.y + d.y * s, p.z + d.z * s)
}

fn far(a: Point3, b: Point3) -> f64 {
    let d = a - b;
    d.dot(d).sqrt()
}

fn box_of(s: &[Triangle]) -> (Point3, Point3) {
    let inf = f64::INFINITY;
    s.iter().flat_map(|t| [t.a, t.b, t.c]).fold((Point3::new(inf, inf, inf), Point3::new(-inf, -inf, -inf)), |(lo, hi), p| {
        (
            Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z)),
            Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z)),
        )
    })
}

#[cfg(test)]
#[path = "stack_clear_tests.rs"]
mod tests;

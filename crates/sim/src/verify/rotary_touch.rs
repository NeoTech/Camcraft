//! Whether the flute less the budget meets the part's own facets anywhere on
//! a cutting move (#8165): the second read of the flute pass
//! ([`super::rotary_flute`]), with no ray and no pitch.
//!
//! **A stretch of the move at a time.** Each point of the tool runs on a
//! path that stays near the straight line between its ends: a turn of θ
//! bows it out by no more than (its distance from the tip) · θ² / 8. So a
//! plane that has the flute on one side at BOTH ends of a stretch, by more
//! than that bow, has it there all the way, and a facet on the other side is
//! clear of the whole stretch. The facets that no plane clears are looked at
//! in the middle of the stretch: one that meets the flute there is a strike.
//! Else the stretch is halved, with those facets alone.
//!
//! **What can be left out.** The halving ends when no point of the flute
//! moves more than [`FINE`] in the stretch, however long the move is. Each
//! pose is then within half of that of one that was looked at, so a cut that
//! is left out is no more than half of `FINE` (0.005 mm) past the budget.
//!
//! **One point speaks for a facet, or for the flute, only from the inside.**
//! A point on the flute's own skin can stand on an edge of the facet too, and
//! a ray in the plane of a step can run on an edge: float noise then says
//! either. So the point that is asked stands [`TOUCH`] and more in the flute
//! ([`cuts_through`]), and a ray on a rim is cast again ([`Skin::holds`]).
//!
//! **A flute that meets no facet** is all in the part or all out of it; one
//! point of it says which. **A flute no wider or no longer than the budget**
//! has no body; its axis is walked by the distance from the skin.
//!
//! **Where the mesh is open** at some stations, the facets are cut to their
//! pieces in the closed ones, and the pieces are read.
//!
//! Provenance: elementary geometry, worked out here: two convex sets with a
//! plane between them do not meet, and an arc of angle θ and radius ρ leaves
//! its chord by ρ (1 - cos(θ/2)), at most ρ θ² / 8. Our own design and code.

use super::rotary_body::{Body, Pose, Read, TOUCH};
use super::rotary_geom::{add_s, cross, dot, sub, unit, V3};
use super::rotary_pose::Swing;
use super::rotary_skin::{Bounds, Facet, Skin};

/// A stretch on which no point of the flute moves farther is not halved, mm.
const FINE: f64 = 0.01;
/// A plane clears a facet that stands this little behind it, mm: float noise,
/// and a flute that rides at just its budget.
const SLACK: f64 = 1e-4;
/// The widest turn of one stretch, radians.
const TURN: f64 = 0.35;
/// An edge is searched to this, mm.
const EDGE: f64 = 1e-7;
/// An edge is searched to this part of its length for a first plane.
const ROUGH: f64 = 0.05;
/// The step of the walk on a thin flute's axis past what the distance from
/// the skin allows, mm.
const WALK: f64 = 0.002;

/// The part that a flute is read against.
pub(super) struct Target<'t> {
    /// All its facets: the distance to them, and the side of a point.
    pub(super) skin: &'t Skin,
    /// What a flute can strike: the facets, or where the mesh is open at some
    /// stations their pieces in the closed ones.
    pub(super) judged: &'t Skin,
    /// The work's axis: a point, its direction, and two across it.
    pub(super) o: V3,
    pub(super) u: V3,
    pub(super) across: (V3, V3),
    /// No point of the part stands farther from the axis.
    pub(super) top: f64,
    /// Whether the mesh is closed at the point's station.
    pub(super) closed: &'t dyn Fn(V3) -> bool,
}

/// One cutting move: the tip on its straight line, the axis on its swing.
pub(super) struct Cut<'c> {
    pub(super) from: V3,
    pub(super) to: V3,
    pub(super) way: &'c Swing,
}

impl Cut<'_> {
    fn at(&self, s: f64) -> Pose {
        Pose { tip: add_s(self.from, sub(self.to, self.from), s), a: self.way.axis(s) }
    }
}

/// The tool over one stretch of a move.
struct Span {
    ends: [Pose; 2],
    mid: Pose,
    /// How far a point of it can leave the line between its ends.
    bow: f64,
    /// How far a point of it can move.
    moves: f64,
}

impl Span {
    /// Whether a plane across `g` has the body, all the way, on the near side
    /// of everything that stands at `low` or more along `g`.
    fn clears(&self, body: &Body, g: V3, low: f64) -> bool {
        dot(g, g) > 0.5 && self.ends.iter().all(|e| dot(e.far(body, g), g) + self.bow <= low + SLACK)
    }

    fn clears_box(&self, body: &Body, b: &Bounds) -> bool {
        // From the axis to the box and back, for a plane between them.
        let (lo, hi) = body.core();
        let on_axis = |q: V3| self.mid.up(dot(sub(q, self.mid.tip), self.mid.a).clamp(lo, hi));
        let q = b.nearest(on_axis(b.nearest(self.mid.up(0.5 * (lo + hi)))));
        let q = b.nearest(on_axis(q));
        let (l, g) = self.mid.level(body, q);
        l > 0.0 && self.clears(body, g, b.least(g))
    }
}

/// What one stretch says about one facet.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Clear,
    Near,
    Struck,
}

/// The lowest level of `body` on the edge from `p` to `q`, with its point and
/// the slope there, by halving on the slope's sign (the level is convex).
/// Between two slopes the mean that is level along the edge is taken. The
/// search ends at `to` mm of the edge.
fn lowest(at: &Pose, body: &Body, (p, q): (V3, V3), to: impl Fn(f64) -> f64) -> (f64, V3, V3) {
    let d = sub(q, p);
    let len = dot(d, d).sqrt();
    let read = |t: f64| {
        let x = add_s(p, d, t);
        let (l, g) = at.level(body, x);
        (l, x, g)
    };
    let (mut lo, mut hi) = (read(0.0), read(1.0));
    if dot(lo.2, d) >= 0.0 {
        return lo;
    }
    if dot(hi.2, d) <= 0.0 {
        return hi;
    }
    let (mut a, mut b) = (0.0f64, 1.0f64);
    while (b - a) * len > to(len) && lo.0.min(hi.0) >= -TOUCH {
        let m = 0.5 * (a + b);
        let x = read(m);
        if dot(x.2, d) < 0.0 { (a, lo) = (m, x) } else { (b, hi) = (m, x) }
    }
    let (sl, sh) = (-dot(lo.2, d), dot(hi.2, d));
    let w = if sl + sh > 0.0 { sh / (sl + sh) } else { 0.5 };
    let g = add_s(lo.2.map(|x| x * w), hi.2, 1.0 - w);
    let low = if lo.0 <= hi.0 { lo } else { hi };
    (low.0, low.1, unit(g).unwrap_or(low.2))
}

/// Whether the facet `t`, none of whose edges is more than [`TOUCH`] in the
/// body, cuts through it in its middle. What the facet's plane cuts of the
/// body at a level past `TOUCH` is then convex and meets no edge: it is all in
/// the facet or all out of it, and one point of it says which. That point is
/// taken of the body moved in by twice as much, so it never stands on the
/// body's own skin, where an edge of the facet can stand too.
fn cuts_through(at: &Pose, body: &Body, t: &Facet) -> bool {
    let Some((inner, n)) = body.inset(2.0 * TOUCH).zip(t.n) else { return false };
    let (p, q) = (at.far(&inner, n.map(|x| -x)), at.far(&inner, n));
    let (dp, dq) = (dot(sub(p, t.v[0]), n), dot(sub(q, t.v[0]), n));
    if dp >= 0.0 || dq <= 0.0 {
        return false;
    }
    let q = add_s(p, sub(q, p), -dp / (dq - dp));
    let side = [0, 1, 2].map(|i| dot(cross(sub(t.v[(i + 1) % 3], t.v[i]), sub(q, t.v[i])), n));
    side.iter().all(|s| *s >= 0.0) || side.iter().all(|s| *s <= 0.0)
}

/// What the stretch says about the facet.
fn look(sp: &Span, body: &Body, t: &Facet) -> Look {
    let (lo, hi) = body.heights();
    let least = |g: V3| t.v.iter().map(|v| dot(*v, g)).fold(f64::INFINITY, f64::min);
    let away = t.n.map(|n| if dot(sub(sp.mid.up(0.5 * (lo + hi)), t.v[0]), n) > 0.0 { n.map(|x| -x) } else { n });
    if let Some(g) = away
        && sp.clears(body, g, least(g))
    {
        return Look::Clear;
    }
    // A plane that clears is proved by itself, so a rough search may offer
    // it: most facets need no more.
    let edges = |to: &dyn Fn(f64) -> f64| [0, 1, 2].map(|i| lowest(&sp.mid, body, (t.v[i], t.v[(i + 1) % 3]), to));
    let nearest = |e: &[(f64, V3, V3); 3]| e.iter().fold(e[0], |a, e| if e.0 < a.0 { *e } else { a }).2;
    let g = nearest(&edges(&|len| ROUGH * len));
    if sp.clears(body, g, least(g)) {
        return Look::Clear;
    }
    let edges = edges(&|_| EDGE);
    if edges.iter().any(|e| e.0 < -TOUCH) || cuts_through(&sp.mid, body, t) {
        return Look::Struck;
    }
    let g = nearest(&edges);
    if sp.clears(body, g, least(g)) { Look::Clear } else { Look::Near }
}

impl Target<'_> {
    /// Whether the flute, read as `read` with the budget `allow`, strikes
    /// the part on the move.
    pub(super) fn strikes(&self, read: &Read, (flute, r, allow): (f64, f64, f64), cut: &Cut) -> bool {
        let turn = cut.way.turned().to_radians();
        let n = ((turn / TURN).ceil() as usize).clamp(1, 1024);
        let part = |k: usize| k as f64 / n as f64;
        let mut whole = false;
        for k in 0..n {
            let s = (part(k), part(k + 1));
            // Only the flute inside the part's outermost radius can meet it.
            let top = self.reach(cut, s, turn / n as f64, r, flute);
            whole |= top >= flute && k + 1 == n;
            if top <= 0.0 {
                continue;
            }
            let arm = top.hypot(r);
            match read {
                Read::Unknown => return false,
                Read::Thin => {
                    if self.thin(cut, s, (top, arm, allow)) {
                        return true;
                    }
                }
                Read::Body(b) => {
                    let Some(body) = b.cut(top) else { continue };
                    let sp = self.span(cut, s, arm);
                    let mut left = Vec::new();
                    self.judged.visit(|b| !sp.clears_box(&body, b), |i, _| left.push(i));
                    if self.halve(cut, s, (&body, arm), &left) {
                        return true;
                    }
                }
            }
        }
        // It met no facet. With a piece of it out past the part it is all
        // out; else one point of it at the move's end says where it is.
        let (Read::Body(body), true) = (read, whole) else { return false };
        let (lo, hi) = body.heights();
        let end = cut.at(1.0);
        let mid = end.up(0.5 * (lo + hi));
        // Its middle, or half way out to either side along the work where the
        // mesh is open there.
        let beside = |g: V3| add_s(mid, sub(end.far(body, g), mid), 0.5);
        let judged = [mid, beside(self.u), beside(self.u.map(|x| -x))].into_iter().find(|q| (self.closed)(*q));
        hi > lo && judged.is_some_and(|q| self.inside(q))
    }

    /// Whether `q` stands in the part, at a station that is judged.
    fn inside(&self, q: V3) -> bool {
        self.off(q) <= self.top && (self.closed)(q) && self.skin.holds(q, self.across)
    }

    /// The distance of `q` from the work's axis.
    fn off(&self, q: V3) -> f64 {
        let w = sub(q, self.o);
        let p = add_s(w, self.u, -dot(w, self.u));
        dot(p, p).sqrt()
    }

    fn span(&self, cut: &Cut, (s0, s1): (f64, f64), arm: f64) -> Span {
        let turn = cut.way.turned().to_radians() * (s1 - s0);
        let d = sub(cut.to, cut.from);
        Span {
            ends: [cut.at(s0), cut.at(s1)],
            mid: cut.at(0.5 * (s0 + s1)),
            bow: arm * turn * turn / 8.0,
            moves: dot(d, d).sqrt() * (s1 - s0) + arm * turn,
        }
    }

    /// How far up its axis a flute of radius `r` can meet the part on the
    /// stretch `s`, `flute` at most; 0 where it cannot. At a height z the
    /// tool stands |w + z a| from the work's axis in the stretch's middle, and
    /// no more than half its travel and z · half its turn nearer elsewhere.
    fn reach(&self, cut: &Cut, s: (f64, f64), turn: f64, r: f64, flute: f64) -> f64 {
        let m = cut.at(0.5 * (s.0 + s.1));
        let flat = |w: V3| add_s(w, self.u, -dot(w, self.u));
        let (w, a) = (flat(sub(m.tip, self.o)), flat(m.a));
        let d = sub(cut.to, cut.from);
        let lim = self.top + r + 0.5 * (s.1 - s.0) * dot(d, d).sqrt() + SLACK;
        // |w + z a|² = (lim + z · turn / 2)²: outside past the larger root.
        let h = 0.5 * turn;
        let (qa, qb, qc) = (dot(a, a) - h * h, dot(w, a) - lim * h, dot(w, w) - lim * lim);
        if qa < 1e-6 {
            return flute;
        }
        let disc = qb * qb - qa * qc;
        if disc < 0.0 { 0.0 } else { ((-qb + disc.sqrt()) / qa).clamp(0.0, flute) }
    }

    /// The stretch `s` against the facets `of`, halved where it is not plain
    /// until no point moves more than [`FINE`], however long the move is.
    fn halve(&self, cut: &Cut, s: (f64, f64), (body, arm): (&Body, f64), of: &[u32]) -> bool {
        if of.is_empty() {
            return false;
        }
        let sp = self.span(cut, s, arm);
        let mut left = Vec::new();
        for &k in of {
            match look(&sp, body, self.judged.facet(k)) {
                Look::Clear => {}
                Look::Struck => return true,
                Look::Near => left.push(k),
            }
        }
        if left.is_empty() || sp.moves <= FINE {
            return false;
        }
        halves(s).is_some_and(|h| h.into_iter().any(|s| self.halve(cut, s, (body, arm), &left)))
    }

    /// A flute no wider than the budget on the stretch `s`: whether a point of
    /// its axis stands in the part and more than `allow` from the skin.
    /// How deep a point stands (less than 0 in the air) changes by no more
    /// than the distance moved, on the axis and along the stretch alike.
    fn thin(&self, cut: &Cut, s: (f64, f64), (top, arm, allow): (f64, f64, f64)) -> bool {
        let sp = self.span(cut, s, arm);
        // No deeper than this all along the axis is clear all the stretch.
        let calm = allow - 0.5 * sp.moves;
        let (mut z, mut near) = (0.0, false);
        while z <= top {
            let q = sp.mid.up(z);
            let out = self.off(q) - self.top;
            let d = if out > 0.0 { out } else { self.skin.near(q) };
            // The side does not matter where the skin is that near.
            let deep = if d <= calm || (out <= 0.0 && self.inside(q)) { d } else { -d };
            if deep > allow {
                return true;
            }
            near |= deep > calm;
            let aim = if near { allow } else { calm };
            z += (aim - deep).max(0.0) + WALK;
        }
        // The walk leaves up to `WALK` out and the stretch half of its travel:
        // together no more than half of `FINE`.
        if !near || sp.moves <= FINE - 2.0 * WALK {
            return false;
        }
        halves(s).is_some_and(|h| h.into_iter().any(|s| self.thin(cut, s, (top, arm, allow))))
    }
}

/// The two halves of a stretch; `None` where no number stands between its ends.
fn halves((a, b): (f64, f64)) -> Option<[(f64, f64); 2]> {
    let m = 0.5 * (a + b);
    (a < m && m < b).then_some([(a, m), (m, b)])
}

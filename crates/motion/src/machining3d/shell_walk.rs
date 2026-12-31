//! How a lifted shell's cuts go down (#10235). A vertex of an offset shell
//! lands on its own tip, up to one stepdown under the level plane, so two
//! neighbours of one ring, or the ends of a link between two rings, can lie
//! a whole stepdown apart in Z and less than one tool radius apart in XY.
//! Fed straight, that is a steep dive into stock at the cutting feed.
//!
//! The law here: a feed goes down into stock no steeper than the entry's
//! ramp angle (the default ramp angle where the entry sets none).
//!
//! - A link ([`link`]) holds its height to that angle and arrives high; the
//!   pass behind it takes the rest.
//! - A pass ([`walk`]) goes down at that angle along its own line, then back
//!   and on again at its tips ([`sink`]), as the zig-zag ramp of a first
//!   entry does. Each height is at or over the tip of its vertex, so the
//!   shell's own proof (`machining3d::shell`) holds each chord; the line is
//!   the ring's, so no room is asked that the ring does not have. A helix
//!   needs that room, and its bore crosses the lifted legs.
//! - A hop over an earlier leg ([`hop`]) goes straight down only as far as
//!   the whole tool disc is proved clear, and the pass ramps on from there.
//! - A feed down through proved air stays as it was ([`open`]).
//!
//! Where the line is too short for the angle the cut stays higher, at most
//! on the level plane - the plain ladder's own cut - and the path says so. A
//! landing that cannot even ramp to its plane is plunged, by name; a tool
//! that is not centre-cutting is refused there.
//!
//! Provenance: the zig-zag ramp of public CNC handbooks, on this crate's own
//! shell law. No vendor material.

use super::level_ctx::{LevelCtx, cut};
use super::rest_standing::rest_top;
use super::shell_air::{clear_down_to, open};
use super::short_moves::POST_RESOLUTION_MM;

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::{DEFAULT_RAMP_ANGLE, MAX_ZIG_LEGS};
use crate::machining2d::seg_crosses_prior;
use crate::plunge_law;

/// Said once per path where a ring is too short for the ramp angle.
pub const SHELL_KEPT: &str = "offset shells: a ring is too short to go down to the surface at the ramp angle - it is cut higher there, at most on the level plane";

/// Said once per path where a hop lands between earlier cuts with no room.
pub const SHELL_PLUNGED: &str = "offset shells: a cut that hops over an earlier one lands where there is no room to ramp down - plunged there";

/// Height slack (mm).
const EPS: f64 = 1e-9;
/// The shortest piece of a chord a ramp turns on (mm).
const MIN_PIECE: f64 = 1e-2;

/// A cut vertex and the tip the shell gives it.
type Vertex = (Point2, f64);

fn dist(a: Point2, b: Point2) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// The most Z a feed into stock may lose per millimetre of XY.
fn grade(lvl: &LevelCtx) -> f64 {
    let ap = &lvl.p.links.approach;
    (if ap.ramp_zigs() { ap.ramp_angle } else { DEFAULT_RAMP_ANGLE }).to_radians().tan()
}

/// The leg `a -> to` in chords of at most a tool radius, each vertex on its
/// own tip - the cap is what makes the tips bound what lies between them
/// (`machining3d::shell`'s rising-leg gouge). `extra` widens only the last
/// vertex's disc. `None`: a leg over a thousand tool diameters long, or not
/// finite, is nonsense geometry and not a reason to hang.
fn chords(lvl: &LevelCtx, a: Point2, to: Point2, extra: f64) -> Option<Vec<Vertex>> {
    let n = (dist(a, to) / (lvl.p.tool_diameter * 0.5)).ceil();
    if n > 1024.0 || !n.is_finite() {
        return None;
    }
    let n = (n as usize).max(1);
    let at = |i: usize| {
        let t = i as f64 / n as f64;
        // The end is the ring's own vertex to the last digit: the proofs of
        // a cleared disc read it on the line of the level above.
        let q = if i == n { to } else { Point2::new(a.x + (to.x - a.x) * t, a.y + (to.y - a.y) * t) };
        (q, lvl.tip(q, if i == n { extra } else { 0.0 }))
    };
    Some((1..=n).map(at).collect())
}

/// Feed the shell from where the tool stands to `to`, held to the ramp
/// angle in stock: it can arrive over the tip of `to`.
pub(super) fn link(b: &mut PathBuilder, lvl: &LevelCtx, to: Point2, extra: f64) {
    let at = b.at();
    // A nonsense leg rides the plane, as the plain ladder's leg would, and
    // the plane is safe by the level law.
    let Some(leg) = chords(lvl, Point2::new(at.x, at.y), to, extra) else {
        return cut(b, lvl, to, lvl.z, false);
    };
    for (q, tip) in leg {
        let z = held(b, lvl, q, tip);
        step(b, lvl, q, z);
    }
}

/// Feed-walk a pass on the shell. The tool stands on the pass start.
pub(super) fn walk(b: &mut PathBuilder, lvl: &LevelCtx, pass: &[Point2]) {
    let at = b.at();
    let mut from = Point2::new(at.x, at.y);
    let mut line: Vec<Vertex> = Vec::new();
    for &q in pass {
        let Some(leg) = chords(lvl, from, q, 0.0) else {
            return pass.iter().for_each(|&q| link(b, lvl, q, 0.0));
        };
        line.extend(leg);
        from = q;
    }
    let line = without_short(Point3::new(at.x, at.y, at.z), &line);
    let mut ahead = line.as_slice();
    // Stock stands under the tool: a link or a hop came in over the tip.
    let stands = |b: &PathBuilder| b.at().z > lvl.tip(Point2::new(b.at().x, b.at().y), 0.0) + EPS;
    while let Some((&(q, tip), rest)) = ahead.split_first() {
        if stands(b) || held(b, lvl, q, tip) > tip + EPS {
            ahead = &ahead[sink(b, lvl, ahead)..];
            continue;
        }
        step(b, lvl, q, tip);
        if rest.is_empty() && b.at().z > tip + EPS {
            plunge(b, lvl, q, tip); // a hop onto the last vertex: no line is left to ramp on
        }
        ahead = rest;
    }
}

/// `line` without the vertices that `merge_short_feeds` takes out of the
/// finished path: each crossing below is then asked of the chord that posts.
fn without_short(start: Point3, line: &[Vertex]) -> Vec<Vertex> {
    let mut out: Vec<Vertex> = Vec::with_capacity(line.len());
    for (i, &(q, tip)) in line.iter().enumerate() {
        let (a, z) = out.last().map_or((Point2::new(start.x, start.y), start.z), |&v| v);
        if [q.x - a.x, q.y - a.y, tip - z].iter().all(|d| d.abs() < POST_RESOLUTION_MM) {
            if i + 1 < line.len() {
                continue;
            }
            out.pop();
        }
        out.push((q, tip));
    }
    out
}

/// The height a feed to `q` lands on: its tip, or the ramp angle's height
/// where the tip is steeper to reach and stock stands on the way.
fn held(b: &PathBuilder, lvl: &LevelCtx, q: Point2, tip: f64) -> f64 {
    let at = b.at();
    let a = Point2::new(at.x, at.y);
    let low = at.z - grade(lvl) * dist(a, q);
    if tip >= low - EPS || open(b, lvl, a, q, tip) { tip } else { low }
}

/// One chord onto `(q, z)`, or a hop where it would cross an earlier feed.
fn step(b: &mut PathBuilder, lvl: &LevelCtx, q: Point2, z: f64) {
    let at = b.at();
    if seg_crosses_prior(Point2::new(at.x, at.y), q, at.z, z, b.moves()) {
        hop(b, lvl, q, z);
    } else {
        cut(b, lvl, q, z, false);
    }
}

/// Over an earlier leg to `q`: down by rapid to the plunge height over the
/// material, then by feed as far as the whole tool disc is proved clear.
fn hop(b: &mut PathBuilder, lvl: &LevelCtx, q: Point2, zq: f64) {
    let at = b.at();
    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, lvl.hop_z), None);
    b.push(MoveKind::Rapid, Point3::new(q.x, q.y, lvl.hop_z), None);
    let h = lvl.p.links.approach.plunge_height;
    let top = lvl.p.material_top();
    let hz = (top + h).min(lvl.hop_z.max(top));
    if h > 0.0 && hz.is_finite() && hz < b.at().z && hz > zq {
        b.push(MoveKind::Rapid, Point3::new(q.x, q.y, hz), None);
    }
    let floor = clear_down_to(b, lvl, q, zq, top);
    b.push(MoveKind::Plunge, Point3::new(q.x, q.y, floor), Some(lvl.p.plunge_feed));
    let left = lvl.settle.get();
    if left > 0.0 && !left.is_nan() && zq >= at.z - EPS {
        let rest = (left - dist(Point2::new(at.x, at.y), q)).max(0.0);
        lvl.settle.set(if rest > 1e-6 { rest } else { 0.0 });
    }
}

/// Go down from where the tool stands along the vertices `ahead`, at the
/// ramp angle: out until the ramp meets the tips (or the line ends, meets an
/// earlier feed, or reaches the maximum ramp length), then back and out over
/// what still stands. Ends where the ramp turned, on the shell. Returns how
/// many vertices are done.
fn sink(b: &mut PathBuilder, lvl: &LevelCtx, ahead: &[Vertex]) -> usize {
    let (at, g) = (b.at(), grade(lvl));
    let ap = &lvl.p.links.approach;
    let deepest = at.z - (lvl.z - lvl.p.stepdown).max(lvl.p.bottom_z);
    // Legs too short for the angle, however often they turn: no ramp here.
    let stubby = ap.ramp_max_len > 0.0 && 2.0 * MAX_ZIG_LEGS as f64 * ap.ramp_max_len * g < deepest;
    let reach = if ap.ramp_max_len > 0.0 && !stubby { ap.ramp_max_len } else { f64::INFINITY };
    let (start, plane) = (Point2::new(at.x, at.y), lvl.z.min(at.z));
    let mut line: Vec<Vertex> = vec![(start, lvl.tip(start, 0.0).min(at.z))];
    let (mut z, mut run, mut done) = (at.z, 0.0, 0);
    for (i, &(q, tip)) in ahead.iter().enumerate() {
        let (a, low) = line[line.len() - 1];
        let d = dist(a, q);
        // Out and back must turn on the same points: `merge_short_feeds`
        // would drop another one of a pair this close on each way.
        if d < POST_RESOLUTION_MM && i + 1 < ahead.len() {
            done += 1;
            continue;
        }
        // Each height a leg of the zig can have here, then the last leg on the
        // tips and a cut kept on the plane, which the law reads apart: a
        // flat leg meets only a flat one on its own height.
        let clear = |q: Point2, tip: f64| {
            let crosses = |z0: f64, z1: f64| seg_crosses_prior(a, q, z0, z1, b.moves());
            !(crosses(z, low.min(tip)) || crosses(low, tip) || crosses(plane, plane))
        };
        let part = |f: f64| {
            let m = Point2::new(a.x + (q.x - a.x) * f, a.y + (q.y - a.y) * f);
            (f, m, if f < 1.0 { lvl.tip(m, 0.0) } else { tip })
        };
        // The whole chord, or the half or the quarter before an earlier feed.
        let most = if run + d <= reach + EPS { 1.0 } else { (reach - run) / d };
        let fits = |&(f, m, tip): &(f64, Point2, f64)| (f >= 1.0 || f * d >= MIN_PIECE) && clear(m, tip);
        let Some((f, q, tip)) = [1.0, 0.5, 0.25].into_iter().map(|s| part(s * most)).find(fits) else { break };
        let (whole, d) = (f >= 1.0, d * f);
        z = (z - g * d).max(tip);
        run += d;
        line.push((q, tip));
        done += usize::from(whole);
        if !whole || z <= tip + EPS {
            break;
        }
    }
    let low = line[0].1;
    if line.len() < 2 {
        if at.z > low + EPS && at.z > lvl.z + EPS {
            plunge(b, lvl, start, low);
            return 0;
        }
        if at.z > low + EPS {
            b.note_once(SHELL_KEPT);
        }
        let (q, tip) = ahead[0];
        hop(b, lvl, q, tip);
        if ahead.len() == 1 && b.at().z > tip + EPS {
            plunge(b, lvl, q, tip);
        }
        return 1;
    }
    let pits = shallow_pits(&line, g);
    let kept: Vec<Vertex> = line.iter().map(|&(q, tip)| (q, tip.max(plane))).collect();
    let (floor, legs) = match (zig(&pits, at.z, g).filter(|_| !stubby), zig(&kept, at.z, g)) {
        (Some(legs), _) => (&pits, legs),
        (None, Some(legs)) if !stubby || at.z <= lvl.z + EPS => (&kept, legs),
        _ => {
            plunge(b, lvl, start, low);
            return 0;
        }
    };
    if floor.iter().zip(&line).any(|(f, l)| f.1 > l.1 + EPS) {
        b.note_once(SHELL_KEPT);
    }
    let feed = ap.descent_feed(lvl.p.feed * lvl.active_feed_scale.get().clamp(0.1, 1.0));
    let mut end = 0;
    for (i, z) in legs {
        let q = floor[i].0;
        if z < b.at().z - EPS {
            b.push(MoveKind::Feed, Point3::new(q.x, q.y, z), Some(feed));
        } else {
            cut(b, lvl, q, z, false);
        }
        end = i;
    }
    for &(q, tip) in &floor[end + 1..] {
        cut(b, lvl, q, tip, false);
    }
    done
}

/// A pit of one vertex between higher ones is no line to ramp on: here it is
/// only as deep as `g` goes down into it from the lower of the two.
fn shallow_pits(line: &[Vertex], g: f64) -> Vec<Vertex> {
    let from = |i: usize, k: usize| line.get(k).map_or(f64::INFINITY, |&(q, tip)| tip - g * dist(q, line[i].0));
    line.iter().enumerate().map(|(i, &(q, tip))| (q, tip.max(from(i, i + 1).min(from(i, i.wrapping_sub(1)))))).collect()
}

/// The legs of the zig that brings each vertex of `line` down to its floor
/// from a start at `z0` on the first one, losing at most `g` per millimetre
/// into stock: the vertices passed, in order, with their heights. Each leg
/// turns one vertex past what still stands. `None`: more than
/// [`MAX_ZIG_LEGS`] times out and back.
fn zig(line: &[Vertex], z0: f64, g: f64) -> Option<Vec<(usize, f64)>> {
    let last = line.len() - 1;
    // What each vertex is cut down to so far: nothing, but the start.
    let mut cut = vec![f64::INFINITY; line.len()];
    cut[0] = z0;
    let (mut out, mut at, mut z) = (Vec::new(), 0, z0);
    for _ in 0..2 * MAX_ZIG_LEGS {
        let stands = |i: &usize| cut[*i] > line[*i].1 + EPS;
        let Some(lo) = (0..=last).find(stands) else {
            return Some(out);
        };
        let hi = (0..=last).rev().find(stands).unwrap_or(last);
        let to = if at < hi || at == 0 { (hi + 1).min(last) } else { lo.saturating_sub(1) };
        while at != to {
            let next = if to > at { at + 1 } else { at - 1 };
            let (q, floor) = line[next];
            z = floor.max(cut[next].min(z - g * dist(line[at].0, q)));
            cut[next] = z;
            out.push((next, z));
            at = next;
        }
    }
    None
}

/// No ramp fits: straight down at `q` by name, or the refusal of a tool that
/// is not centre-cutting.
fn plunge(b: &mut PathBuilder, lvl: &LevelCtx, q: Point2, tip: f64) {
    let top = rest_top(lvl, q, tip, lvl.p.material_top());
    let refused = plunge_law::guard(b, lvl.p.links.approach.center_cutting, lvl.p.tool_diameter * 0.5, q, tip, top, "a crossing hop");
    if !refused {
        b.note_once(SHELL_PLUNGED);
    }
    b.push(MoveKind::Plunge, Point3::new(q.x, q.y, tip), Some(lvl.p.plunge_feed));
}

#[cfg(test)]
#[path = "shell_walk_tests.rs"]
mod tests;

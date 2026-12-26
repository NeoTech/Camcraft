//! #9219: offset-ring fillets leave corner rest. A level-change rapid must
//! stop at the plunge height over that rest, not over the previous floor
//! as if the sharp corner had been cut.
//!
//! The column reading matches the verifier (`verify` rest chords): a flat
//! cut clears its disc down to its Z; a sloped cut clears its span only
//! at the shallower Z and its deep end at that end's Z. Samples are the
//! verifier's footprint rings. A point outside the blend's material
//! region is not stock. No region (blend off) leaves the planned top.
//! Provenance: the rapid-to-R-plane convention, applied to stock the
//! fillet did not remove. No vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::feed_start::FeedStart;
use crate::geo2d::Point2;

use super::levels::Motion;

/// Chord sagitta the verifier's rest chords use (mm).
const CHORD: f64 = 0.01;

/// Rim samples of one footprint ring, matching the verifier's disc.
const RIM: usize = 16;

/// Rings of the footprint disc out to the tool radius.
const RINGS: usize = 8;

/// One cutting chord and the Z it clears a column down to.
struct Span {
    a: Point2,
    b: Point2,
    z: f64,
}

/// Material top the rapid stops over. `mat_top` unless blend rest still
/// stands higher inside the tool disc (Auto feed-start only).
pub(super) fn rapid_top(b: &PathBuilder, xy: Point2, mat_top: f64, m: &Motion) -> f64 {
    let Some(region) = m.blend_rest.as_ref() else {
        return mat_top;
    };
    if m.links.approach.feed_start != FeedStart::Auto {
        return mat_top;
    }
    let r = m.tool_r();
    let top = m.top_z;
    if !(r.is_finite() && r > 0.0 && mat_top.is_finite() && top.is_finite() && top > mat_top) {
        return mat_top;
    }
    let r2 = (r + 1e-9) * (r + 1e-9);
    let cuts = spans(b.moves());
    let mut stand = mat_top;
    for q in footprint(xy, r) {
        if stand >= top - 1e-9 {
            break;
        }
        if !region.contains(q) {
            continue;
        }
        let z = column(&cuts, q, r2, top);
        if z > stand {
            stand = z;
        }
    }
    stand
}

/// The verifier's footprint about `c`, out to radius `d`: the centre,
/// then ring k at `d k / RINGS`.
fn footprint(c: Point2, d: f64) -> Vec<Point2> {
    let mut pts = vec![c];
    for k in 1..=RINGS {
        let rad = d * k as f64 / RINGS as f64;
        let n = (RIM * k).div_ceil(RINGS).max(1);
        for j in 0..n {
            let t = std::f64::consts::TAU * j as f64 / n as f64;
            pts.push(Point2::new(c.x + rad * t.cos(), c.y + rad * t.sin()));
        }
    }
    pts
}

/// Cutting spans of the moves already posted, deepest Z first.
fn spans(moves: &[Move]) -> Vec<Span> {
    let mut v = Vec::new();
    for m in moves {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let (z0, z1) = (m.from.z, m.to.z);
        let sloped = z0.is_finite() && z1.is_finite() && z0 != z1;
        let span = if sloped { z0.max(z1) } else { z1 };
        for (a, b) in m.chords(CHORD) {
            v.push(Span { a, b, z: span });
        }
        if sloped {
            let deep = if z1 < z0 { m.to } else { m.from };
            let p = Point2::new(deep.x, deep.y);
            v.push(Span {
                a: p,
                b: p,
                z: deep.z,
            });
        }
    }
    v.sort_by(|p, q| p.z.total_cmp(&q.z));
    v
}

/// Height of material still in q's column: the deepest posted cut that
/// reaches it, else the stock top.
fn column(cuts: &[Span], q: Point2, r2: f64, top: f64) -> f64 {
    for c in cuts {
        if c.z >= top {
            break;
        }
        if dist2(q, c.a, c.b) <= r2 {
            return c.z;
        }
    }
    top
}

fn dist2(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 && dd.is_finite() {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (p.x - a.x - t * dx, p.y - a.y - t * dy);
    ex * ex + ey * ey
}

//! Law (c4), a band in the flutes' kerf above the flutes (#5448). An
//! upright band no wider than the cutter - a plain shank of the cutter's
//! own diameter, a neck, an arbor under a wider head - stands in the
//! column the flutes cut, and law (c) excuses it there. But the flutes
//! cut only up to their own length above the tip. Where they first meet
//! a column whose top stands more than that length above them, the top
//! stays: nothing in the move reaches it, and a band whose bottom stands
//! under it meets it. The rest model reads a cut column as cleared whole,
//! whatever the flute length, so the column's top is read BEFORE the
//! move, and the flutes' reach from the height at which the tip first
//! came within a radius of it. A level pass deeper below uncut stock than
//! the flutes reach is convicted. A plunge - upright, no travel in XY -
//! never is: its flutes meet every column of their disc at the move's
//! start and clear it on the way down, so a hole cut all the way down is
//! clear. Where the start itself stands under a column's top, the fault
//! is the move that took the tool there, and that move is named: a rapid
//! by the rapid law, a feed by this one. Read on the plunge it would be
//! the stock's highest point standing over a hole whose own stock is
//! lower - a spot drill on a floor under higher walls, or in a pocket an
//! earlier operation cut. Provenance: the shop rule that the
//! axial depth of cut stays within the flute length (machine-tool
//! handbooks), read on our own rest model; no vendor source was
//! consulted.
//!
//! Law (c)'s domain, less the turned family (`Revolve`, and any path
//! cut with a stated nose radius, the turning convention): a lathe's
//! meridian has no column above a tip, and its own scans judge the
//! cut. A leaning move is read about its tip as well, the band's bottom
//! at its rim's lowest point (#1303's R·sin θ), so the reading carries on
//! across the upright tolerance with no step (#938); law (c) judges the
//! leaning band against the walls in full. One `ShankHit` per move, and
//! none on a move law (c) or (c3) already named. Part material inside
//! the cutter's own disc is the gouge laws' to name first, so the word is
//! stock.

use super::reach_points::{reach_points, reach_step};
use super::rest::Rest;
use super::types::{Mode, VerifyContext, Warning};
use super::upright::is_upright;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;

/// Rim points of each of the two rings a band's disc is read on.
const RIM: usize = 8;

/// The bands law (c) excuses upright as standing in the kerf - a
/// length, and no wider than the cutter - as `(bottom above the tip,
/// radius, length)`, shank then holder.
pub(super) fn kerf_bands(cx: &VerifyContext) -> Vec<(f64, f64, f64)> {
    let judged = super::Cutter::judged(cx.tool, cx.cutter);
    let r = cx.tool.radius;
    judged.shank_bands().into_iter().chain(judged.holder_bands()).filter(|b| b.2 > 0.0 && b.1 > 0.0 && b.1 <= r).collect()
}

/// (c4) See the module doc. `warns` - law (c)'s own list (#5381) -
/// gains a `ShankHit` on stock for each move whose kerf band meets a
/// column top above the flutes. A move named in `warns` or in `others`,
/// the laws before, is skipped: one word per move.
pub(super) fn kerf_reach(
    path: &Toolpath,
    cx: &VerifyContext,
    rest: &Rest,
    chord_tol: f64,
    others: &[Warning],
    warns: &mut Vec<Warning>,
) {
    if stands_down(cx) {
        return;
    }
    let bands = kerf_bands(cx);
    let step = reach_step(cx.tool.radius, &bands, chord_tol);
    let named: std::collections::HashSet<usize> = others
        .iter()
        .chain(warns.iter())
        .filter_map(|w| match *w {
            Warning::ShankHit { at, .. } | Warning::SweepHit { at, .. } => Some(at),
            _ => None,
        })
        .collect();
    for (i, m) in path.moves.iter().enumerate() {
        if named.contains(&i) {
            continue; // law (c) or (c3) named it: one word per move
        }
        if buried(m, cx, &bands, (chord_tol, step), &|q| rest.surface_before(q, i), &|q| rest.in_stock(q)) {
            warns.push(Warning::ShankHit { at: i, part: false });
        }
    }
}

/// Law (c)'s own domain, less the lathe's meridian: the modes (c4) is
/// silent in, here and in the re-read against the program ahead.
fn stands_down(cx: &VerifyContext) -> bool {
    matches!(cx.mode, Mode::Undercut | Mode::Engrave | Mode::Carve | Mode::Radial | Mode::Rotary | Mode::Revolve)
        // A stated nose radius marks a turning nose-centre path (M5.2 A:
        // 0.0 for every mill kind), whatever its mode.
        || (cx.tool.nose_radius.is_finite() && cx.tool.nose_radius > 0.0)
}

/// Whether one move's kerf `bands` meet a column top above the flutes:
/// `top(q)` is q's top before the move, `in_stock(q)` whether q holds
/// material at all. Shared with the re-read against the program ahead,
/// which passes the lower of this path's rest and that program's.
pub(super) fn buried(
    m: &Move,
    cx: &VerifyContext,
    bands: &[(f64, f64, f64)],
    (chord_tol, step): (f64, f64),
    top: &dyn Fn(Point2) -> f64,
    in_stock: &dyn Fn(Point2) -> bool,
) -> bool {
    let (r, flute) = (cx.tool.radius, cx.tool.flute_len);
    if bands.is_empty() || m.kind == MoveKind::Rapid || stands_down(cx) || !(flute.is_finite() && flute > 0.0) {
        return false;
    }
    // A leaning band's bottom: its foot on the axis, less its rim's dip
    // R·sin θ (#1303). A tool lying down or pointing down has no column
    // above its tip; that pose is law (c)'s alone.
    let (az, sine) = match m.axis.filter(|a| !is_upright(a)) {
        // A plunge is never convicted (module doc).
        None if plunge(m, cx.z_tol) => return false,
        None => (1.0, 0.0),
        Some(a) => {
            let len = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            if !(len.is_finite() && len > 0.0 && a[2] / len > 0.0) {
                return false;
            }
            (a[2] / len, super::tilt_band::rim_sine(&a))
        }
    };
    // #904's slack: a column at the cutter's own radius is the wall the
    // flutes passed, never the band's.
    let tol = cx.tightened(cx.gouge_tol);
    reach_points(m, chord_tol, step).into_iter().any(|(p, z)| {
        bands.iter().any(|&(above, band_r, _)| {
            let h0 = z + above * az - band_r * sine;
            // Law (c)'s Z-window skip: no column stands above the stock top.
            h0 < cx.stock_top_z
                && disc(p, band_r.min(r - tol)).any(|q| in_stock(q) && top(q) > (entry_z(m, q, r, z) + flute).max(h0) + tol)
        })
    })
}

/// A straight move with no travel in XY (within `tol`, the margin for
/// "moved in XY"). Coordinates that are not numbers are not a plunge.
fn plunge(m: &Move, tol: f64) -> bool {
    let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
    m.arc.is_none() && dx * dx + dy * dy <= tol * tol
}

/// The centre and two rings of `RIM` points, at `d` and `d / 2`.
fn disc(c: Point2, d: f64) -> impl Iterator<Item = Point2> {
    let d = if d.is_finite() && d > 0.0 { d } else { 0.0 };
    std::iter::once(c).chain((0..2 * RIM).map(move |k| {
        let (rad, t) = if k < RIM { (d, k as f64) } else { (d / 2.0, (k - RIM) as f64 + 0.5) };
        let t = std::f64::consts::TAU * t / RIM as f64;
        Point2::new(c.x + rad * t.cos(), c.y + rad * t.sin())
    }))
}

/// The tip's Z where q first came within `r` of the tip on a straight
/// move: its start when q stood within reach there, else the first
/// crossing of the reach circle, never past the sampled point's `z`. An
/// arc reads at its end's Z, as law (c) reads its points.
fn entry_z(m: &Move, q: Point2, r: f64, z: f64) -> f64 {
    if m.arc.is_some() {
        return z;
    }
    let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
    let (wx, wy) = (m.from.x - q.x, m.from.y - q.y);
    let c = wx * wx + wy * wy - r * r;
    if c <= 0.0 {
        return m.from.z;
    }
    let (a, b) = (dx * dx + dy * dy, wx * dx + wy * dy);
    let disc = b * b - a * c;
    if !(a > 0.0 && disc >= 0.0) {
        return z;
    }
    let ze = m.from.z + ((-b - disc.sqrt()) / a).clamp(0.0, 1.0) * (m.to.z - m.from.z);
    if (ze - m.from.z).abs() <= (z - m.from.z).abs() { ze } else { z }
}

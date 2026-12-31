//! Does the part lie on the grip steps of the jaws (#10033, `seat_check`)? Then a block that
//! stands lower, on the floor of the vise, does not carry it, and says nothing of its height.
//!
//! The seat counts the height of a block from the frame of the vise, and the frame of a vise
//! with a grip step is on the step. So it puts a part over a block on the floor too high, and
//! holds the vise. That hold is wrong only for a part that lies on the steps. So it goes only
//! where all of this is shown, and each doubt leaves it as it is:
//!
//! - **The part touches both steps**, at points on the ledge of each jaw that are read one by
//!   one, clear of the edge of the ledge ([`EDGE`]). No grid cell beside the ledge counts.
//! - **Nothing of it hangs under the steps**, between the jaws.
//! - **It lies flat there**: its weight is between the points that touch.
//! - **The jaws grip it on two faces**, over [`GRIP`] of height or more.
//! - **Each block that carries it stands on the floor**, with its top at the step or lower, and
//!   no block stands in a jaw. Else the finding stays as it is, with its words and its seat.
//!
//! With soft jaws the part does not reach the steps, and a block with its top over the step
//! carries the part itself: the two are held as before.
//!
//! Provenance: our own geometry over `held_stock` and the vise frame of `vise`.

use super::{Kind, Shim};
use crate::held_stock::{Held, Plan, Range, TOL};
use crate::vise::{ViseParams, ViseStyle};
use crate::vise_grip::{self, around};

/// What of a ledge is its edge, mm: a part that touches no more than this does not lie on it.
const EDGE: f64 = 1.0;
/// The least height that the jaws must grip, mm. Less is an edge and no side, as in
/// `seat_check_vise`.
const GRIP: f64 = 1.0;
/// The height of the jaws is read in this many parts.
const PARTS: u32 = 12;
/// A ledge is read on this many lines along it, and at this many steps on each line.
const LINES: u32 = 4;
const STEPS: u32 = 64;

/// The blocks of `shims` on the floor of the vise `p` at Z`frame` carry nothing when the part
/// lies on the steps of its jaws. For a vise with no soft jaws.
pub(in crate::seat_check) fn leave_out(h: &Held, p: &ViseParams, plan: &Plan, frame: f64, shims: &mut [Shim]) {
    let low = |t: &Shim| matches!(t.kind, Kind::Block { .. }) && t.carries && (t.over + p.seat_height()).abs() <= TOL && t.over + t.height <= TOL;
    let right = |t: &Shim| t.jaw <= TOL && (low(t) || !t.carries);
    if shims.iter().any(low) && shims.iter().all(right) && lies(h, p, plan, frame) {
        shims.iter_mut().for_each(|t| t.carries = false);
    }
}

/// Is it shown that the part lies on both steps, and that the jaws have it?
fn lies(h: &Held, p: &ViseParams, plan: &Plan, frame: f64) -> bool {
    let ViseStyle::SelfCentering(sc) = &p.style else { return false };
    let jaws = vise_grip::jaws(p);
    let wide = sc.grip_width - EDGE.min(0.5 * sc.grip_width);
    let long = around(0.0, p.width.min(p.jaw_width));
    // The points that touch the ledge that goes from the jaw face at `from` to its middle.
    let ledge = |from: f64, way: f64| -> Vec<(f64, f64)> {
        (1..=LINES).flat_map(|k| touched(h, plan, from + way * wide * f64::from(k) / f64::from(LINES), long, frame)).flatten().collect()
    };
    let (a, b) = (ledge(jaws.0, 1.0), ledge(jaws.1, -1.0));
    let hangs = || h.heights(plan, (around(0.0, p.width), jaws)).is_none_or(|z| z.0 < frame - TOL);
    !a.is_empty() && !b.is_empty() && over(&[a, b].concat(), h) && !hangs() && gripped(h, p, plan, frame)
}

/// The first and the last point at which the part touches the line `across` of a ledge.
fn touched(h: &Held, plan: &Plan, across: f64, long: Range, frame: f64) -> [Option<(f64, f64)>; 2] {
    let at = |k: u32| plan.world(long.0 + (long.1 - long.0) * f64::from(k) / f64::from(STEPS), across);
    let near = h.near(plan, (long, (across, across)));
    let on = |p: &(f64, f64)| near.underside(*p).is_some_and(|z| (z - frame).abs() <= TOL);
    [(0..=STEPS).map(at).find(on), (0..=STEPS).rev().map(at).find(on)]
}

/// Is the weight of the part between the points `on`, clear of each side by the grid that it
/// is read on? A side has all the points on one hand, so the weight must be there too.
fn over(on: &[(f64, f64)], h: &Held) -> bool {
    let Some(weight) = h.centre() else { return false };
    let clear = |a: &(f64, f64), b: &(f64, f64)| {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let long = x.hypot(y);
        let off = |p: &(f64, f64)| (x * (p.1 - a.1) - y * (p.0 - a.0)) / long;
        long <= TOL || on.iter().any(|p| off(p) < -TOL) || off(&weight) > h.cell()
    };
    on.iter().all(|a| on.iter().all(|b| clear(a, b)))
}

/// Do both jaws touch the part on faces, over [`GRIP`] of height or more?
fn gripped(h: &Held, p: &ViseParams, plan: &Plan, frame: f64) -> bool {
    let (jaws, wide, reach) = (vise_grip::jaws(p), around(0.0, p.jaw_width), vise_grip::jaw_reach(p));
    let part = reach / f64::from(PARTS);
    let touch = |z: Range| h.faces(plan, z, wide).ok().flatten().is_some_and(|on| (on.0 - jaws.0).abs() <= TOL && (jaws.1 - on.1).abs() <= TOL);
    let touched = |k: &u32| touch((frame + f64::from(*k) * part, frame + f64::from(k + 1) * part));
    // The first and the last part that are touched can be touched on an end of them only.
    let high = (0..PARTS).filter(touched).map(|_| part).sum::<f64>() - 2.0 * part;
    // Over the whole height too: no part of it stands in a jaw.
    high >= GRIP && touch((frame, frame + reach)) && vise_grip::on_faces(h, plan, (frame, frame + reach), wide) == Ok(true)
}

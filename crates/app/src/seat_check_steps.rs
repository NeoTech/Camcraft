//! The steps that seat a built-in vise again, with the parallels and the blocks in it
//! (`seat_check_vise`), and the refusal where two pieces would stand in one place.
//! Provenance: our own geometry over `vise_grip` and the vise frame.

use super::super::shims::{Kind, Shim};
use super::super::{Finding, Steel, Step};
use crate::accessory::Accessory;
use crate::held_stock::{Foot, Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};

/// The steps that stand vise `v` and its parallels at the floor height
/// `to.0`, closed on the faces `on` (unless they touch already, `to.1`).
pub(super) fn steps(f: &mut Finding, v: &Steel, p: &ViseParams, plan: &Plan, shims: &[Shim], on: Range, to: (f64, bool)) {
    let (closed, mut at) = if to.1 { (p.clone(), v.at) } else { vise_grip::closed_on(p, plan, &v.at, on) };
    at.pos.z = to.0;
    if !to.1 {
        if (closed.opening - p.opening).abs() > TOL {
            f.opening = Some((p.opening, closed.opening));
        }
        if let Err(why) = closed.check() {
            f.refusal = Some(why);
        }
        f.steps.push(Step::Vise(v.name.clone(), Box::new(closed.clone())));
    }
    f.steps.push(Step::Move(v.name.clone(), at));
    // The steel of each piece after the seat, and does the seat move it. Two
    // pieces never end in one place: the machine does not allow it, and the
    // seat refuses by name (#9461). A piece that stands right keeps its place,
    // so only a mover can bring two together.
    let mut after: Vec<(bool, Vec<Foot>, &Shim)> = Vec::new();
    for t in shims {
        let mut pose = t.steel.at;
        pose.pos.z = to.0;
        let moves = matches!(t.kind, Kind::Bars { .. }) && (!to.1 || t.jaw > TOL);
        let mut gap = if let Kind::Bars { spacing, .. } = t.kind { spacing } else { 0.0 };
        if let Kind::Bars { rails: Rails { thickness, length, along }, spacing, .. } = t.kind && moves {
            // The seat moves the pair to the middle of the jaws, also when they
            // touch the stock already: a pair that stood in a jaw must leave it
            // (#9447), else the seat button does not end the hold. A pair that
            // stands right keeps its place when the jaws touch already.
            let jaws = vise_grip::jaws(p);
            let mid = if to.1 { 0.5 * (jaws.0 + jaws.1) } else { 0.5 * (on.0 + on.1) };
            (pose.pos.x, pose.pos.y) = plan.world(along, mid);
            // A pair that spans the opening stands against both jaws again; one
            // wider than the opening is made to fit it, so the seat ends the
            // hold. The span is read against the opening after the close: a pair
            // that fits the jaws now fits the closed vise too.
            if spacing + 2.0 * thickness > closed.opening + TOL || (!to.1 && (spacing + 2.0 * thickness - p.opening).abs() <= TOL) {
                let pair = Accessory::Parallels { height: t.height, thickness, length, spacing: closed.opening - 2.0 * thickness };
                if let Err(why) = pair.check() {
                    f.refusal = Some(why);
                }
                gap = closed.opening - 2.0 * thickness;
                f.steps.push(Step::Accessory(t.steel.name.clone(), pair));
            }
        }
        // The feet of the piece after the seat, in the plan of the vise. A
        // block keeps its own frame: its corners go through both frames, so a
        // turned block reads as it lies (#9461).
        let (x, y) = plan.local(pose.pos.x, pose.pos.y);
        let feet = match &t.kind {
            Kind::Bars { rails, .. } => {
                let bar = |side: f64| (around(x, rails.length), around(y + side * 0.5 * (gap + rails.thickness), rails.thickness));
                vec![bar(-1.0), bar(1.0)]
            }
            Kind::Block { plan: Some(q), foot } => {
                let corners = [(foot.0.0, foot.1.0), (foot.0.0, foot.1.1), (foot.0.1, foot.1.0), (foot.0.1, foot.1.1)]
                    .map(|(u, w)| q.world(u, w))
                    .map(|(wx, wy)| plan.local(wx, wy));
                let (mut a0, mut a1, mut b0, mut b1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
                for (u, w) in corners {
                    (a0, a1, b0, b1) = (a0.min(u), a1.max(u), b0.min(w), b1.max(w));
                }
                vec![((a0, a1), (b0, b1))]
            }
            // A block that carries nothing has no plan of its own (tilted, or
            // upside down): it keeps no feet in the vise plan, and its origin
            // is over the part, so a Move step would drive its steel into the
            // vise base (#9721 review, BLOCKER 2). It is not seated: it keeps
            // its drawn place.
            Kind::Block { plan: None, .. } => Vec::new(),
        };
        after.push((moves, feet, t));
        // #9721 review, BLOCKER 2: a block that carries nothing must not move
        // either. The seat never makes a job that posts where the block was
        // held before with it in another place.
        let seats_it = t.counts() && !matches!(t.kind, Kind::Block { plan: None, .. });
        if seats_it {
            f.steps.push(Step::Move(t.steel.name.clone(), pose));
        }
    }
    // Two pieces that would stand in one place after the seat: the seat
    // refuses by name, and the word names the two pieces (#9461).
    let meet = |a: Range, b: Range| a.1.min(b.1) - a.0.max(b.0) > TOL;
    let hit = |a: &[Foot], b: &[Foot]| a.iter().any(|p| b.iter().any(|q| meet(p.0, q.0) && meet(p.1, q.1)));
    let clash = after.iter().enumerate().find_map(|(k, a)| after[k + 1..].iter().find(|b| (a.0 || b.0) && hit(&a.1, &b.1)).map(|b| (a, b)));
    if let Some((a, b)) = clash {
        f.refusal = Some(if a.2.word() == "parallels" && b.2.word() == "parallels" {
            "two pairs of parallels would stand in one place: move one pair aside by hand, then seat again".to_owned()
        } else {
            format!(
                "the {} '{}' and the {} '{}' would stand in one place: move one aside by hand, then seat again",
                a.2.word(),
                a.2.steel.name,
                b.2.word(),
                b.2.steel.name
            )
        });
    }
}

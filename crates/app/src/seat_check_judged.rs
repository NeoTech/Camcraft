//! The questions to the steel of one setup (`seat_check`): each kind of
//! workholding by its own rule, then who carries the piece.
//! Provenance: our own design over the rules of its sibling files.

use super::{Finding, Scene, Steel, beside, carriers, other, vise_seat};
use crate::held_stock::Plan;

/// The names of the vises, chucks and plates with a mod vise, after their judgment.
pub(super) struct Judged {
    /// What has the piece by its own rule, and what keeps its own hold because it lost the
    /// piece: `beside` and the carriers give these no other words.
    pub(super) named: Vec<String>,
    /// Only what has the stock where it stands now. One that lost it holds nothing, so it
    /// makes no loose clamp a warning (#8387).
    pub(super) have: Vec<String>,
}

/// Judge the steel in `s`.
pub(super) fn steel(s: &Scene, out: &mut Vec<Finding>) -> Judged {
    // What can hold the piece besides a vise: a chuck, or a mod vise under it.
    let chuck_of = |t: &Steel| t.def.accessory.clone().filter(crate::accessory::chuck::is_chuck);
    let mod_vise = |t: &Steel| {
        let blocks = |o: &Steel| o.def.mod_jaw.is_some() && o.def.plate.mount.as_ref().is_some_and(|m| m.plate == t.name);
        t.def.plate.plate.is_some() && s.tagged.iter().any(blocks) && carriers::under_the_piece(s, t)
    };
    let gripped = s.tagged.iter().any(|t| chuck_of(t).is_some() || mod_vise(t));
    let laid = s.tagged.iter().any(|t| carriers::carry(&t.def) != carriers::Carry::Never && carriers::under_the_piece(s, t));
    let (vises, mut holders) = vise_seat::judge_all(s, gripped || laid);
    out.extend(vises);
    // Tilted steel is not judged. It has the setup's own stock only where it is at it.
    let there = |t: &Steel| !s.held.is_own() || Plan::of(&t.at).is_some() || beside::meets(s, t);
    holders.retain(|t| there(t));
    // First what has the stock, so that the order of the fixtures changes no answer.
    // A chuck at a stock that is taken over keeps its hold.
    let lost = |t: &Steel| chuck_of(t).map_or_else(|| other::left_the_blocks(s, t), |a| s.held.is_own() && other::left_the_jaws(s, t, &a));
    // At the own stock, one that lost it carries nothing, whatever its own finding is.
    let has = |t: &Steel| there(t) && !(s.held.is_own() && lost(t));
    // A chuck that is held for that: its words stay, and `beside` gives it no others.
    let mut named = Vec::new();
    // A plate that its mod vise judged keeps that judgment alone: the carrier question
    // does not judge the same steel again (#8459 review).
    let mut said = Vec::new();
    let held = !holders.is_empty() || s.tagged.iter().any(|t| (chuck_of(t).is_some() || mod_vise(t)) && there(t) && !lost(t));
    for t in &s.tagged {
        if let Some(a) = chuck_of(t) {
            if lost(t) && (held || s.tagged.iter().any(|o| beside::lies_on(s, o))) {
                out.push(super::note(s, t, "it holds nothing: no stock stands in its jaws"));
                continue;
            }
            let found = other::chuck(s, t, &a);
            match beside::perhaps(s).filter(|_| lost(t)) {
                Some(o) => out.push(s.unchecked(&t.name, beside::can_hold("no stock stands in its jaws", o))),
                None => {
                    named.extend(lost(t).then(|| t.name.clone()));
                    out.extend(found);
                }
            }
        } else if let Some(plate) = t.def.plate.plate.as_ref().filter(|_| mod_vise(t)) {
            out.extend(other::mod_vise(s, t, plate, held));
            if !has(t) {
                said.push(t.name.clone());
            }
        } else {
            continue;
        }
        if has(t) {
            holders.push(t);
        }
    }
    out.extend(carriers::judge(s, &holders, &said));
    out.extend(carriers::stack(s));
    named.extend(holders.iter().map(|t| t.name.clone()));
    // A chuck or a mod vise at a stock that is taken over is a holder above also when that
    // stock is not in its jaws.
    let left = |t: &Steel| chuck_of(t).map_or_else(|| t.def.vise.is_none() && other::left_the_blocks(s, t), |a| other::left_the_jaws(s, t, &a));
    let at_it = |t: &Steel| Plan::of(&t.at).is_some() || beside::meets(s, t);
    let have = holders.iter().filter(|t| at_it(t) && !left(t)).map(|t| t.name.clone()).collect();
    Judged { named, have }
}

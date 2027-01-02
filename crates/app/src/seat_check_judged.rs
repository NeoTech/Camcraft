//! The questions to the steel of one setup (`seat_check`): each kind of
//! workholding by its own rule, then who carries the piece.
//! Provenance: our own design over the rules of its sibling files.

use super::{Finding, Level, Scene, Steel, beside, carriers, grip, other, vise_seat};
use crate::held_stock::Plan;
use crate::modvise::JawParams;

/// Judge the steel in `s`. The names of what has the piece: the vises, chucks and
/// plates with a mod vise. A chuck that is held because it lost an own stock is named too.
///
/// Where the stock is bodies that stand apart, a word on a small grip goes when the body
/// with the part, read by itself, has none on that fixture (#9505). No word is added and
/// no length changes, and no other finding is asked again.
pub(super) fn steel(s: &Scene, out: &mut Vec<Finding>) -> Vec<String> {
    let start = out.len();
    let holders = of_steel(s, out);
    let said = |f: &Finding| f.kind == grip::GRIP_SMALL;
    if out.iter().skip(start).any(said)
        && let Some(held) = s.held.with_the_body_alone()
    {
        let alone = Scene { world: s.world, held, all: s.all, tagged: s.tagged.clone(), setup: s.setup.clone(), word: s.word.clone() };
        let mut there = Vec::new();
        of_steel(&alone, &mut there);
        let mut at = 0;
        out.retain(|f| {
            at += 1;
            at <= start || !said(f) || there.iter().any(|t| said(t) && t.fixture == f.fixture)
        });
    }
    holders
}

/// [`steel`] as the stock of `s` reads.
fn of_steel(s: &Scene, out: &mut Vec<Finding>) -> Vec<String> {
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
    // Only a holder that really holds the stock hushes the small grip of other steel: it
    // stands upright, it has the stock, and it has no hold of its own.
    let upright = |t: &Steel| Plan::of(&t.at).is_some();
    let sound = |t: &Steel, found: &[Finding]| !found.iter().any(|f| f.fixture == t.name && f.level == Level::Hold);
    let vise_holds = holders.iter().any(|v| upright(v) && sound(v, out.as_slice()));
    // What is read of a chuck here is kept, so that no chuck is read twice.
    let mut read: Vec<(&str, Vec<Finding>)> = Vec::new();
    let chuck_holds = s.tagged.iter().any(|t| {
        let Some(a) = chuck_of(t).filter(|a| upright(t) && !other::left_the_jaws(s, t, a)) else { return false };
        let found = other::chuck(s, t, &a);
        let holds = sound(t, &found);
        read.push((t.name.as_str(), found));
        holds
    });
    let clamped = vise_holds || chuck_holds;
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
            let found = match read.iter().position(|r| r.0 == t.name) {
                Some(i) => read.swap_remove(i).1,
                None => other::chuck(s, t, &a),
            };
            match beside::perhaps(s).filter(|_| lost(t)) {
                Some(o) => out.push(s.unchecked(&t.name, beside::can_hold("no stock stands in its jaws", o))),
                None => {
                    named.extend(lost(t).then(|| t.name.clone()));
                    out.extend(found);
                }
            }
        } else if let Some(plate) = t.def.plate.plate.as_ref().filter(|_| mod_vise(t)) {
            let found = other::mod_vise(s, t, plate, held);
            if found.is_none() && !clamped {
                out.extend(blocks_grip(s, t));
            }
            out.extend(found);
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
    // A mod vise clamps by blocks that stand against each other.
    let blocks_hold = |t: &Steel| {
        let jaws: Vec<&Steel> = touching_blocks(s, t).into_iter().map(|j| j.0).collect();
        upright(t) && sound(t, out.as_slice()) && other::jaws_oppose(&jaws)
    };
    let clamped = clamped || holders.iter().any(|t| t.def.plate.plate.is_some() && blocks_hold(t));
    out.extend(carriers::judge(s, &holders, &said, clamped));
    out.extend(carriers::sliver::judge(s, &holders, &said, clamped));
    out.extend(carriers::stack(s));
    named.extend(holders.iter().map(|t| t.name.clone()));
    named
}

/// The small grip of the mod vise blocks on plate `t` (#9505), of those that touch the
/// stock, where they grip it from opposite sides.
fn blocks_grip(s: &Scene, t: &Steel) -> Option<Finding> {
    let jaws = touching_blocks(s, t);
    if !other::jaws_oppose(&jaws.iter().map(|j| j.0).collect::<Vec<_>>()) {
        return None;
    }
    let blocks: Vec<_> = jaws.iter().map(|j| (&j.0.at, j.1)).collect();
    grip::said(s, &t.name, grip::holders::of_blocks(s, &blocks), "between its blocks")
}

/// The mod vise blocks on plate `t` that touch the stock.
fn touching_blocks<'a>(s: &'a Scene, t: &Steel) -> Vec<(&'a Steel, &'a JawParams)> {
    let touches = |j: &(&Steel, &JawParams)| other::block_gap(s, j.1, &j.0.at).is_some_and(|gap| gap.abs() <= s.held.tol);
    other::blocks_on(s, t).into_iter().filter(touches).collect()
}

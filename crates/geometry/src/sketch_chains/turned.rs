//! Provenance: our own rule for when the nesting depth of a closed loop may give its side (#10159).
//!
//! The even-odd reading counts each loop round a loop. One loop more, such as a sheet frame or an
//! outline that is drawn twice, turns each side inside it round. The lines do not say which loop is
//! a frame. So a loop has a sure side only when the cut states each loop round it, and when no two
//! of them lie on each other.

use super::{ChainId, ClosedChain, SketchChains, chain_length};
use std::collections::{HashMap, HashSet};

/// Two loops lie on each other when the mean distance between them is at most this, in millimetres.
pub const ON_EACH_OTHER: f64 = 0.5;

/// The loops that a cut takes.
#[derive(Clone, Copy, Debug)]
pub enum Taken<'a> {
    /// The whole drawing: each loop is cut, and none is stated by itself.
    Whole,
    /// These loops, each stated by a pick of it or of its layer.
    Picked(&'a HashSet<ChainId>),
}

/// Why the nesting gives a loop no sure side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    /// `inner` lies on `outer`, the loop round it: one outline that is drawn twice.
    Twice { outer: ChainId, inner: ChainId },
    /// The cut does not take `outer`, the outermost such loop round this one, and `more` others.
    NotTaken { outer: ChainId, more: usize },
    /// The cut takes the whole drawing, and loops stand in each other three deep or more in
    /// `outer`: it can be an outline round a window with a part in it, or a frame round a part
    /// with holes.
    Whole { outer: ChainId },
}

/// What a loop gets from the loops round it.
#[derive(Clone, Copy)]
struct Round {
    root: ChainId,
    twice: Option<(ChainId, ChainId)>,
    /// The outermost loop that the cut does not take, of this loop and those round it, and how many.
    free: Option<(ChainId, usize)>,
}

/// Each closed loop of `chains` with an outer or hole reading that a cut of `taken` must not use,
/// and why. A loop with an ambiguous nesting has its own error and is not here.
#[must_use]
pub fn turned(chains: &SketchChains, taken: Taken<'_>) -> HashMap<ChainId, Turned> {
    let all: HashMap<ChainId, &ClosedChain> = chains.closed.iter().map(|c| (c.id, c)).collect();
    let mut length: HashMap<ChainId, f64> = HashMap::new();
    let mut loops: Vec<_> = chains.closed.iter().filter_map(|c| Some((c, *c.nesting.as_ref().ok()?))).collect();
    // A loop comes after the loops round it.
    loops.sort_by_key(|(_, n)| n.depth);
    let mut round: HashMap<ChainId, Round> = HashMap::new();
    let mut deepest: HashMap<ChainId, usize> = HashMap::new();
    let mut out = HashMap::new();
    for (chain, nesting) in &loops {
        let id = chain.id;
        let outer = nesting.parent.and_then(|p| Some((p, *round.get(&p)?)));
        let (root, twice, free) = match outer {
            None => (id, None, None),
            Some((parent, r)) => {
                let on = all.get(&parent).is_some_and(|p| {
                    let around = *length.entry(parent).or_insert_with(|| chain_length(&p.segments));
                    p.area - chain.area <= ON_EACH_OTHER * around
                });
                (r.root, r.twice.or(on.then_some((parent, id))), r.free)
            }
        };
        let why = match (twice, free) {
            (Some((outer, inner)), _) => Some(Turned::Twice { outer, inner }),
            (None, Some((outer, n))) => Some(Turned::NotTaken { outer, more: n - 1 }),
            (None, None) => None,
        };
        if let Some(why) = why {
            out.insert(id, why);
        }
        let own = matches!(taken, Taken::Picked(ids) if !ids.contains(&id));
        let free = match (free, own) {
            (Some((first, n)), _) => Some((first, n + usize::from(own))),
            (None, true) => Some((id, 1)),
            (None, false) => None,
        };
        round.insert(id, Round { root, twice, free });
        let deep = deepest.entry(root).or_default();
        *deep = (*deep).max(nesting.depth);
    }
    if matches!(taken, Taken::Whole) {
        for (chain, nesting) in &loops {
            let Some(Round { root, .. }) = round.get(&chain.id) else { continue };
            if nesting.depth > 0 && deepest.get(root).is_some_and(|d| *d >= 2) {
                out.entry(chain.id).or_insert(Turned::Whole { outer: *root });
            }
        }
    }
    out
}

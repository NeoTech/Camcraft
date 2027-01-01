//! The scoped salt of #9437: Entry Arc now caps steep descending moves
//! (splitting true G18/G19 arcs and capping oblique chords) at `plunge_feed`.
//! Saved operations with an Entry Arc whose descent feed exceeds `plunge_feed`
//! can carry the old full-speed entry under `OpStatus::Ok`, so they read
//! `Stale` once and refuse to post until regenerated.
//! Provenance: our own staleness design (`stamp`, `#3704`); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Links;
use crate::machining3d::Entry3D;

fn has_arc(entry: Entry3D, links: &Links, feed: f64, plunge_feed: f64) -> bool {
    let uses_arc = entry == Entry3D::Arc || links.transition == Some(Entry3D::Arc);
    let pf = links.approach.plunge(plunge_feed);
    let df = links.approach.descent_feed(feed);
    uses_arc && pf.is_finite() && pf > 0.0 && (df > pf || feed > pf)
}

/// Whether this op can emit an Entry Arc capped by #9437.
pub(super) fn applies(params: &OpParams) -> bool {
    match params {
        OpParams::Contour { entry, links, feed, plunge_feed, .. }
        | OpParams::Pocket { entry, links, feed, plunge_feed, .. }
        | OpParams::Adaptive2D { entry, links, feed, plunge_feed, .. }
        | OpParams::Offset2D { entry, links, feed, plunge_feed, .. }
        | OpParams::Circular { entry, links, feed, plunge_feed, .. }
        | OpParams::Slot { entry, links, feed, plunge_feed, .. }
        | OpParams::Pocket3D { entry, links, feed, plunge_feed, .. }
        | OpParams::RotaryOffset { entry, links, feed, plunge_feed, .. }
        | OpParams::MultiAxisRough { entry, links, feed, plunge_feed, .. } => {
            has_arc(*entry, links, *feed, *plunge_feed)
        }
        _ => false,
    }
}

/// Write the #9437 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"entry-arc-down-feed-cap-9437");
    }
}

#[cfg(test)]
thread_local! {
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn hash_with(params: &OpParams, skip: bool) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        SKIP_SALT.with(|s| s.set(skip));
        write(params, &mut h);
        SKIP_SALT.with(|s| s.set(false));
        h.finish()
    }

    #[test]
    fn salts_only_arc_entries_faster_than_plunge() {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { entry, feed, plunge_feed, .. } = &mut p {
            *entry = Entry3D::Arc;
            *feed = 800.0;
            *plunge_feed = 200.0;
        }
        assert_ne!(hash_with(&p, false), hash_with(&p, true), "steep arc entry must be salted");

        if let OpParams::Contour { plunge_feed, .. } = &mut p {
            *plunge_feed = 800.0;
        }
        assert_eq!(hash_with(&p, false), hash_with(&p, true), "plunge >= feed must not be salted");

        if let OpParams::Contour { entry, plunge_feed, .. } = &mut p {
            *entry = Entry3D::Helix;
            *plunge_feed = 200.0;
        }
        assert_eq!(hash_with(&p, false), hash_with(&p, true), "helix entry must not be salted");
    }
}

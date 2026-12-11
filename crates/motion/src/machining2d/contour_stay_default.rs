//! #6548: a closed ring steps down in place between levels. A closed ring
//! ends on its own seam, so the retract to the clearance plane and the rapid
//! back over it is a lap of air; where the keep-down law
//! (`contour_link::plan_links`) proves the descent, the ring stays down. The
//! application asks for it with the op's level link `Auto`.
//! Provenance: standard multi-depth contour practice (descend where the cut
//! ends, retract only to cross), our own law; no vendor material.

use super::ContourParams;
use crate::links::Link;

/// The params with the level link kept down, when the op asks for it
/// (`Approach::stay_down_closed`), states `Clearance`, and no other choice
/// refuses a keep-down link: no standing tab, no overlap past the seam, no
/// control-side compensation (it needs a lead for every engagement), no
/// picked exit point, and one ring only: a keep-down schedule cuts each ring
/// to its floor before the next, and a second ring is cut level by level so
/// that the shank and holder never stand deep beside uncut stock.
/// `None` keeps the stated link.
pub(super) fn promote(p: &ContourParams, exit_picked: bool, rings: usize) -> Option<ContourParams> {
    let a = &p.links.approach;
    let applies = a.stay_down_closed
        && p.links.level == Link::Clearance
        && p.tab_count == 0
        && a.overlap <= 0.0
        && !a.compensation.in_control()
        && !exit_picked
        && rings == 1;
    applies.then(|| {
        let mut q = p.clone();
        q.links.level = Link::KeepDown;
        q
    })
}

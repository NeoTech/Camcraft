//! #6548: a closed ring steps down in place between levels. The stored level
//! link is the default `Clearance` for every op that never chose one, and a
//! closed ring ends on its own seam, so the retract to the clearance plane
//! and the rapid back over it is a lap of air; where the keep-down law
//! (`contour_link::plan_links`) proves the descent, the ring stays down.
//! Provenance: standard multi-depth contour practice (descend where the cut
//! ends, retract only to cross), our own law; no vendor material.

use super::ContourParams;
use crate::links::Link;

/// The params with the level link kept down, when the op asks for it
/// (`Approach::stay_down_closed`), states `Clearance`, and no other choice
/// refuses a keep-down link: no standing tab, no overlap past the seam, no
/// control-side compensation (it needs a lead for every engagement), no
/// picked exit point. `None` keeps the stated link.
pub(super) fn promote(p: &ContourParams, exit_picked: bool) -> Option<ContourParams> {
    let a = &p.links.approach;
    let applies = a.stay_down_closed
        && p.links.level == Link::Clearance
        && p.tab_count == 0
        && a.overlap <= 0.0
        && !a.compensation.in_control()
        && !exit_picked;
    applies.then(|| {
        let mut q = p.clone();
        q.links.level = Link::KeepDown;
        q
    })
}

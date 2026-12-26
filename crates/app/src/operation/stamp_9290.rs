//! The scoped salt of #9290: in a Circular vault with Pass start Auto and a
//! Keep-down link, the first helix between two levels of a ring started at
//! the level above, and cut the core beside the ring deeper than one
//! stepdown. Such a vault with a transition reads Stale once. A vault without
//! a transition, a flat Circular, and a vault with Pass start Inside or
//! Outside keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #9237 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::PassStart;

/// Whether #9290 can change this operation's path.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Circular { vault: true, pass_start: PassStart::Auto, links, .. } if links.transition.is_some())
}

/// Write the #9290 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"circular-vault-auto-first-helix-9290");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9290): digest as a document saved before the salt did.
    static SKIP_9290: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9290.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::machining2d::PassStart;
    use crate::machining3d::Entry3D;
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    const TOOL: &str = "EM-1000-4FL";

    fn circular(vault: bool, start: PassStart, link: Option<Entry3D>) -> OpParams {
        let mut p = seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { vault: v, pass_start, links, .. } = &mut p {
            links.transition = link;
            *v = vault;
            *pass_start = start;
        }
        p
    }

    /// An Auto vault with a transition, saved before the salt, reads Stale.
    /// The paths that did not change keep their stamp.
    #[test]
    fn only_an_auto_vault_with_a_transition_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let helix = Some(Entry3D::Helix);
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9290.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_9290.set(false);
                s
            };
            digest(true) != digest(false)
        };
        assert!(stale(&circular(true, PassStart::Auto, helix)), "this vault can hold the deep cut");
        assert!(!stale(&circular(true, PassStart::Auto, None)), "no helix goes between the levels");
        assert!(!stale(&circular(true, PassStart::Outside, helix)), "Outside already steps the full ladder");
        assert!(!stale(&circular(true, PassStart::Inside, helix)), "Inside already steps the full ladder");
        assert!(!stale(&circular(false, PassStart::Auto, helix)), "a flat Circular has no vault core");
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}

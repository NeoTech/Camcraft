//! The scoped salt of #9213: in a hole that is turned, the helix of a lower
//! level read as one that crosses the helix above it on the same circle. It
//! was fed straight down to the steep floor of that helix and cut up to
//! 5.03 mm with a 4 mm stepdown under `OpStatus::Ok`. A cache made before
//! reads Stale once.
//!
//! Scope: a 2D Contour whose later levels go down by a helix on the bore side,
//! the scope of `stamp_9163`. It has its own salt, because a cache made with
//! #9163 alone holds the deep helix.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9163
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9213 salt into `h` where the path can cut too deep.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if super::stamp_9163::applies(params) && !skip_salt() {
        h.write(b"contour-helix-off-lattice-start-9213");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9213): digest as a document saved before the salt did.
    static SKIP_9213: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9213.with(std::cell::Cell::get)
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
    use crate::machining2d::Side;
    use crate::machining3d::Entry3D;
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    const TOOL: &str = "EM-1000-4FL";

    fn contour(s: Side, e: Entry3D, transition: Option<Entry3D>) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { side, entry, links, .. } = &mut p {
            (*side, *entry, links.transition) = (s, e, transition);
        }
        p
    }

    /// The operation's own stamp moves with the salt, and only in its scope.
    #[test]
    fn a_bore_side_contour_with_a_helix_onto_its_later_levels_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9213.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_9213.set(false);
                s
            };
            digest(true) != digest(false)
        };
        let helix = Some(Entry3D::Helix);
        for t in [None, helix] {
            assert!(stale(&contour(Side::Inside, Entry3D::Helix, t)), "{t:?}: Inside");
            assert!(!stale(&contour(Side::Outside, Entry3D::Helix, t)), "{t:?}: the wall side flies no helix");
        }
        assert!(stale(&contour(Side::Inside, Entry3D::Plunge, helix)), "a Helix transition after a plunge");
        assert!(!stale(&contour(Side::Inside, Entry3D::Plunge, None)), "no helix");
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}

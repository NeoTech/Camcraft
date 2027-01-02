//! The scoped salt of #8165: the rotary verify reads the flute against the
//! facets of the part too, so a cache judged before it may hold a clean
//! verdict on a program that gouges between the rays. Each rotary kind's
//! cache reads Stale once. No other kind's stamp moves.
//! Provenance: our own staleness design (`stamp`, the scoped-salt pattern of
//! #7575); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #8165 salt for a rotary kind.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if super::rotary_law::rotary_tolerance(params).is_none() || skip_salt() {
        return;
    }
    h.write(b"rotary-flute-facets-8165");
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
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
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    #[test]
    fn a_rotary_cache_judged_before_the_facet_read_is_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
        let stamp = |kind: OpType, skip: bool| {
            SKIP_SALT.with(|c| c.set(skip));
            let s = current_stamp(&world, "BN-0600", &SrcRef::Entity("part".into()), &seed_params(kind.ordinal()), "Op", None).expect("digest");
            SKIP_SALT.with(|c| c.set(false));
            s
        };
        for kind in [OpType::RotaryContour, OpType::RotaryParallel, OpType::RotaryOffset, OpType::RotaryFlow, OpType::RotaryGuided] {
            assert_ne!(stamp(kind, true), stamp(kind, false), "{kind:?}");
        }
        for kind in [OpType::Pocket, OpType::Finish3D] {
            assert_eq!(stamp(kind, true), stamp(kind, false), "{kind:?} keeps its stamp");
        }
    }
}

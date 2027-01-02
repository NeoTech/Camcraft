//! The scoped salt of #9561: the entry helix of a V2 2D Adaptive and of a
//! V2 Trochoidal Slot starts at or under the clearance plane. Where it
//! started above, the moves change on unchanged inputs. The start follows
//! from the resolved heights, the levels, the tool and the stock top, so no
//! setting alone bounds the change: each V2 path of the two kinds reads
//! Stale once. `stamp` calls it under the V2 choice only: no v1 stamp
//! changes, and the other kinds keep their V2 stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8831
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether the V2 path of `params` has the helix of #9561.
fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Adaptive2D { .. } | OpParams::TrochoidalSlot { .. })
}

/// Write the #9561 salt into `h` where [`applies`] holds. The caller has
/// read that the V2 planner plans `params`.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"v2-helix-start-9561");
    }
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
    use crate::operation::planner_choice::{Planner, planner_env_override, set_planner_choice};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    #[test]
    fn a_v2_adaptive_and_a_v2_slot_saved_before_9561_read_stale_and_no_other_does() {
        assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let (name, tool) = crate::tools::catalog().into_iter().next().expect("a tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let moved = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, name, &part, p, "Op", None).expect("digest");
                SKIP_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        for v2 in [false, true] {
            set_planner_choice(&world, v2);
            for kind in [OpType::Adaptive2D, OpType::TrochoidalSlot] {
                let p = seed_params(kind.ordinal());
                assert_eq!(Planner::of(&world).plans_v2(&p), v2, "the row is planned by V2: {kind:?}");
                assert_eq!(moved(&p), v2, "{kind:?}, v2 = {v2}");
            }
            for kind in [OpType::Pocket, OpType::Offset2D, OpType::Contour, OpType::Face] {
                assert!(!moved(&seed_params(kind.ordinal())), "{kind:?} keeps its stamp (v2 = {v2})");
            }
        }
    }
}

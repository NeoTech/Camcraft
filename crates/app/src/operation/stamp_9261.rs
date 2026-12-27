//! The scoped salt of #9261: `vcarve_walk::link_ok` now certifies feed moves
//! across the whole segment against every outline edge by exact convexity, so
//! a V-Carve cached before with a flank crossing a sharp corner reads Stale
//! once and regenerates. Every other operation kind keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9200
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9261 salt into `h` for a V-Carve operation.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && matches!(params, OpParams::VCarve { .. }) {
        h.write(b"v-carve-link-corner-bound-9261");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_LINK_CORNER_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_LINK_CORNER_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    fn changes(kind: OpType, tool: &str) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 };
        h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
        let src = SrcRef::Entity("part".into());
        let stamp = |before: bool| {
            SKIP_LINK_CORNER_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, tool, &src, &seed_params(kind.ordinal()), "Op", None).expect("digest");
            SKIP_LINK_CORNER_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_v_carve_saved_before_9261_reads_stale_and_no_other_kind() {
        assert!(changes(OpType::VCarve, "CM-0600-90"), "V-Carve: stale");
        assert!(!changes(OpType::Pocket, "EM-0600-4FL"), "other kind: kept");
    }
}

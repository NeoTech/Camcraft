//! The scoped salt of #9200: a V-Carve of a whole model or of the stock is
//! refused by name when a body that it reaches does not tell its outside. A
//! path cached before can be the carve of the land round an engraving whose
//! floor is wound inwards, and the digest of a model does not read the
//! winding. So each V-Carve without picks reads Stale once. A V-Carve of
//! picks, and every other kind, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9097
//! pattern); no vendor material.

use std::hash::Hasher;

use super::{OpParams, SrcRef};

/// Write the #9200 salt into `h` for a V-Carve without picks.
pub(in crate::operation) fn write(src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && matches!(params, OpParams::VCarve { .. }) && !matches!(src, SrcRef::Selection(_)) {
        h.write(b"v-carve-source-winding-9200");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_WINDING_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_WINDING_SALT.with(std::cell::Cell::get)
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
    use crate::operation::{OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    /// Whether the salt changes the stamp of a seeded `kind` on `src`.
    fn changes(kind: OpType, tool: &str, src: &SrcRef) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 };
        h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
        let stamp = |before: bool| {
            SKIP_WINDING_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, tool, src, &seed_params(kind.ordinal()), "Op", None).expect("digest");
            SKIP_WINDING_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_v_carve_without_picks_saved_before_9200_reads_stale_and_no_other() {
        let part = SrcRef::Entity("part".into());
        assert!(changes(OpType::VCarve, "CM-0600-90", &part), "a whole model: stale");
        assert!(changes(OpType::VCarve, "CM-0600-90", &SrcRef::Stock), "the stock: stale");
        assert!(!changes(OpType::VCarve, "CM-0600-90", &SrcRef::Selection(Vec::new())), "picks: kept");
        assert!(!changes(OpType::Pocket, "EM-0600-4FL", &part), "another kind: kept");
    }
}

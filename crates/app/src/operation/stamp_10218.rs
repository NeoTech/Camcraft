//! The scoped salt of #10218. `SlotUndercut` on `SrcRef::Stock` now passes the
//! stock mesh through `material_source::judged_stock` so `undercut_law` and
//! `rapids_in_stock` judge the entry station and surroundings against uncut
//! stock instead of falling back to the authored slot band `a..b`. A cache
//! saved before can hold an entry rapid or plunge into uncut stock with a clean
//! verdict, so it reads Stale once and cannot post. `SlotUndercut` on
//! `SrcRef::Entity` or `SrcRef::Selection`, and every other operation, keeps
//! its stamp unchanged.
//!
//! Provenance: our own staleness design (`stamp`, the `#3704` law, the `#9852`
//! scoped-salt pattern); no vendor material.

use std::hash::Hasher;

use super::{OpParams, SrcRef};

/// Whether this op's verdict changed under #10218.
fn applies(src: &SrcRef, params: &OpParams) -> bool {
    matches!(src, SrcRef::Stock) && matches!(params, OpParams::SlotUndercut(_))
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(src, params) {
        h.write(b"slot-undercut-stock-10218");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_UNDERCUT_STOCK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_UNDERCUT_STOCK_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::tools::ToolKind;

    #[test]
    fn slot_undercut_on_stock_reads_stale_once_while_entity_and_other_ops_keep_stamp() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let cutter = crate::undercut::cutter(ToolKind::TSlot, 20.0, 6.0, 10.0, 30.0, 0.0);
        h.execute(&world, AddTool::new(&world, "TS", cutter).expect("t-slot"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
        let stamp = |src: &SrcRef, params: &OpParams| {
            let run = |skip: bool| {
                SKIP_UNDERCUT_STOCK_SALT.with(|c| c.set(skip));
                let s = current_stamp(&world, "TS", src, params, "Op", None).expect("digest");
                SKIP_UNDERCUT_STOCK_SALT.with(|c| c.set(false));
                s
            };
            run(false) != run(true)
        };
        let under = seed_params(OpType::SlotUndercut.ordinal());
        assert!(stamp(&SrcRef::Stock, &under), "SlotUndercut on SrcRef::Stock must be salted");
        assert!(!stamp(&SrcRef::Stock, &seed_params(OpType::Slot.ordinal())), "Slot keeps its stamp");
        // The world has no model, so the salt itself is read for a model source.
        let salted = |src: &SrcRef| {
            let mut h = std::hash::DefaultHasher::new();
            write(src, &under, &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        assert!(salted(&SrcRef::Stock), "the salt is written for the stock");
        assert!(!salted(&SrcRef::Entity("Part".into())), "SlotUndercut on SrcRef::Entity keeps its stamp");
    }
}

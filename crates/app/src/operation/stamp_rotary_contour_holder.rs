//! The holder-outline term of a Rotary Contour's stamp (#9799, follow-up of
//! #9741 / #9098). Rotary Contour now sweeps the holder body's own outline
//! band by band instead of its enclosing cylinders, so a path cached before
//! reads Stale once for a tool that carries a spindle-frame body. A tool with
//! no body keeps its stamp.
//!
//! Provenance: our own staleness model (`stamp.rs`), mirroring
//! `stamp_deburr_holder.rs`. No vendor material.

use std::hash::Hasher;

use super::*;

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before #9799 did.
    static SKIP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skipped() -> bool {
    SKIP.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skipped() -> bool {
    false
}

/// Write the term for a Rotary Contour whose tool carries a spindle-frame
/// body; write nothing for each other operation.
pub(super) fn salt(world: &World, tool_name: &str, params: &OpParams, h: &mut impl Hasher) {
    if skipped() || !matches!(params, OpParams::RotaryContour { .. }) {
        return;
    }
    let body = crate::model::find_by_name(world, tool_name).and_then(|e| crate::tool_body::body_of(world, &e));
    if body.is_some_and(|b| b.profile().is_some()) {
        h.write(b"rotary-contour-holder-outline-9799");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::commands::{AddTool, History, ImportModel, SetStock, SetToolBody};
    use crate::geometry::{Point3, cube};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::tools::catalog;
    use camcraft_tools::spun::SpunPoint;

    fn stamps(holder: bool, rotary_contour: bool) -> (u64, u64) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, -10.0, -10.0), Point3::new(30.0, 10.0, 10.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 20.0, dz: 20.0 }, Location::default()).expect("stock"));
        let t = catalog().into_iter().find(|(n, _)| *n == "BN-0300").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "BN", t).expect("tool"));
        if holder {
            let points = vec![SpunPoint::line(25.0, 0.0), SpunPoint::line(25.0, 12.5), SpunPoint::line(80.0, 12.5), SpunPoint::line(80.0, 0.0)];
            h.execute(&world, SetToolBody::spun(&world, "BN", Some(points)).expect("holder fits"));
        }
        let c = Carried {
            feed: 400.0,
            plunge: 100.0,
            climb: true,
            clearance: Height::fixed(200.0),
            stepover: 1.0,
            stepdown: 1.0,
            top: Height::fixed(15.0),
            bottom: Height::fixed(1.0),
            retract: Height::fixed(50.0),
            tilt: None,
        };
        let kind = if rotary_contour { OpType::RotaryContour } else { OpType::Deburr };
        let params = (kind.info().seed)(&c);
        let src = SrcRef::Entity("part".into());
        let now = current_stamp(&world, "BN", &src, &params, "R1", None).expect("stamp").0;
        SKIP.with(|s| s.set(true));
        let before = current_stamp(&world, "BN", &src, &params, "R1", None).map(|s| s.0);
        SKIP.with(|s| s.set(false));
        (now, before.expect("old stamp"))
    }

    #[test]
    fn a_rotary_contour_with_a_holder_body_saved_before_9799_reads_stale() {
        let (now, before) = stamps(true, true);
        assert_ne!(now, before, "holder outline changes Rotary Contour rings: old cache must be stale");
    }

    #[test]
    fn a_tool_with_no_body_and_other_kinds_keep_their_stamps() {
        let (now, before) = stamps(false, true);
        assert_eq!(now, before, "no body: no churn");
        let (now, before) = stamps(true, false);
        assert_eq!(now, before, "other kind: no churn");
    }
}

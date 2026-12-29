//! Scoped stamp salt for #9843: open-run 2D Contours with `Retract` or
//! `KeepDown` level links now lift between levels using
//! `contour_arc_lane::lift_plane` so the rapid across clears stock standing
//! over `retract_z` (capped at `clearance_z`). A saved path of this class
//! reads `Stale` once until regenerated.
//! Provenance: our own staleness design (`stamp`, the #3704 / #8810 pattern).

use std::hash::Hasher;

use super::OpParams;
use crate::links::Link;

/// The salt of an op whose path #9843 can change, or `None`.
fn salt(params: &OpParams) -> Option<&'static [u8]> {
    match params {
        OpParams::Contour { links, .. } if matches!(links.level, Link::Retract | Link::KeepDown) => {
            Some(b"open-contour-lift-plane-9843".as_slice())
        }
        _ => None,
    }
}

/// Write the #9843 salt into `h` for an operation in its scope.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if let Some(salt) = salt(params)
        && !skip_salt()
    {
        h.write(salt);
    }
}

#[cfg(test)]
thread_local! {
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
    use crate::commands::{AddTool, DxfOptions, History, ImportDxf, SetStock};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";
    const DXF: &[u8] = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
         0\nLINE\n8\nopen\n10\n0\n20\n0\n11\n40\n21\n0\n\
         0\nENDSEC\n0\nEOF\n";

    #[test]
    fn retract_and_keep_down_contour_read_stale_once_while_others_keep_their_stamp() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 20.0 }, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        h.execute(&world, ImportDxf::from_bytes(&world, None, "open.dxf", DXF, &DxfOptions::default()).expect("dxf"));
        let src = SrcRef::Entity("open".into());
        let digest = |p: &OpParams, before: bool| {
            SKIP_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, TOOL, &src, p, "C", None).expect("digest").0;
            SKIP_SALT.with(|c| c.set(false));
            s
        };
        for level in [Link::Retract, Link::KeepDown] {
            let mut p = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { links, .. } = &mut p {
                links.level = level;
            }
            assert_ne!(digest(&p, true), digest(&p, false), "{level:?} must read stale");
        }
        for level in [Link::Clearance, Link::Auto] {
            let mut p = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { links, .. } = &mut p {
                links.level = level;
            }
            assert_eq!(digest(&p, true), digest(&p, false), "{level:?} keeps its stamp");
        }
        for kind in [OpType::Face, OpType::Slot, OpType::Pocket, OpType::Drill] {
            let p = seed_params(kind.ordinal());
            assert_eq!(digest(&p, true), digest(&p, false), "{kind:?} keeps its stamp");
        }
    }
}

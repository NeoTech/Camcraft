//! The scoped salt of #10293: a Plasma Profile on a DXF drawing now keeps
//! every pierce, lead and cut half of the kerf clear of every other closed
//! contour and open outline of its drawing, picked or not. A path cached before
//! could cross an unpicked window or island, so those operations read `Stale`
//! once; a whole-drawing pick and a drawing whose only unpicked open lines are
//! marks or bend lines keep their stamp.
//!
//! Provenance: our own staleness design (`stamp`, `contour_sketch_clear`);
//! no vendor material consulted.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::geometry::sketch_chains::ChainId;

use super::contour_sketch_pick::visit_src_chains;
use super::{OpParams, SrcRef};

const STAMP_CHORD_TOL: f64 = 0.01;

/// Write the #10293 salt when `src` is a DXF Plasma Profile beside an unpicked
/// closed contour or open outline.
pub(in crate::operation) fn write(
    world: &World,
    src: &SrcRef,
    params: &OpParams,
    hash: &mut std::hash::DefaultHasher,
) {
    if skip_salt() || !matches!(params, OpParams::PlasmaProfile(_)) {
        return;
    }
    let mut picked_by_doc: BTreeMap<String, BTreeSet<ChainId>> = BTreeMap::new();
    let _ = visit_src_chains(world, src, |entity, _, chain, _| {
        picked_by_doc.entry(entity.to_owned()).or_default().insert(chain.id());
        Ok(())
    });
    for (name, picked) in &picked_by_doc {
        let Some((_, sketch)) = crate::sketch::find(world, name) else { continue };
        if super::dxf_open_outline::has_unpicked_obstacle(sketch.data.chains(), picked, STAMP_CHORD_TOL) {
            hash.write(b"plasma-unpicked-dxf-clear-10293");
            return;
        }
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
    use crate::commands::{AddTool, DxfOptions, History, ImportDxf, SetStock};
    use crate::operation::{FeatureSel, GeoSel, OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::tools::torch_tool;

    fn dxf_doc(entities: &str) -> String {
        format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
    }

    fn line(layer: &str, [x0, y0, x1, y1]: [f64; 4]) -> String {
        format!("0\nLINE\n8\n{layer}\n10\n{x0}\n20\n{y0}\n11\n{x1}\n21\n{y1}\n")
    }

    fn rect(layer: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> String {
        [
            [x0, y0, x1, y0],
            [x1, y0, x1, y1],
            [x1, y1, x0, y1],
            [x0, y1, x0, y0],
        ]
        .into_iter()
        .map(|s| line(layer, s))
        .collect()
    }

    fn salted(dxf: &str, src: SrcRef) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, AddTool::new(&world, "T1", torch_tool(1.5)).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 200.0, dy: 160.0, dz: 6.0 }, Location::default()).expect("stock"));
        let imp = ImportDxf::from_bytes(&world, None, "plate.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("import dxf");
        h.execute(&world, imp);
        let op = seed_params(OpType::PlasmaProfile.ordinal());
        let stamp = |skip: bool| {
            SKIP_SALT.with(|c| c.set(skip));
            let s = current_stamp(&world, "T1", &src, &op, "Cut", None).expect("stamp");
            SKIP_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn scoped_salt_applies_only_beside_unpicked_contours_or_open_outlines() {
        let part = rect("part", 53.0, 43.0, 147.0, 117.0);
        let open_win = line("window", [50.0, 40.0, 150.0, 40.0])
            + &line("window", [150.0, 40.0, 150.0, 120.0])
            + &line("window", [150.0, 120.0, 50.0, 120.0])
            + &line("window", [50.0, 120.0, 50.0, 40.05]);
        let marks = line("marks", [50.0, 10.0, 50.0, 70.0])
            + &line("marks", [20.0, 35.0, 30.0, 35.0])
            + &line("marks", [25.0, 30.0, 25.0, 40.0]);
        let layer_part = SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer("part".into()) }]);

        assert!(salted(&dxf_doc(&(part.clone() + &open_win)), layer_part.clone()), "unpicked open window salts");
        assert!(!salted(&dxf_doc(&(part.clone() + &open_win)), SrcRef::Entity("plate".into())), "whole profile keeps stamp");
        assert!(!salted(&dxf_doc(&(part + &marks)), layer_part), "standalone bend line and + mark keep stamp");
    }
}

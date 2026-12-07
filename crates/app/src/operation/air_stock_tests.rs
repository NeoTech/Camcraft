//! #5681: the stock silhouette that a thin skirt between two footprint
//! slices cannot miss, and the post gate's law (d4) wired on the 3D
//! Pocket. Provenance: our own fixtures, specced from the probes on #5681.

use super::*;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::geometry::{cube, Mesh, Point3};
use crate::links::Links;
use crate::machining2d::{AdaptiveMethod, PassStart, PocketStrategy};
use crate::machining3d::Entry3D;
use crate::operation::{Height, OpParams, SrcRef};
use crate::stock::StockShape;
use crate::tools::{catalog, Tool};

/// The column 30 x 30 to Z 26 and its 1 mm skirt 60 x 60 at Z 20.6.
fn skirted() -> Vec<Triangle> {
    let mut f = cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 26.0)).facets.to_vec();
    f.extend(cube(Point3::new(-30.0, -30.0, 20.6), Point3::new(30.0, 30.0, 21.6)).facets.iter().cloned());
    f
}

/// The silhouette holds the skirt, the 16-slice footprint does not.
#[test]
fn the_silhouette_holds_a_skirt_the_slices_miss() {
    let f = skirted();
    let fp = slice::project(&f, 16).expect("footprint");
    assert!(!fp.contains(Point2::new(25.0, 0.0)), "the slices miss the skirt");
    let whole = silhouette(Some(&f), Some(&fp)).expect("silhouette");
    assert!(whole.contains(Point2::new(25.0, 0.0)) && whole.contains(Point2::new(0.0, 0.0)));
    assert!(!whole.contains(Point2::new(31.0, 0.0)));
    let gap = missed(Some(&whole), Some(&fp)).expect("missed");
    assert!(gap.contains(Point2::new(25.0, 0.0)) && !gap.contains(Point2::new(0.0, 0.0)));
}

/// A box stock: the slices miss nothing, so the law stands down.
#[test]
fn a_box_stock_misses_nothing() {
    let f = cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 26.0)).facets.to_vec();
    let fp = slice::project(&f, 16).expect("footprint");
    let whole = silhouette(Some(&f), Some(&fp));
    assert!(missed(whole.as_ref(), Some(&fp)).is_none());
}

/// LiamJDL's skirt probe of #5681 (a face mill, Adaptive, started Outside)
/// with the silhouette proof turned off: the old footprint-only air entry
/// plunges through the skirt, and the 3D Pocket's post gate convicts it
/// by law (d4) - `CenterCutPlunge`, which holds the post. The test fails
/// when the (d4) wiring of `generate.rs` is gone.
#[test]
fn the_post_gate_convicts_a_footprint_only_air_entry_through_the_skirt() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 20.0))));
    h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(skirted())));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "FM", Tool { center_cutting: false, ..t }).expect("tool"));
    let params = OpParams::Pocket3D {
        pass_start: PassStart::Outside,
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.3,
        clearance_z: Height::fixed(46.0),
        retract_z: None,
        top_z: Height::fixed(26.0),
        bottom_z: Height::fixed(20.0),
        stepdown: 3.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Rough", "FM", SrcRef::Entity("part".into()), params).expect("op"));
    FOOTPRINT_ONLY.store(true, std::sync::atomic::Ordering::SeqCst);
    let g = GenerateOperation::new(&world, "Rough");
    let ran = g.map(|g| h.execute(&world, g));
    FOOTPRINT_ONLY.store(false, std::sync::atomic::Ordering::SeqCst);
    ran.expect("generate");
    let e = crate::model::find_by_name(&world, "Rough").expect("op");
    let tp = crate::model::toolpath_of(&world, &e).expect("cached path");
    let held: Vec<_> = tp.warnings.iter().filter(|w| matches!(w, crate::verify::Warning::CenterCutPlunge { .. })).collect();
    assert!(!held.is_empty(), "law (d4) convicts the plunge through the skirt: {:?}", tp.warnings);
    assert!(held.iter().all(|w| w.blocks_post()));
}

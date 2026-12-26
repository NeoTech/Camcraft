//! #8946: the pins of the scoped salt ([`super`]). Which operations it
//! moves, and that each one whose path the new hop plane changes is among
//! them. Provenance: our own fixtures; no vendor material.

use super::*;
use crate::commands::{AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, SetStock};
use crate::links::Link;
use crate::machining2d::{PocketStrategy, Side};
use crate::machining3d::Entry3D;
use crate::operation::{FeatureSel, GeoSel, Height, HeightReference, OpStatus, OpType, Tilt, current_stamp, seed_params, status_of};
use crate::stock::StockShape;
use crate::tools::catalog;

const TOOL: &str = "EM-0400-2FL";
const RETRACT: f64 = 27.0;
const TOP: f64 = 25.0;
const KINDS: [OpType; 5] = [OpType::Pocket, OpType::Offset2D, OpType::Adaptive2D, OpType::Circular, OpType::Contour];

/// A U, 40 x 30, with legs of 5 mm and 18 mm.
const U_DXF: &[u8] = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nu\n90\n8\n70\n1\n10\n-20\n20\n15\n10\n-20\n20\n-15\n10\n-15\n20\n-15\n10\n-15\n20\n9\n\
     10\n2\n20\n9\n10\n2\n20\n-15\n10\n20\n20\n-15\n10\n20\n20\n15\n\
     0\nENDSEC\n0\nEOF\n";

/// The U in a 60 x 50 block to `top`.
fn world(top: f64) -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 60.0, dy: 50.0, dz: top };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportDxf::from_bytes(&world, None, "u.dxf", U_DXF, &DxfOptions::default()).expect("dxf"));
    (world, h)
}

fn layer() -> SrcRef {
    SrcRef::Selection(vec![GeoSel { entity: "u".into(), feature: FeatureSel::SketchLayer("u".into()) }])
}

/// The seed of `kind` with the heights of this file and `link` on both links.
fn op(kind: OpType, link: Link, height: f64) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    match &mut p {
        OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, links, .. }
        | OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, stepdown, links, .. }
        | OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, stepdown, links, .. }
        | OpParams::Circular { clearance_z, retract_z, top_z, bottom_z, stepdown, links, .. } => {
            (*clearance_z, *retract_z) = (Height::fixed(35.0), Some(Height::fixed(RETRACT)));
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(TOP), Height::fixed(15.0), 5.0);
            (links.level, links.pass, links.approach.plunge_height) = (link, link, height);
        }
        OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, links, side, .. } => {
            (*clearance_z, *retract_z) = (Height::fixed(35.0), Height::fixed(RETRACT));
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(TOP), Height::fixed(15.0), 5.0);
            (links.level, links.pass, links.approach.plunge_height) = (link, link, height);
            *side = Side::Inside;
        }
        _ => unreachable!("a kind of this file"),
    }
    p
}

/// Whether the salt moves the stamp of `p`.
fn salted(world: &World, p: &OpParams) -> bool {
    let stamp = |before: bool| {
        SKIP_CARRIED_LINK_SALT.with(|c| c.set(before));
        let s = current_stamp(world, TOOL, &layer(), p, "P1", None).expect("digest").0;
        SKIP_CARRIED_LINK_SALT.with(|c| c.set(false));
        s
    };
    stamp(true) != stamp(false)
}

#[test]
fn each_kind_under_stock_over_the_retract_plane_reads_stale() {
    let (world, _) = world(32.0);
    for kind in KINDS {
        for link in [Link::Retract, Link::KeepDown, Link::Clearance] {
            assert!(salted(&world, &op(kind, link, 2.0)), "{kind:?}, {link:?}");
        }
    }
}

/// At the plane and under it nothing is carried over the plane: the path
/// is the one of before, and so is the stamp.
#[test]
fn an_op_whose_stock_is_not_over_the_retract_plane_keeps_its_stamp() {
    for top in [TOP, 26.0, RETRACT] {
        let (world, _) = world(top);
        for kind in KINDS {
            assert!(!salted(&world, &op(kind, Link::Retract, 2.0)), "{kind:?} under stock to Z {top}");
        }
    }
    let (world, _) = world(RETRACT + 0.01);
    for kind in KINDS {
        assert!(salted(&world, &op(kind, Link::Retract, 2.0)), "{kind:?} just over the plane");
    }
}

#[test]
fn what_cannot_change_keeps_its_stamp_under_carried_stock() {
    let (world, _) = world(32.0);
    for kind in [OpType::Face, OpType::Slot, OpType::Trace, OpType::Bore, OpType::Pocket3D, OpType::Drill] {
        assert!(!salted(&world, &seed_params(kind.ordinal())), "{kind:?} does not read the carried top in its links");
    }
    // A contour's traverses rose with #8810: only an Auto plunge height
    // over zero moves its rapid stop.
    assert!(!salted(&world, &op(OpType::Contour, Link::Retract, 0.0)), "a Contour that feeds each dive");
    let mut stated = op(OpType::Contour, Link::Retract, 2.0);
    let OpParams::Contour { links, .. } = &mut stated else { unreachable!("a 2D Contour") };
    links.approach.feed_start = FeedStart::AboveMaterial(1.0);
    assert!(!salted(&world, &stated), "a Contour with a stated feed start");
    // With no retract plane the links are on the clearance plane.
    let mut none = op(OpType::Pocket, Link::Retract, 2.0);
    let OpParams::Pocket { retract_z, .. } = &mut none else { unreachable!("a 2D Pocket") };
    *retract_z = None;
    assert!(!salted(&world, &none), "a Pocket with no retract plane");
    let mut tilted = op(OpType::Pocket, Link::Retract, 2.0);
    let OpParams::Pocket { tilt, .. } = &mut tilted else { unreachable!("a 2D Pocket") };
    *tilt = Some(Tilt { basis_version: 1, a_deg: 30.0, b_deg: 0.0, origin: [0.0; 3] });
    assert!(!applies(&world, None, &layer(), &tilted), "a tilted Pocket reads no carried top");
}

/// The heights are read as they resolve: a retract plane that hangs on the
/// stock's top is over it.
#[test]
fn a_retract_plane_over_the_stock_top_keeps_the_stamp() {
    let (world, _) = world(32.0);
    let mut p = op(OpType::Pocket, Link::Retract, 2.0);
    let OpParams::Pocket { retract_z, .. } = &mut p else { unreachable!("a 2D Pocket") };
    *retract_z = Some(Height::of(HeightReference::TopOfStock, 1.0));
    assert!(!salted(&world, &p));
}

/// A pocket cache that was saved before the salt loads Stale, refuses to
/// post by name, and posts after a new generation.
#[test]
fn a_pocket_over_carried_stock_saved_before_8946_loads_stale_and_refuses_to_post() {
    let (world, mut h) = world(28.0);
    let mut p = op(OpType::Pocket, Link::Retract, 2.0);
    let OpParams::Pocket { strategy, entry, stepover, bottom_z, .. } = &mut p else { unreachable!("a 2D Pocket") };
    (*strategy, *entry, *stepover, *bottom_z) = (PocketStrategy::Zigzag, Entry3D::Plunge, 2.0, Height::fixed(22.0));
    h.execute(&world, CreateOperation::new(&world, "P1", TOOL, layer(), p).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));
    let e = crate::model::find_by_name(&world, "P1").expect("op entity");
    let made = crate::model::operation_of(&world, &e).expect("op");
    let current = made.stamp.expect("generated stamp").0;
    SKIP_CARRIED_LINK_SALT.with(|c| c.set(true));
    let old = current_stamp(&world, &made.tool, &made.src, &made.params, "P1", made.setup.as_deref()).expect("old digest").0;
    SKIP_CARRIED_LINK_SALT.with(|c| c.set(false));
    assert_ne!(current, old, "the salt must change the stamp");

    let path = std::env::temp_dir().join(format!("camcraft-8946-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read saved project");
    let from = format!("\"stamp\": {current}");
    assert_eq!(text.matches(&from).count(), 1, "one stamp on P1");
    std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");
    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load the older project");
    let _ = std::fs::remove_file(&path);

    let e = crate::model::find_by_name(&back, "P1").expect("reloaded op");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "a cache saved before the salt must read Stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache must refuse to post");
    assert!(err.contains("P1: inputs moved since generation"), "{err}");
    History::default().execute(&back, GenerateOperation::new(&back, "P1").expect("regenerate"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok);
    crate::posting::post_setup_unwritten(&back).expect("the regenerated Pocket posts");
}

#[test]
fn the_stamp_writes_the_salt_on_its_own_line() {
    let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
    assert!(
        src.lines().any(|l| l.trim_start().starts_with("super::stamp_8946::write(world, setup, src, params, &mut h);") && l.matches("::write(").count() == 1),
        "stamp_full calls the salt on its own line"
    );
}

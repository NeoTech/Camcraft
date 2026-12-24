//! Pins of the #8469 salt: which Contours read Stale once, and a project
//! saved before the fix loads Stale and refuses to post.
//! Provenance: the #8267 salt's own pins; no vendor material.

use super::*;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::links::Links;
use crate::machining2d::Lead;
use crate::operation::{ChainOverride, Height, HeightReference, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
use crate::stock::StockShape;
use crate::tools::catalog;

const TOOL: &str = "EM-0600-4FL";

fn world() -> (flecs_ecs::prelude::World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
    let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    (world, h)
}

fn contour(entry: Entry3D, transition: Option<Entry3D>, side: Side) -> OpParams {
    let mut links = Links::PLANAR;
    links.transition = transition;
    links.ramp_angle = 15.0;
    links.approach.overlap = 2.0;
    OpParams::Contour {
        stock_to_leave: 0.0,
        floor_stock: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 10.0),
        retract_z: Height::of(HeightReference::TopOfStock, 5.0),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(8.0),
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 100.0,
        climb: true,
        side,
        lead: Lead::Perpendicular { length: 3.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links,
        chain_overrides: Vec::new(),
        picks: Default::default(),
        finish: None,
        finish_feed: None,
    }
}

#[test]
fn only_inside_ramp_transitions_of_another_entry_move_their_stamp() {
    let (world, _) = world();
    let part = SrcRef::Entity("part".into());
    let stamp = |p: &OpParams, before: bool| {
        SKIP_RAMP_TRANSITION_SALT.with(|c| c.set(before));
        let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest");
        SKIP_RAMP_TRANSITION_SALT.with(|c| c.set(false));
        s
    };
    let ramp = Some(Entry3D::Ramp);
    for (entry, side) in [
        (Entry3D::Helix, Side::Inside),
        (Entry3D::Plunge, Side::Inside),
        (Entry3D::Arc, Side::Inside),
        (Entry3D::Helix, Side::Auto),
    ] {
        let p = contour(entry, ramp, side);
        assert!(applies(&p), "{entry:?}/{side:?} with a Ramp transition applies");
        assert_ne!(stamp(&p, true), stamp(&p, false), "{entry:?}/{side:?} must read stale");
    }
    let mut zigs = contour(Entry3D::Helix, ramp, Side::Inside);
    if let OpParams::Contour { links, .. } = &mut zigs {
        links.approach.ramp_angle = 3.0;
    }
    for (why, p) in [
        ("a Ramp entry", contour(Entry3D::Ramp, ramp, Side::Inside)),
        ("a Ramp entry, no transition", contour(Entry3D::Ramp, None, Side::Inside)),
        ("the Outside side", contour(Entry3D::Helix, ramp, Side::Outside)),
        ("a Plunge transition", contour(Entry3D::Helix, Some(Entry3D::Plunge), Side::Inside)),
        ("no transition", contour(Entry3D::Helix, None, Side::Inside)),
        ("a zig-zag entry ramp", zigs),
    ] {
        assert!(!applies(&p), "{why} does not apply");
        assert_eq!(stamp(&p, true), stamp(&p, false), "{why} keeps its stamp");
    }
    for kind in [OpType::Pocket, OpType::Face] {
        let p = seed_params(kind.ordinal());
        assert_eq!(stamp(&p, true), stamp(&p, false), "{kind:?} keeps its stamp");
    }
}

#[test]
fn an_outside_op_with_an_inside_chain_row_moves_its_stamp() {
    // #8496 review: a closed sketch chain set to Inside goes through the
    // bore side on an op whose side is Outside (`contour_sketch_pick`,
    // `contour_parts`), so its path moves too. An Outside row, or a row
    // that keeps the op's side, does not make the op apply.
    let (world, _) = world();
    let part = SrcRef::Entity("part".into());
    let stamp = |p: &OpParams, before: bool| {
        SKIP_RAMP_TRANSITION_SALT.with(|c| c.set(before));
        let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest");
        SKIP_RAMP_TRANSITION_SALT.with(|c| c.set(false));
        s
    };
    let with_row = |entry: Entry3D, row: Option<ChainSide>| {
        let mut p = contour(entry, Some(Entry3D::Ramp), Side::Outside);
        if let OpParams::Contour { chain_overrides, .. } = &mut p {
            let chain = crate::geometry::sketch_chains::ChainId(7);
            *chain_overrides = vec![ChainOverride { entity: "plate".into(), chain, side: row, reverse: false }];
        }
        p
    };
    let p = with_row(Entry3D::Helix, Some(ChainSide::Inside));
    assert!(applies(&p), "an Inside chain row on an Outside op applies");
    assert_ne!(stamp(&p, true), stamp(&p, false), "an Inside chain row must read stale");
    for (why, p) in [
        ("an Outside chain row", with_row(Entry3D::Helix, Some(ChainSide::Outside))),
        ("a row with no side", with_row(Entry3D::Helix, None)),
        ("an Inside row under a Ramp entry", with_row(Entry3D::Ramp, Some(ChainSide::Inside))),
    ] {
        assert!(!applies(&p), "{why} does not apply");
        assert_eq!(stamp(&p, true), stamp(&p, false), "{why} keeps its stamp");
    }
}

#[test]
fn a_contour_cache_saved_before_8469_loads_stale_and_refuses_to_post() {
    let (world, mut h) = world();
    // Auto, which the salt covers: an Inside ring of this block would cut
    // into the part, so it would not generate a path to save.
    let params = contour(Entry3D::Helix, Some(Entry3D::Ramp), Side::Auto);
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));

    let e = crate::model::find_by_name(&world, "C1").expect("op entity");
    let op = crate::model::operation_of(&world, &e).expect("op");
    let current = op.stamp.expect("generated stamp").0;
    SKIP_RAMP_TRANSITION_SALT.with(|c| c.set(true));
    let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0;
    SKIP_RAMP_TRANSITION_SALT.with(|c| c.set(false));
    assert_ne!(current, old, "the #8469 salt must change the Contour stamp");

    let path = std::env::temp_dir().join(format!("camcraft-8469-pre-salt-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read saved project");
    let from = format!("\"stamp\": {current}");
    assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
    std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

    let back = crate::world::new_world();
    crate::project::load(&back, &path).expect("load pre-#8469 project");
    let _ = std::fs::remove_file(&path);
    let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "saved pre-#8469 Contour cache must read Stale");
    let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale Contour cache must refuse to post");
    assert!(err.contains("C1: inputs moved since generation"), "{err}");

    History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
    assert_eq!(status_of(&back, &e), OpStatus::Ok);
}

#[test]
fn the_stamp_writes_the_salt() {
    let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
    assert!(src.contains("stamp_8469::write(params, &mut h)"), "stamp_full must call the #8469 salt");
}

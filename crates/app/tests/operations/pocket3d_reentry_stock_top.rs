//! #10236: a 3D Pocket or a Multi-Axis Rough whose stock stands over Top Z by
//! no more than the plunge height. No rapid enters that stock, but a pass start
//! on the first level fed straight down into it, with no note.
//!
//! Provenance: clean-room pocket fixture using public `camcraft_app` APIs;
//! no vendor material consulted.
//!
//! Gate map (#10236): covers app::operation (generate, top_stock, stamp_10236),
//! app::posting, motion::machining3d (reentry, descent, level_ctx, params).

use super::common::solid_part::{cap, rect, walls};

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CommandError, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetStockSourceOnly};
use camcraft_app::geometry::Mesh;
use camcraft_app::geometry::geo2d::Point2;
use camcraft_app::links::Links;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, OpStatus, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const STOCK_TOP: f64 = 7.7;
const TOP_Z: f64 = 6.0;
const TOOL: &str = "EM-1000-4FL";
/// The radius of each tool of this file.
const TOOL_R: f64 = 5.0;

/// Two pockets to Z4 in a block to Z6, and a `boss` on the wall between them.
fn pocket_block(boss: Option<f64>) -> Mesh {
    let outer = rect(-28.7, -24.5, 28.7, 24.5);
    let left_top = rect(-28.7, -24.5, 0.0, 24.5);
    let right_top = rect(0.0, -24.5, 28.7, 24.5);
    let p1 = rect(-24.0, -18.0, -4.0, 18.0);
    let p2 = rect(4.0, -18.0, 24.0, 18.0);
    let mut f = Vec::new();
    cap(&outer, None, 0.0, false, &mut f);
    walls(&outer, 0.0, TOP_Z, true, &mut f);
    cap(&left_top, Some(&p1), TOP_Z, true, &mut f);
    walls(&p1, 4.0, TOP_Z, false, &mut f);
    cap(&p1, None, 4.0, true, &mut f);
    cap(&right_top, Some(&p2), TOP_Z, true, &mut f);
    walls(&p2, 4.0, TOP_Z, false, &mut f);
    cap(&p2, None, 4.0, true, &mut f);
    if let Some(top) = boss {
        let foot = rect(-3.0, -5.0, 3.0, 5.0);
        walls(&foot, TOP_Z, top, true, &mut f);
        cap(&foot, None, top, true, &mut f);
    }
    Mesh::from_facets(f)
}

/// The stock of a part with a `boss`: a block to the stock top with the boss on it.
fn stepped_blank(boss: f64) -> Mesh {
    let (outer, foot) = (rect(-28.7, -24.5, 28.7, 24.5), rect(-3.0, -5.0, 3.0, 5.0));
    let mut f = Vec::new();
    cap(&outer, None, 0.0, false, &mut f);
    walls(&outer, 0.0, STOCK_TOP, true, &mut f);
    cap(&outer, Some(&foot), STOCK_TOP, true, &mut f);
    walls(&foot, STOCK_TOP, boss, true, &mut f);
    cap(&foot, None, boss, true, &mut f);
    Mesh::from_facets(f)
}

/// The part in a box to the stock top, or in a stock with the same `boss`.
fn setup_world(tool_name: &str, center_cutting: bool, boss: Option<f64>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", pocket_block(boss)));
    let shape = match boss {
        None => StockShape::Box { dx: 57.4, dy: 49.0, dz: STOCK_TOP },
        Some(top) => {
            h.execute(&world, ImportModel::from_mesh("blank", stepped_blank(top)));
            StockShape::FromModel { source: "blank".into() }
        }
    };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    if boss.is_some() {
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("the blank is no part"));
    }
    let tool = catalog().into_iter().find(|(n, _)| *n == tool_name).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, tool_name, Tool { center_cutting, ..tool }).expect("tool"));
    (world, h)
}

fn pocket_params(with: Entry3D) -> OpParams {
    let mut params = seed_params(OpType::Pocket3D.ordinal());
    let OpParams::Pocket3D {
        strategy,
        stepover,
        stock_to_leave,
        stepdown,
        entry,
        helix_radius,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        links,
        ..
    } = &mut params
    else {
        unreachable!("Pocket3D seed");
    };
    *strategy = PocketStrategy::Zigzag;
    *stepover = 4.55;
    *stock_to_leave = 0.2;
    *stepdown = 2.9;
    *entry = with;
    *helix_radius = 4.0;
    *clearance_z = Height::fixed(27.7);
    *retract_z = Some(Height::fixed(20.0));
    *top_z = Height::fixed(TOP_Z);
    *bottom_z = Height::fixed(4.0);
    *links = Links::ROUGH3D;
    links.approach.ramp_angle = 3.0;
    links.approach.plunge_height = 2.0;
    params
}

fn uncleared_stock_plunges(moves: &[Move]) -> Vec<usize> {
    moves
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            m.kind != MoveKind::Rapid
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-6
                && m.to.z < m.from.z - 1e-6
                && m.to.z < STOCK_TOP - 1e-6
                && !camcraft_motion::plunge_law::disc_cleared(
                    &moves[..*i],
                    Point2::new(m.to.x, m.to.y),
                    m.to.z,
                    TOOL_R,
                )
        })
        .map(|(i, _)| i)
        .collect()
}

/// Generates `params` on the part as `name`: its path, or the refusal.
fn generated(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) -> Result<Toolpath, String> {
    h.execute(world, CreateOperation::new(world, name, tool, SrcRef::Entity("part".into()), params).expect("create"));
    match GenerateOperation::new(world, name) {
        Ok(cmd) => {
            h.execute(world, cmd);
            let entity = model::find_by_name(world, name).expect("op");
            assert_eq!(camcraft_app::operation::status_of(world, &entity), OpStatus::Ok);
            Ok(super::cache(world, name).expect("cached toolpath").path.clone())
        }
        Err(CommandError::Machining(why)) => Err(why),
        Err(e) => panic!("unexpected GenerateOperation error: {e:?}"),
    }
}

#[test]
fn a_first_level_pass_start_ramps_from_over_the_standing_stock_and_posts() {
    // The boss to Z15 stands beside the pockets, in the part and in its stock.
    for boss in [None, Some(15.0)] {
        for entry in [Entry3D::Ramp, Entry3D::Helix] {
            let (world, mut h) = setup_world(TOOL, true, boss);
            let path = generated(&world, &mut h, "P3D", TOOL, pocket_params(entry)).expect("generates");
            let (plunges, notes) = (uncleared_stock_plunges(&path.moves), &path.notes);
            assert!(plunges.is_empty(), "{entry:?} boss {boss:?}: {plunges:?} notes={notes:?}");
            assert!(!notes.iter().any(|n| n.contains("plunged there")), "{entry:?} boss {boss:?}: {notes:?}");
            assert!(notes.iter().any(|n| n.contains("Carried stock:")), "{entry:?} boss {boss:?}: {notes:?}");
            posting::post_setup_unwritten(&world).expect("ramped pass starts verify and post");
        }
    }
}

#[test]
fn a_tool_that_is_not_centre_cutting_never_feeds_straight_into_the_standing_stock() {
    for boss in [None, Some(15.0)] {
        for entry in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge] {
            let (world, mut h) = setup_world(TOOL, false, boss);
            match generated(&world, &mut h, "P3D", TOOL, pocket_params(entry)) {
                Ok(path) => {
                    let plunges = uncleared_stock_plunges(&path.moves);
                    assert!(plunges.is_empty(), "{entry:?} boss {boss:?}: {plunges:?} notes={:?}", path.notes);
                    posting::post_setup_unwritten(&world).expect("a path with no plunge into solid posts");
                }
                Err(why) => {
                    assert!(why.contains(camcraft_motion::approach::CENTER_CUT_REFUSAL), "{entry:?} boss {boss:?}: {why}");
                    assert!(posting::post_setup_unwritten(&world).is_err(), "a refused operation must not post");
                }
            }
        }
    }
}

#[test]
fn a_multi_axis_rough_carries_the_standing_stock_too() {
    let ball = "BN-1000";
    let (world, mut h) = setup_world(ball, true, None);
    let mut params = seed_params(OpType::MultiAxisRough.ordinal());
    let OpParams::MultiAxisRough {
        strategy, stepover, stock_to_leave, stepdown, entry, clearance_z, retract_z, top_z, bottom_z, links, ..
    } = &mut params
    else {
        unreachable!("MultiAxisRough seed");
    };
    (*strategy, *stepover, *stock_to_leave, *stepdown) = (PocketStrategy::Zigzag, 4.55, 0.2, 2.9);
    *entry = Entry3D::Ramp;
    (*clearance_z, *retract_z) = (Height::fixed(27.7), Some(Height::fixed(20.0)));
    (*top_z, *bottom_z) = (Height::fixed(TOP_Z), Height::fixed(4.0));
    *links = Links::ROUGH3D;
    links.approach.ramp_angle = 3.0;
    links.approach.plunge_height = 2.0;
    let path = generated(&world, &mut h, "MAR", ball, params).expect("generates");
    let plunges = uncleared_stock_plunges(&path.moves);
    assert!(plunges.is_empty(), "{plunges:?} notes={:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.contains("Carried stock:")), "{:?}", path.notes);
    posting::post_setup_unwritten(&world).expect("a rough that ramps from over the stock posts");
}

#[test]
fn pocket3d_with_prior_face_clearing_stock_keeps_reentry_in_air() {
    let (world, mut h) = setup_world(TOOL, false, None);
    let mut face = seed_params(OpType::Face.ordinal());
    let OpParams::Face { clearance_z, cut_z, top_z, stepdown, .. } = &mut face else {
        unreachable!("Face seed");
    };
    *clearance_z = Height::fixed(27.7);
    *top_z = Some(Height::fixed(STOCK_TOP));
    *cut_z = Height::fixed(TOP_Z);
    *stepdown = Some(2.0);
    h.execute(&world, CreateOperation::new(&world, "Face", TOOL, SrcRef::Stock, face).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Face").expect("gen face"));

    let path = generated(&world, &mut h, "P3D", TOOL, pocket_params(Entry3D::Ramp)).expect("generates");
    assert!(!path.notes.iter().any(|n| n.contains("Carried stock:")), "faced stock is not carried: {:?}", path.notes);
    posting::post_setup_unwritten(&world).expect("faced-stock control must verify and post clean");
}

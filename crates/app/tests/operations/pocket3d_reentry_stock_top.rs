//! #10236: end-to-end 3D Pocket pass restarts and plunges on the first level
//! (`Z == top_z`) when setup `stock_top` stands over `top_z` by no more than
//! `plunge_height` (so no rapid enters the stock and `Approach::material_top`
//! remains `None`).
//!
//! Provenance: clean-room pocket fixture using public `camcraft_app` APIs;
//! no vendor material consulted.
//!
//! Gate map (#10236): covers app::operation (generate, stamp_10236),
//! app::posting, motion::machining3d (reentry, descent, level_ctx, hsm, params).

use super::common::solid_part::{cap, rect, walls};

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CommandError, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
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

fn pocket_block() -> Mesh {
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
    Mesh::from_facets(f)
}

fn setup_world(center_cutting: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", pocket_block()));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 57.4, dy: 49.0, dz: STOCK_TOP }, Location::default())
            .expect("stock"),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { center_cutting, ..tool }).expect("tool"));
    (world, h)
}

fn pocket_params() -> OpParams {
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
    *entry = Entry3D::Ramp;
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

fn uncleared_stock_plunges(moves: &[camcraft_app::cl::Move]) -> Vec<usize> {
    moves
        .iter()
        .enumerate()
        .filter(|(i, m)| {
            m.kind == MoveKind::Plunge
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-6
                && m.to.z < m.from.z - 1e-6
                && m.to.z < STOCK_TOP - 1e-6
                && !camcraft_motion::plunge_law::disc_cleared(
                    &moves[..*i],
                    Point2::new(m.to.x, m.to.y),
                    m.to.z,
                    5.0,
                )
        })
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn pocket3d_first_level_reentry_reads_setup_stock_top_over_top_z() {
    let (world, mut h) = setup_world(true);
    h.execute(
        &world,
        CreateOperation::new(&world, "P3D", TOOL, SrcRef::Entity("part".into()), pocket_params()).expect("create"),
    );
    h.execute(&world, GenerateOperation::new(&world, "P3D").expect("generate"));
    let entity = model::find_by_name(&world, "P3D").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &entity), OpStatus::Ok);
    let tp = super::cache(&world, "P3D").expect("cached toolpath");
    let plunges = uncleared_stock_plunges(&tp.path.moves);
    let named = tp
        .path
        .notes
        .iter()
        .any(|n| n.contains("entry: a pass start inside the level"));
    assert!(
        plunges.is_empty() || named,
        "silent plunge into overstanding stock: plunges={plunges:?} notes={:?}",
        tp.path.notes
    );
    let post = posting::post_setup_unwritten(&world);
    if plunges.is_empty() {
        let gcode = post.expect("ramped/cleared pass starts must verify and post clean").program;
        assert!(gcode.contains("G01"), "posted program must contain feed moves");
    }

    let (nc_world, mut nc_h) = setup_world(false);
    nc_h.execute(
        &nc_world,
        CreateOperation::new(&nc_world, "P3D-NC", TOOL, SrcRef::Entity("part".into()), pocket_params()).expect("create"),
    );
    match GenerateOperation::new(&nc_world, "P3D-NC") {
        Ok(cmd) => {
            nc_h.execute(&nc_world, cmd);
            let tp = super::cache(&nc_world, "P3D-NC").expect("nc path");
            let nc_plunges = uncleared_stock_plunges(&tp.path.moves);
            assert!(
                nc_plunges.is_empty(),
                "non-centre-cutting tool plunged into Z{STOCK_TOP} stock: {nc_plunges:?}"
            );
            let gcode = posting::post_setup_unwritten(&nc_world)
                .expect("non-centre-cutting pocket without solid plunge must verify and post")
                .program;
            assert!(gcode.contains("G01"), "posted program must contain feed moves");
        }
        Err(CommandError::Machining(why)) => {
            assert!(
                why.contains(camcraft_motion::approach::CENTER_CUT_REFUSAL),
                "unexpected refusal: {why}"
            );
            assert!(
                posting::post_setup_unwritten(&nc_world).is_err(),
                "refused operation must not post"
            );
        }
        Err(e) => panic!("unexpected GenerateOperation error: {e:?}"),
    }
}

#[test]
fn pocket3d_with_prior_face_clearing_stock_keeps_reentry_in_air() {
    let (world, mut h) = setup_world(false);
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

    h.execute(
        &world,
        CreateOperation::new(&world, "P3D", TOOL, SrcRef::Entity("part".into()), pocket_params()).expect("p3d"),
    );
    h.execute(&world, GenerateOperation::new(&world, "P3D").expect("gen p3d"));
    let entity = model::find_by_name(&world, "P3D").expect("p3d entity");
    assert_eq!(camcraft_app::operation::status_of(&world, &entity), OpStatus::Ok);
    posting::post_setup_unwritten(&world).expect("faced-stock control must verify and post clean");
}

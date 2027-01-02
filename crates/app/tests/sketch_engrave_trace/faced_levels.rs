//! #9149: a Trace or Engrave whose Top Z lies on the top that an earlier Face op
//! left cuts no level at that Top Z: no material stands over it (#2004's
//! law, on the stock as it stands at the start of the operation, #6555).
//! Provenance: original plate fixtures over CamCraft's level law.

use super::{CLEARANCE, KINDS, OP, TOOL, job, open_pick};
use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{CreateOperation, GenerateOperation, History, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef};

const RAW: f64 = 20.0;
const TOP_Z: f64 = 18.0;
const BOTTOM_Z: f64 = 15.0;

fn faced_stock(face_to: Option<f64>) -> (World, History) {
    let (world, mut h) = job(RAW);
    if let Some(z) = face_to {
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None, stepover: 3.0,
            clearance_z: Height::fixed(RAW + CLEARANCE), cut_z: Height::fixed(z), top_z: None,
            stepdown: Some(2.5), feed: 1200.0, plunge_feed: 300.0, climb: true,
            picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "Face", TOOL, SrcRef::Stock, face).expect("create face"));
        h.execute(&world, GenerateOperation::new(&world, "Face").expect("generate face"));
    }
    (world, h)
}

/// The Z levels that a `kind` op from `TOP_Z` to `BOTTOM_Z` cuts along, top down.
fn levels(world: &World, h: &mut History, kind: OpType, src: SrcRef, stepdown: f64) -> Vec<f64> {
    let (clearance_z, retract_z, top_z, bottom_z) = (Height::fixed(RAW + CLEARANCE), None, Height::fixed(TOP_Z), Height::fixed(BOTTOM_Z));
    let (feed, plunge_feed, climb, tilt) = (180.0, 45.0, true, None);
    let params = match kind {
        OpType::Engrave => OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, tilt, picks: Default::default() },
        _ => OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, tilt, picks: Default::default(), edge: None },
    };
    h.execute(world, CreateOperation::new(world, OP, TOOL, src, params).expect("create op"));
    h.execute(world, GenerateOperation::new(world, OP).expect("generate op"));
    let cache = model::toolpath_of(world, &model::find_by_name(world, OP).expect("op")).expect("path");
    let mut zs: Vec<f64> = cache
        .path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6)
        .map(|m| m.to.z)
        .collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    zs
}

/// A drawn stroke, and the outline of a part.
fn sources(world: &World, h: &mut History) -> Vec<SrcRef> {
    h.execute(world, ImportModel::from_mesh("part", cube(Point3::new(20.0, 20.0, 0.0), Point3::new(80.0, 100.0, TOP_Z))));
    vec![SrcRef::Selection(vec![open_pick(world)]), SrcRef::Entity("part".into())]
}

#[test]
fn a_top_on_the_faced_stock_is_no_level() {
    for kind in KINDS {
        for i in 0..2 {
            let (world, mut h) = faced_stock(Some(TOP_Z));
            let src = sources(&world, &mut h).remove(i);
            assert_eq!(levels(&world, &mut h, kind, src, 10.0), vec![BOTTOM_Z], "{kind:?} source {i}");
        }
    }
}

#[test]
fn the_steps_below_a_faced_top_stay() {
    for kind in KINDS {
        let (world, mut h) = faced_stock(Some(TOP_Z));
        let src = SrcRef::Selection(vec![open_pick(&world)]);
        assert_eq!(levels(&world, &mut h, kind, src, 2.0), vec![16.0, BOTTOM_Z], "{kind:?}");
    }
}

#[test]
fn a_top_under_standing_stock_stays_a_level() {
    // No Face ahead; and a Face that leaves 1 mm over the Top.
    for (kind, face) in KINDS.into_iter().flat_map(|k| [(k, None), (k, Some(TOP_Z + 1.0))]) {
        for i in 0..2 {
            let (world, mut h) = faced_stock(face);
            let src = sources(&world, &mut h).remove(i);
            assert_eq!(levels(&world, &mut h, kind, src, 10.0), vec![TOP_Z, BOTTOM_Z], "{kind:?} face {face:?} source {i}");
        }
    }
}

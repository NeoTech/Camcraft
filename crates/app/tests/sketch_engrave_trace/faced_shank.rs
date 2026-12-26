//! #9148: a sketch mark's shank, holder and rapids are judged against the stock
//! that an earlier Face op left, as its depth is (#7112): a mark in the
//! faced top with a short-fluted cutter posts, and one whose shank enters
//! the stock as it stands is still refused.
//! Provenance: original plate fixtures over CamCraft's stock and mark laws.

use super::{CLEARANCE, KINDS, OP, TOOL, job, open_pick};
use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef};
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

/// The raw stock top, and the top the Face leaves.
const RAW: f64 = 20.0;
const FACED: f64 = 15.0;
/// The marking cutter: flutes shorter than the 5 mm the Face takes off,
/// under a shank wider than the cut.
const SHORT: &str = "short";
const FLUTE: f64 = 1.5;

/// A 20 mm stock with the sketch on it, a cutter with `FLUTE` of flute
/// under an 8 mm shank, and (when `face_to` is some) a Face op that takes
/// the whole stock down to that Z ahead of the mark.
fn faced_stock(face_to: Option<f64>) -> (World, History) {
    let (world, mut h) = job(RAW);
    let mut short = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("4 mm end mill").1;
    short.flute_len = FLUTE;
    short.shank_d = 8.0;
    h.execute(&world, AddTool::new(&world, SHORT, short).expect("short cutter"));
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

/// The warnings of a `kind` mark from `FACED` down by `depth`.
fn marked(world: &World, h: &mut History, kind: OpType, depth: f64) -> Vec<Warning> {
    let (clearance_z, retract_z, top_z, bottom_z) = (Height::fixed(RAW + CLEARANCE), None, Height::fixed(FACED), Height::fixed(FACED - depth));
    let (stepdown, feed, plunge_feed, climb, tilt) = (depth, 180.0, 45.0, true, None);
    let params = match kind {
        OpType::Engrave => OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, tilt, picks: Default::default() },
        _ => OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, tilt, picks: Default::default(), edge: None },
    };
    let src = SrcRef::Selection(vec![open_pick(world)]);
    h.execute(world, CreateOperation::new(world, OP, SHORT, src, params).expect("create mark"));
    h.execute(world, GenerateOperation::new(world, OP).expect("generate mark"));
    model::toolpath_of(world, &model::find_by_name(world, OP).expect("mark op")).expect("mark path").warnings
}

fn shanks(w: &[Warning]) -> usize {
    w.iter().filter(|w| matches!(w, Warning::ShankHit { .. })).count()
}

#[test]
fn a_mark_in_a_faced_top_is_judged_against_the_stock_the_face_left() {
    for kind in KINDS {
        let (world, mut h) = faced_stock(Some(FACED));
        let warns = marked(&world, &mut h, kind, 0.3);
        assert!(warns.iter().all(|w| !w.blocks_post()), "{kind:?}: {warns:?}");
        posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{kind:?}: the faced mark must post: {e}"));
    }
}

#[test]
fn a_shank_in_the_stock_as_it_stands_is_still_refused() {
    // No Face ahead; and a Face that leaves 2 mm more than the flutes clear.
    for (kind, face) in KINDS.into_iter().flat_map(|k| [(k, None), (k, Some(FACED + 2.0))]) {
        let (world, mut h) = faced_stock(face);
        let warns = marked(&world, &mut h, kind, 0.3);
        assert!(shanks(&warns) > 0, "{kind:?} face {face:?}: {warns:?}");
        posting::post_setup_unwritten(&world).expect_err("a shank in the stock must never post");
    }
}

#[test]
fn a_mark_deeper_than_the_flutes_is_still_refused_in_a_faced_top() {
    for kind in KINDS {
        let (world, mut h) = faced_stock(Some(FACED));
        let warns = marked(&world, &mut h, kind, FLUTE + 0.2);
        assert!(shanks(&warns) > 0, "{kind:?}: {warns:?}");
        posting::post_setup_unwritten(&world).expect_err("a shank in the faced top must never post");
    }
}

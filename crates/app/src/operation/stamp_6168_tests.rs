//! #6168: the uncut-stock salt moves the stamp of a Rotary Offset only.
//! A Face keeps its stamp. Provenance: our own staleness design (see
//! `stamp`), the #6124 pattern.

use super::*;

use crate::commands::{AddTool, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::links::Links;
use crate::machining2d::PocketStrategy;
use crate::machining3d::Entry3D;
use crate::operation::Height;
use crate::stock::StockShape;
use crate::tools::catalog;

const TOOL: &str = "EM-1000-4FL";

fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(
                Point3::new(-15.0, -15.0, 0.0),
                Point3::new(15.0, 15.0, 20.0),
            ),
        ),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 32.0,
                dy: 32.0,
                dz: 22.0,
            },
            Default::default(),
        )
        .expect("stock"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

fn rotary_offset() -> OpParams {
    OpParams::RotaryOffset {
        links: Links::ROUGH3D,
        tolerance: 0.05,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(-5.0),
        clearance_r: None,
        top_r: None,
        stepdown: 3.0,
        feed: 800.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        stated_axis: None,
        picks: Default::default(),
    }
}

fn face() -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(21.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn now_and_before(world: &World, params: &OpParams) -> (GenStamp, GenStamp) {
    let part = SrcRef::Entity("part".into());
    let now = current_stamp(world, TOOL, &part, params, "Op", None).expect("digest");
    SKIP_ROTARY_UNCUT_SALT.with(|c| c.set(true));
    let old = current_stamp(world, TOOL, &part, params, "Op", None);
    SKIP_ROTARY_UNCUT_SALT.with(|c| c.set(false));
    (now, old.expect("digest"))
}

/// The committed wrapped rough skips Z9.3..Z0.3 and its posted cuts sit
/// on the 10.3 mm allowance cylinder, with stock outside the 10 mm skin.
/// A fresh generate refuses that by name. Generate does not record the
/// failure; the command is the refusal, and the ghost is the wrapped path.
#[test]
fn the_wrapped_catalog_rough_refuses_while_stock_stands() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/catalog/multiaxis/wrapped/wrapped.camproj");
    let world = crate::world::new_world();
    let notes = crate::project::load_noted(&world, &path).expect("the wrapped catalog loads");
    assert!(notes.is_empty(), "{notes:?}");
    let err = match crate::commands::GenerateOperation::new(&world, "Wrap rough") {
        Err(err) => err,
        Ok(_) => panic!("Wrap rough refuses"),
    };
    match err {
        crate::commands::CommandError::MachiningGhost { msg, ghost, .. } => {
            assert!(
                msg.contains("3D Pocket cut no level beside the model")
                    && msg.contains("stock beside the model stays standing"),
                "{msg}"
            );
            assert!(!ghost.is_empty(), "the refusal ghosts the wrapped path");
        }
        other => panic!("expected a ghosted refusal, got {other:?}"),
    }
}

#[test]
fn the_6168_salt_moves_a_rotary_offset_stamp_only() {
    let world = world();
    let (now, old) = now_and_before(&world, &rotary_offset());
    assert_ne!(now, old, "a Rotary Offset cache saved before reads Stale");
    let (now, old) = now_and_before(&world, &face());
    assert_eq!(now, old, "a Face keeps its stamp");
}

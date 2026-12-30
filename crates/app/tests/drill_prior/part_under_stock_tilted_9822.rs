//! #9822 on a tilted plane: a mark on the side of a bar, with 10 mm of raw stock over that side. The job is indexed to A 90 and
//! A -90 on a 4th-axis mill that posts it.
//!
//! Provenance: our own synthetic fixture (the bar of `tilted_gouge_kinds`); no vendor material.
//!
//! Gate map (#9822): covers app::operation (generate's tilted arm), app::posting (the gate).

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupWcsFromPivot, SetStock,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, Tilt, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

/// The stock is [0, 40] x [-25, 25] x [-25, 25], the part [5, 35] x [-15, 15] x [-15, 15].
const SKIN: f64 = 25.0;
const PART: f64 = 15.0;

fn lean(a_deg: f64) -> Tilt {
    Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0; 3] }
}

fn index(p: &mut OpParams, a_deg: f64) {
    if let OpParams::Trace { tilt, .. } | OpParams::Engrave { tilt, .. } | OpParams::Chamfer2D { tilt, .. } | OpParams::Face { tilt, .. } = p {
        *tilt = Some(lean(a_deg));
    }
}

/// The shank findings of a mark 0.5 deep on the side of the bar, and what the post says. `faced`: a Face of the same
/// side runs first, down to the part.
fn run(kind: OpType, a_deg: f64, flute_len: f64, faced: bool) -> (usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let asset = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tormach-770mx-microarc4.mch");
    h.execute(&world, LoadMachine::from_file(&world, &asset).expect("machine"));
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "Mill", Tool { flute_len, shank_d: 4.0, shank_len: 30.0, ..mill.clone() }).expect("tool"));
    h.execute(&world, AddTool::new(&world, "Facer", mill).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(5.0, -PART, -PART), Point3::new(35.0, PART, PART))));
    let loc = Location { pos: Point3::new(20.0, 0.0, -SKIN), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 2.0 * SKIN, dz: 2.0 * SKIN }, loc).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    let cone = catalog().into_iter().find(|(n, _)| *n == "CM-0600-90").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "Cone", Tool { flute_len, shank_d: 4.0, shank_len: 30.0, ..cone }).expect("tool"));
    let mut add = |name: &str, tool: &str, src: SrcRef, p: OpParams| {
        h.execute(&world, CreateOperation::new(&world, name, tool, src, p).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    };
    if faced {
        let mut p = seed_params(OpType::Face.ordinal());
        index(&mut p, a_deg);
        if let OpParams::Face { cut_z, clearance_z, top_z, stepdown, stepover, .. } = &mut p {
            (*cut_z, *clearance_z, *top_z) = (Height::fixed(PART), Height::fixed(60.0), Some(Height::fixed(SKIN)));
            (*stepdown, *stepover) = (Some(2.0), 4.0);
        }
        add("Ahead", "Facer", SrcRef::Stock, p);
    }
    let mut p = seed_params(kind.ordinal());
    index(&mut p, a_deg);
    if let OpParams::Trace { top_z, bottom_z, clearance_z, retract_z, stepdown, .. }
    | OpParams::Engrave { top_z, bottom_z, clearance_z, retract_z, stepdown, .. } = &mut p
    {
        (*top_z, *bottom_z, *clearance_z, *retract_z) = (Height::fixed(PART), Height::fixed(PART - 0.5), Height::fixed(60.0), Some(Height::fixed(SKIN + 2.0)));
        *stepdown = 1.0;
    }
    if let OpParams::Chamfer2D { width, top_z, clearance_z, retract_z, .. } = &mut p {
        (*width, *top_z, *clearance_z, *retract_z) = (0.5, Height::fixed(PART), Height::fixed(60.0), Some(Height::fixed(SKIN + 2.0)));
    }
    let tool = if kind == OpType::Chamfer2D { "Cone" } else { "Mill" };
    add("Op", tool, SrcRef::Entity("part".into()), p);
    let e = model::find_by_name(&world, "Op").expect("op");
    let warns = model::toolpath_of(&world, &e).expect("path").warnings.clone();
    let shank = warns.iter().filter(|w| matches!(w, Warning::ShankHit { .. })).count();
    (shank, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

/// The raw stock over the side meets the neck of a mark as it meets the neck of a 2D Chamfer. A tilted operation does not read what the
/// program ahead cut, so a Face of the same side changes nothing for the two. A mark goes at rapid to 2 mm over Top, which is in the
/// raw stock here: the rapid law held it before, and holds it with a long flute too.
#[test]
fn a_neck_in_raw_stock_over_a_tilted_side_is_read_as_that_of_a_chamfer() {
    for a in [90.0, -90.0] {
        for faced in [false, true] {
            for kind in [OpType::Trace, OpType::Engrave, OpType::Chamfer2D] {
                let what = format!("{kind:?}, A{a}, faced {faced}");
                let (shank, posted) = run(kind, a, 6.0, faced);
                assert!(shank > 0, "{what}");
                assert!(posted.expect_err("held").contains("shank/holder at move"), "{what}");
                let (shank, posted) = run(kind, a, 12.0, faced);
                assert_eq!(shank, 0, "{what}: 12 mm of flute");
                match posted {
                    Ok(()) => assert_eq!(kind, OpType::Chamfer2D, "{what}"),
                    Err(e) => assert!(kind != OpType::Chamfer2D && e.contains("1 warning(s): Op: rapid move 1 travels through stock"), "{what}: {e}"),
                }
            }
        }
    }
}

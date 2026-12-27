//! #4599: the travel check of a spindle whose Z the post mirrors, split out of `lathe_stroke.rs`.
//!
//! Provenance: our own tests; the fixture is that of `lathe_stroke.rs`.
//!
//! Gate map (#4599): covers camcraft_app::machine::lathe_stroke.

use super::*;
use camcraft_post::machine::{WorkSpindle, ZSense};

// #7357: the travel check mirrors Z for a section whose work spindle's
// Z the post mirrors (`z_sense: post`): the slide receives the
// machine-frame value the post writes, never the program value. The
// sub-spindle's own axis (Z2) states no travel here - its pick-off and
// withdraw judgement is the transfer's own check - so only Z is judged.
// The mirrored-section tests on the two-stage carry document live in
// `tests/turning/mirror_stroke.rs` (the Sub setup's stock comes from
// the carry, so a minimal document is not a valid stage-2 fixture);
// the control below stays here on the minimal document.

/// The mirror lathe: the machine's Z band is `band`; X states no travel
/// (so X is not judged); work spindle `main` is plain and `sub` mirrors
/// Z for the post, standing on its own axis Z2.
fn mirror_lathe(band: (f64, f64)) -> Machine {
    Machine {
        model: "TestBench mirror lathe".to_owned(),
        kind: Some("lathe".to_owned()),
        axes: vec![
            AxisLimits { name: "Z".to_owned(), travel: Some(band), ..AxisLimits::default() },
            AxisLimits { name: "Z2".to_owned(), ..AxisLimits::default() },
        ],
        work_spindles: vec![
            WorkSpindle { id: "main".to_owned(), ..WorkSpindle::default() },
            WorkSpindle {
                id: "sub".to_owned(),
                z_axis: Some("Z2".to_owned()),
                z_sense: Some(ZSense::Post),
                ..WorkSpindle::default()
            },
        ],
        ..Machine::default()
    }
}

/// The mirror document on the machine `mirror_lathe(band)`: the same
/// bar as the built-in fixtures - the part in -Z with its finished
/// face at Z0, stock the envelope plus the 1 mm face-off - setup Main
/// on `main`, setup Sub on the mirrored `sub`. Facing F1 is made in
/// the setup `active` (the op joins the active setup): its path stands
/// at program Z 0..75 (the face at 0, the clearance plane at 75).
fn mirror_doc(band: (f64, f64), active: &str) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = SetStock::new(
        &world,
        StockShape::Cylinder { diameter: 20.0, height: 41.0 },
        Location { pos: Point3::new(0.0, 0.0, -40.0), ..Location::default() },
    );
    h.execute(&world, stock.expect("bar stock"));
    h.execute(&world, LoadMachine::new(&world, "mirror.mch".into(), Some(mirror_lathe(band))).expect("machine"));
    h.execute(
        &world,
        camcraft_app::commands::SelectPost::new(&world, camcraft_app::schema::PostRef::Named("Fanuc Lathe".into()))
            .expect("lathe post"),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("bar", revolve(&BAR)));
    h.execute(&world, CreateSetup::new(&world, Some("Main"), None).expect("setup 1"));
    h.execute(&world, CreateSetup::new(&world, Some("Sub"), None).expect("setup 2"));
    h.execute(&world, SetSetupSpindle::new(&world, "Main", Some("main".into())).expect("main spindle"));
    h.execute(&world, SetSetupSpindle::new(&world, "Sub", Some("sub".into())).expect("sub spindle"));
    h.execute(&world, ActivateSetup::new(&world, Some(active)).expect("activate"));
    let facing = OpParams::Facing {
        tolerance: 0.05,
        clearance_z: Height::fixed(75.0),
        top_z: Height::fixed(1.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 0.5,
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    };
    generate(&world, &mut h, "F1", facing);
    world
}

/// The document's Z problems, from either verdict shape.
fn z_problems(world: &World) -> Vec<String> {
    let (_, m) = machine::of(world);
    let c = check_document(world, &m.expect("a mounted machine"));
    let problems = match c {
        Ok(c) => c.problems,
        Err(e) => vec![e],
    };
    problems.into_iter().filter(|p| p.contains(" in Z")).collect()
}

#[test]
fn a_setup_on_the_plain_spindle_is_still_judged_on_its_program_z() {
    // The control: the same document with F1 in Main (spindle `main`,
    // no z_sense). No mirror: the program Z 0..75 is judged as it is -
    // outside the band -80..5 - and refused by name, with no mirror
    // marker in the line.
    let world = mirror_doc((-80.0, 5.0), "Main");
    let p = z_problems(&world);
    assert!(
        p.iter()
            .any(|l| l.starts_with("F1:") && l.contains("the stroke is -80.000..5.000") && !l.contains("mirrored")),
        "{p:?}"
    );
}

//! The lowest Bottom of a Contour that is free of the vise, and the line of a Face.
//! Provenance: our own tests over built-in vise figures and a rectangular clamp.

use super::*;
use camcraft_app::commands::{InsertVise, TagFixture, VisePlacement};
use camcraft_app::vise_jaws::{contour_advice, face_advice, jaw_top_z};

fn with_vise() -> (World, History) {
    let (world, mut h) = world_with(
        cube(Point3::new(-20., -20., 0.), Point3::new(20., 20., 15.)),
        50.,
        15.,
        Point3::ZERO,
    );
    let mut vise = camcraft_app::vise::size("5 in").expect("vise").half_open();
    vise.jaw_height = 4.;
    vise.housing_height = 12.;
    h.execute(
        &world,
        InsertVise::new(&world, &vise, None, VisePlacement::FitStock).expect("fit"),
    );
    (world, h)
}

#[test]
fn the_housing_stands_above_the_jaws() {
    let (world, _h) = with_vise();
    for z in [0., 8.] {
        let line = contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(z)).expect("housing");
        assert!(
            line.contains("housing") && line.contains("12.500") && !line.contains("4.500"),
            "{line}"
        );
    }
}

#[test]
fn another_fixture_precludes_a_jaws_only_recommendation() {
    let (world, mut h) = with_vise();
    let clamp = cube(Point3::new(-25., -10., 0.), Point3::new(-21., 10., 14.));
    h.execute(&world, ImportModel::from_mesh("Stop", clamp));
    h.execute(&world, TagFixture::new(&world, "Stop", None).expect("clamp"));
    let line = contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(0.)).expect("stop");
    assert!(
        line.contains("Stop") && !line.contains("4.500") && !line.contains("12.500"),
        "{line}"
    );
}

/// Parallels under the part limit no Bottom over the jaws, so the number stays.
#[test]
fn parallels_under_the_jaws_leave_the_number() {
    let (world, mut h) = with_vise();
    let bar = cube(Point3::new(-20., -18., -10.), Point3::new(20., -14., 0.));
    h.execute(&world, ImportModel::from_mesh("Parallels", bar));
    h.execute(&world, TagFixture::new(&world, "Parallels", None).expect("support"));
    let line = contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(0.)).expect("housing");
    assert!(line.contains("12.500") && !line.contains("Parallels"), "{line}");
    assert_eq!(contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(12.6)), None, "over all of them");
}

#[test]
fn tilted_vise_requires_a_clearance_check_instead_of_a_fixed_bottom() {
    use camcraft_app::commands::MoveFixture;
    use camcraft_app::geometry::quat_from_euler;
    let (world, mut h) = with_vise();
    let (name, _) = camcraft_app::fixture::tagged(&world, None).pop().expect("vise");
    let pose = Location {
        pos: Point3::ZERO,
        rot: quat_from_euler(0.1, 0., 0.),
    };
    h.execute(&world, MoveFixture::new(&world, &name, pose).expect("tilt"));
    let line = contour_advice(&world, None, &SrcRef::Entity("part".into()), Height::fixed(0.)).expect("vise");
    assert!(line.contains(&name) && !line.contains("Set Bottom"), "{line}");
}

/// The refusal of a path that cuts into the vise ends with the Bottom that is free, and a
/// Contour with that Bottom posts.
#[test]
fn a_contour_that_hits_the_vise_names_a_bottom_that_posts() {
    let (world, mut h) = with_vise();
    let contour = |bottom: f64| {
        let mut op = contour_op(SrcRef::Entity("part".into()), AreaControls::default());
        if let OpParams::Contour { bottom_z, .. } = &mut op.params {
            *bottom_z = Height::fixed(bottom);
        }
        op.params
    };
    let out = std::env::temp_dir().join(format!("camcraft_vise_bottom_{}.nc", std::process::id()));
    h.execute(&world, CreateOperation::new(&world, "Low", TOOL, SrcRef::Entity("part".into()), contour(0.0)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Low").expect("generate"));
    let why = posting::post_setup(&world, &out).expect_err("it hits the vise");
    assert!(why.contains("Set Bottom to 12.500 mm or higher"), "{why}");
    assert!(h.undo(&world) && h.undo(&world));
    h.execute(&world, CreateOperation::new(&world, "High", TOOL, SrcRef::Entity("part".into()), contour(12.5)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "High").expect("generate"));
    if let Err(why) = posting::post_setup(&world, &out) {
        assert!(!why.contains("fixture") && !why.contains("Set Bottom"), "free of the vise: {why}");
    }
    let _ = std::fs::remove_file(out);
}

/// Jaws with a step hold 3 mm of the stock. The frame of that vise stands on the step: the
/// jaw top is 3 mm over the stock's underside. That small grip gets no word.
#[test]
fn a_small_grip_is_no_reason_for_a_line() {
    let (world, mut h) = world_with(cube(Point3::new(-20., -20., 0.), Point3::new(20., 20., 15.)), 50., 15., Point3::ZERO);
    let mut p = camcraft_app::vise::presets()
        .map(|s| s.half_open())
        .find(|p| matches!(p.style, camcraft_app::vise::ViseStyle::SelfCentering(_)) && p.max_opening >= 100.0)
        .expect("a self-centering vise");
    if let camcraft_app::vise::ViseStyle::SelfCentering(sc) = &mut p.style {
        (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, 3.0, 1.5);
    }
    h.execute(&world, InsertVise::new(&world, &p, None, VisePlacement::FitStock).expect("fit"));
    let top = jaw_top_z(&world, None).expect("jaws");
    assert!((top - 3.0).abs() < 1e-9, "{top}");
    assert_eq!(face_advice(&world, None, Height::fixed(14.0), 0.0), None);
    assert_eq!(face_advice(&world, None, Height::fixed(2.0), 1.5), None, "it leaves 1.5 mm, over the jaws");
    let line = face_advice(&world, None, Height::fixed(1.0), 0.0).expect("under the jaw top");
    assert!(line.contains("2.000 mm under their top"), "{line}");
    let src = SrcRef::Entity("part".into());
    assert_eq!(contour_advice(&world, None, &src, Height::fixed(3.5)), None);
    assert!(contour_advice(&world, None, &src, Height::fixed(0.0)).is_some_and(|l| l.contains("Set Bottom to 3.500")), "over the jaws");
}

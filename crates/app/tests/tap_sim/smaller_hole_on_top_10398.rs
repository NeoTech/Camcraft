//! #10398: a tap through a smaller hole on top of the hole named by its record
//! must be refused at the post even when the record's floor sits at the step.
//! Provenance: our own fixtures over `stepped_10189.rs` and the table in #10398.

use camcraft_app::posting;

use super::stepped_10189::{STEP, job, stepped};
use super::*;

#[test]
fn smaller_hole_on_top_with_floor_at_step_is_held_at_post() {
    for (top_d, low_d) in [(6.7, 7.6), (6.7, 6.8), (6.7, 7.0), (6.8, 8.0)] {
        let world = job(stepped(top_d, low_d, BOTTOM), None, low_d / 2.0, STEP, 4.0);
        let case = format!("{top_d} over {low_d}, floor at step");
        let why = posting::post_setup_unwritten(&world).expect_err(&case);
        assert!(why.contains(&format!("{top_d:.2}")) || why.contains(&format!("{top_d:.3}")), "{case}: {why}");

        // The stated way round (naming the smaller top hole diameter) posts.
        let fixed = job(stepped(top_d, low_d, BOTTOM), None, top_d / 2.0, STEP, 4.0);
        let ok = posting::post_setup_unwritten(&fixed).unwrap_or_else(|e| panic!("{case} way round refused: {e}"));
        assert!(ok.program.contains("M30"), "{case}");
    }
}

#[test]
fn core_not_fitting_smaller_top_hole_with_floor_at_step_is_held() {
    // M8 x 1.25 core is 6.647 mm; a 6.4 mm hole on top over 7.6 mm below is refused at generate.
    let world = new_world();
    let mut h = History::default();
    let tap = catalog().into_iter().find(|(n, _)| *n == "TAP-M8").map(|(_, t)| t).expect("TAP-M8");
    h.execute(&world, AddTool::new(&world, "TAP-M8", tap).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("block", stepped(6.4, 7.6, BOTTOM)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "block".into() }, Location::default()).expect("stock"));
    let mut params = tap_params(7.6 / 2.0, Some(4.0));
    if let OpParams::Drill { holes, .. } = &mut params {
        holes[0].floor_z = STEP;
    }
    h.execute(&world, CreateOperation::new(&world, "Op1", "TAP-M8", SrcRef::Entity("block".into()), params).expect("create"));
    let why = GenerateOperation::new(&world, "Op1").err().map(|e| e.to_string()).expect("refused at generate");
    assert!(why.contains("6.647 mm minor diameter") && why.contains("not drilled yet"), "{why}");
}

#[test]
fn single_hole_through_with_floor_above_end_still_posts() {
    let world = job(stepped(6.8, 6.8, BOTTOM), None, 6.8 / 2.0, STEP, 4.0);
    let ok = posting::post_setup_unwritten(&world).expect("single through hole posts");
    assert!(ok.program.contains("M30"));
}

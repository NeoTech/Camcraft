//! #8273: what the second path may not do, and the stock that it is read in where that stock is not known.

use super::*;
use crate::commands::{AddTool, CreateOperation, DxfOptions, History, ImportDxf, SetStock};
use crate::machining2d::{Lead, Side};
use crate::operation::{FeatureSel, GeoSel, Height, HeightReference, OpType, seed_params};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::stock_sim::Unproven;

const OP: &str = "Contour";

/// A plate of 100 x 60 with chamfers of 8 mm in a block of 140 x 100 x 8, D6 in steps of 2 on the Arc entry. Its usual start is on a chamfer.
fn plate() -> (World, Operation) {
    let (w, mut h) = (crate::world::new_world(), History::default());
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 140.0, dy: 100.0, dz: 8.0 }, Location::default()).expect("the stock"));
    let at = [(-42, -30), (42, -30), (50, -22), (50, 22), (42, 30), (-42, 30), (-50, 22), (-50, -22)];
    let points: String = at.iter().map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).collect();
    let text = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n8\n70\n1\n{points}0\nENDSEC\n0\nEOF\n");
    h.execute(&w, ImportDxf::from_bytes(&w, None, "part.dxf", text.as_bytes(), &DxfOptions::default()).expect("the drawing"));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("the tool");
    h.execute(&w, AddTool::new(&w, "T", tool).expect("the tool"));
    let mut params = seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, lead, entry, side, climb, tolerance, tab_count, links, .. } = &mut params {
        let top = |z| Height::of(HeightReference::TopOfStock, z);
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (top(20.0), top(5.0), top(0.0), top(-8.0));
        (*stepdown, *tolerance, *tab_count, *climb) = (2.0, 0.01, 0, true);
        (*lead, *entry, *side) = (Lead::Perpendicular { length: 5.0 }, Entry3D::Arc, Side::Outside);
        links.level = crate::links::Link::Clearance;
    }
    let source = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::SketchLayer("cut".into()) }]);
    h.execute(&w, CreateOperation::new(&w, OP, "T", source, params).expect("the operation"));
    let op = crate::model::operation_of(&w, &crate::model::find_by_name(&w, OP).expect("the operation")).expect("its data");
    (w, op)
}

/// The path of the plate goes down on chords, where `change` has changed the job and the second jobs.
fn on_chords(change: impl Fn(&mut GenJob, Option<&mut SideStart>)) -> bool {
    let (w, op) = plate();
    let mut job = crate::operation::collect_job(&w, &op, OP).expect("a job");
    change(&mut job, None);
    let mut second = of(&w, &op, OP, &job).expect("second jobs");
    change(&mut job, Some(&mut second));
    job.side_start = Some(second);
    crate::operation::run_job(job).expect("a path").0.notes.iter().any(|n| n == OBLIQUE_ARC_NOTE)
}

/// In the block the usual path goes down into stock on the lower levels, and the second one as deep. It is taken only where that is known.
#[test]
fn stock_that_is_not_known_keeps_the_usual_path() {
    assert!(!on_chords(|_, _| {}));
    assert!(on_chords(|job, _| job.stock_doubt = Some(Unproven::CarriedDistrusted)), "the program ahead cannot be read");
    assert!(on_chords(|_, second| if let Some(s) = second { s.stock = None }), "no stock is stated");
    assert!(on_chords(|job, _| job.stock_cover_carried = Some(Vec::new())), "a carried stock with no program ahead");
}

/// A path with no oblique arc has nothing to win, and a second path with a warning of its own is turned down.
#[test]
fn a_path_with_no_chords_and_a_second_one_with_a_new_warning_keep_the_usual_path() {
    let (w, op) = plate();
    let moved = |change: fn(&mut Made)| {
        let job = crate::operation::collect_job(&w, &op, OP).expect("a job");
        let second = of(&w, &op, OP, &job).expect("second jobs");
        let mut usual = crate::operation::run_job(job).expect("the usual path");
        change(&mut usual);
        let moves = usual.0.moves.clone();
        second.better_of(usual).expect("a path").0.moves != moves
    };
    assert!(moved(|_| {}));
    assert!(!moved(|(path, _)| path.notes.retain(|n| n != OBLIQUE_ARC_NOTE)), "no chords");
    assert!(!moved(|(_, warns)| warns.clear()), "the second path names its ways down into stock");
}

/// A cancel while the second path is made ends the whole job. The usual path alone is not its answer.
#[test]
fn a_cancel_in_the_second_path_ends_the_job() {
    let (w, op) = plate();
    let job = crate::operation::collect_job(&w, &op, OP).expect("a job");
    let second = of(&w, &op, OP, &job).expect("second jobs");
    let usual = crate::operation::run_job(job).expect("the usual path");
    let _flag = camcraft_motion::cancel::Scope::install(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)));
    assert!(matches!(second.better_of(usual), Err(GenError::Cancelled)));
}

/// The tabs are measured from the start.
#[test]
fn a_job_with_tabs_has_no_second_path() {
    let (w, mut op) = plate();
    let second = |op: &Operation| of(&w, op, OP, &crate::operation::collect_job(&w, op, OP).expect("a job")).is_some();
    assert!(second(&op));
    if let OpParams::Contour { tab_count, .. } = &mut op.params {
        *tab_count = 1;
    }
    assert!(!second(&op));
}

/// The readings are those of a flat end.
#[test]
fn a_tool_with_round_corners_keeps_the_usual_path() {
    use crate::tools::ToolKind;
    let (w, op) = plate();
    let second = |kind, corner_r| {
        let mut job = crate::operation::collect_job(&w, &op, OP).expect("a job");
        (job.tool.kind, job.tool.corner_r) = (kind, corner_r);
        of(&w, &op, OP, &job).is_some()
    };
    assert!(second(ToolKind::EndMill, 0.0));
    assert!(!second(ToolKind::EndMill, 0.5) && !second(ToolKind::BallNose, 0.0) && !second(ToolKind::BullNose, 1.0));
}

#[test]
fn a_second_path_says_no_more_than_the_usual_one() {
    let (advice, blocks) = (Warning::StandInDive { at: 1, dives: 1 }, Warning::RapidInStock { at: 1 });
    let other = Warning::CarvesRoundRecess { at: 1 };
    assert!(blocks.blocks_post() && !advice.blocks_post() && !other.blocks_post());
    let made = |warns: &[Warning]| (Toolpath::new(Vec::new()), warns.to_vec());
    for (next, usual, ok) in [
        (vec![], vec![], true),
        (vec![advice], vec![advice], true),
        (vec![], vec![advice], true),
        (vec![advice], vec![], false),
        (vec![blocks], vec![advice], false),
        (vec![other], vec![advice], false),
        (vec![advice, other], vec![other, advice], true),
        (vec![blocks], vec![blocks], true),
    ] {
        assert_eq!(no_more_said(&made(&next), &made(&usual)), ok, "{next:?} after {usual:?}");
    }
    // The note of a cut outside the declared stock holds the post, and it is no warning.
    let mut noted = made(&[]);
    noted.0.notes.push(format!("{} 1 mm", crate::operation::CARRIED_OUTSIDE_DECLARED));
    assert!(!no_more_said(&noted, &made(&[])) && no_more_said(&noted, &noted));
}

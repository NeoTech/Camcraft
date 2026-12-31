//! #8921: what the read of a rapid down over a carried stock does not open, and the staleness of its answer.
//! Provenance: our own synthetic blocks; no vendor material.

use super::*;
use camcraft_app::commands::{ActivateSetup, CreatePatternFolder, EditOperationParams};
use camcraft_app::operation::{OpStatus, status_of};
use camcraft_app::schema::{PatternKind, PatternOrder};

/// A block that a setup on the way declares is in no solid of the stock. The post is held for it by name (#9140), also where it
/// is declared after the drill was made.
#[test]
fn a_block_that_a_setup_on_the_way_declares_holds_the_post() {
    for late in [false, true] {
        let wider = |job: &mut Job| job.stock([100.0, 60.0, 30.0], 0.0);
        let mut job = Job::on([100.0, 40.0, 30.0]);
        job.clean("D0", DRILL, hole_from((0.0, 0.0), 30.0));
        job.same("Setup2", "Setup1");
        if !late {
            wider(&mut job);
        }
        job.turned("Setup3", "Setup2", [0.0, 0.0, 30.0]);
        // Beside the first block, and in the block of Setup2.
        job.clean("D1", DRILL, hole(turn((20.0, 26.0), 30.0)));
        if late {
            job.posts();
            job.history.execute(&job.world, ActivateSetup::new(&job.world, Some("Setup2")).expect("Setup2"));
            wider(&mut job);
            job.history.execute(&job.world, ActivateSetup::new(&job.world, Some("Setup3")).expect("Setup3"));
        }
        let said = job.post().expect_err("held");
        assert!(said.contains("'Setup2'"), "late {late}: {said}");
    }
}

/// The slot of a mill of 6 mm that goes out from `at` along `out`, with its rapid down to `down`.
pub(super) fn way_out(at: (f64, f64), out: (f64, f64), down: f64) -> OpParams {
    let end = (at.0 + 8.0 * out.0, at.1 + 8.0 * out.1);
    let mut params = Slot { x: (at.0, end.0), y: at.1, width: 6.0, z: (down - 0.5, down - 2.5), clearance: 35.0, retract: down }.params();
    if let OpParams::Slot { b, .. } = &mut params {
        *b = Point2::new(end.0, end.1);
    }
    params
}

/// A round stock can stand past its mesh, so the mesh proves no air. The round of 80 mm has 32 facets, and their middles are
/// 0.19 mm in it. The mill is 0.1 mm in the round there, and it does not touch the mesh.
#[test]
fn a_mill_at_the_rim_of_a_turned_round_stock_is_held() {
    for k in 0..4 {
        let mut job = Job::on([100.0, 100.0, 30.0]);
        job.history.execute(&job.world, SetStock::new(&job.world, StockShape::Cylinder { diameter: 80.0, height: 30.0 }, Location::default()).expect("stock"));
        job.clean("D0", DRILL, hole_from((0.0, 0.0), 30.0));
        job.turned("Setup2", "Setup1", [0.0, 0.0, 30.0]);
        let out = turn((1.0, 0.0), 30.0 + 11.25 * (f64::from(k) + 0.5));
        let found = job.cut("Out", MILL, way_out((42.9 * out.0, 42.9 * out.1), out, 10.5)).expect("path");
        assert!(rapids(&found) > 0, "facet {k}: {found:?}");
        job.held("Out");
    }
}

/// The rapid of a mill beside the block is held from the first contact: 0.05 mm in each side and each corner, and not 0.05 mm
/// clear of them. No other law reads this rapid before.
#[test]
fn a_mill_beside_the_turned_block_is_held_from_the_first_contact() {
    // A place at the contact, and the way out of the block there.
    let (diagonal, r) = (0.5_f64.sqrt(), 3.0);
    let contacts = [
        ((20.0, 20.0), (0.0, 1.0)), ((-30.0, -20.0), (0.0, -1.0)), ((50.0, 5.0), (1.0, 0.0)), ((-50.0, -8.0), (-1.0, 0.0)),
        ((50.0, 20.0), (diagonal, diagonal)), ((-50.0, 20.0), (-diagonal, diagonal)), ((50.0, -20.0), (diagonal, -diagonal)),
    ];
    for deg in [0.0, 30.0, -47.0, 90.0] {
        for (at, out) in contacts {
            for (gap, held) in [(0.05, false), (-0.05, true)] {
                // One hole in the middle, so that the program starts in Setup1.
                let mut job = Job::on([100.0, 40.0, 30.0]);
                job.clean("D0", DRILL, hole_from((0.0, 0.0), 30.0));
                job.turned("Setup2", "Setup1", [0.0, 0.0, deg]);
                let d = r + gap;
                let params = way_out(turn((at.0 + d * out.0, at.1 + d * out.1), deg), turn(out, deg), 10.5);
                let found = job.cut("Out", MILL, params).expect("path");
                assert_eq!(rapids(&found) > 0, held, "{deg} degrees, {gap} mm at {at:?}: {found:?}");
                if held { job.held("Out") }
            }
        }
    }
}

/// The holder of 40 mm is 25 mm over the tip, and the block stands to Z30: at each turn the drill meets it with its holder.
#[test]
fn a_holder_over_the_turned_block_is_refused_at_each_turn() {
    for deg in [0.0, 30.0, -47.0, 90.0] {
        for at in [(20.0, 25.0), (0.0, 7.0)] {
            let mut job = opened([0.0, 0.0, deg]);
            let drill = catalog().into_iter().find(|(n, _)| *n == DRILL).map(|(_, t)| t).expect("catalog");
            let short = Tool { flute_len: 15.0, shank_len: 10.0, holder_d: 40.0, holder_len: 40.0, ..drill };
            job.history.execute(&job.world, AddTool::new(&job.world, "Short", short).expect("tool"));
            let said = job.cut("D1", "Short", hole(turn(at, deg)));
            assert!(said.as_ref().is_err_and(|e| e.contains("the holder feeds into the stock")), "{deg} degrees, {at:?}: {said:?}");
        }
    }
}

/// The deep slot of #8921 with a holder that is wider than the wide slot. The setups change nothing in what is said of the holder.
#[test]
fn a_holder_over_the_walls_of_a_carried_slot_is_named_as_in_one_setup() {
    let said = |carried: bool| {
        let mut job = Job::on([100.0, 40.0, 30.0]);
        job.clean("Wide", MILL, Slot { x: (-20.0, 20.0), y: 0.0, width: 26.0, z: (30.0, 16.0), clearance: 40.0, retract: 35.0 }.params());
        if carried {
            job.same("Setup2", "Setup1");
        }
        let mill = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog");
        let short = Tool { flute_len: 12.0, shank_d: 6.0, shank_len: 6.0, holder_d: 50.0, holder_len: 40.0, ..mill };
        job.history.execute(&job.world, AddTool::new(&job.world, "Short", short).expect("tool"));
        let deep = Slot { x: (-10.0, 10.0), y: 0.0, width: 6.0, z: (16.0, 6.0), clearance: 40.0, retract: 18.0 };
        let found = job.cut("Deep", "Short", deep.params()).expect("path");
        assert!(job.post().is_err(), "carried {carried}: {found:?}");
        found
    };
    let (one, two) = (said(false), said(true));
    let moves = |found: &[Warning]| found.iter().filter_map(|w| match w { Warning::ShankHit { at, .. } => Some(*at), _ => None }).collect::<Vec<_>>();
    assert!(!moves(&one).is_empty() && moves(&one) == moves(&two) && rapids(&two) == 0, "{one:?} {two:?}");
}

/// Two holes at the two sides of the block, with the hop between them at Z13: it goes through the block at each turn.
#[test]
fn a_hop_through_the_turned_block_is_held() {
    for deg in [0.0, 30.0, 90.0] {
        let mut params = hole(turn((0.0, 25.0), deg));
        if let OpParams::Drill { holes, retract_z, clearance_z, .. } = &mut params {
            let there = turn((0.0, -25.0), deg);
            holes.push(Hole { xy: Point2::new(there.0, there.1), ..holes[0] });
            (*retract_z, *clearance_z) = (Some(Height::fixed(13.0)), Height::fixed(13.0));
        }
        let mut job = opened([0.0, 0.0, deg]);
        let found = job.cut("D1", DRILL, params);
        assert!(found.as_ref().map_or(true, |w| rapids(w) > 0), "{deg} degrees: {found:?}");
        assert!(job.post().is_err(), "{deg} degrees posts");
    }
}

/// The copies of a pattern folder see other cuts: the finding stays, also where the two places are open.
#[test]
fn a_drill_in_a_pattern_folder_is_held() {
    let mut job = opened([0.0, 0.0, 30.0]);
    let (x, y) = turn((1.0, 0.0), 30.0);
    job.clean("D1", DRILL, hole((0.0, 0.0)));
    let line = PatternKind::Linear { dir: [x, y, 0.0], count: 2, spacing: 20.0 };
    job.history.execute(&job.world, CreatePatternFolder::new(&job.world, &line, PatternOrder::ByTool, &["D1".to_owned()]).expect("folder"));
    job.history.execute(&job.world, GenerateOperation::new(&job.world, "D1").expect("again"));
    job.held("D1");
}

/// The verdict reads the cuts and the blocks of the setups before, so a change of one makes the drill Stale.
#[test]
fn a_change_before_the_turn_makes_the_drill_stale() {
    let status = |job: &Job| status_of(&job.world, &model::find_by_name(&job.world, "D1").expect("D1"));
    let made = || {
        let mut job = opened([0.0, 0.0, 30.0]);
        job.clean("D1", DRILL, hole((0.0, 0.0)));
        assert_ne!(status(&job), OpStatus::Stale);
        job
    };
    let mut job = made();
    let shallow = Slot { x: (-30.0, 30.0), y: 0.0, width: 26.0, z: (30.0, 14.0), clearance: 55.0, retract: 35.0 };
    job.history.execute(&job.world, EditOperationParams::new(&job.world, "Opening", shallow.params()).expect("edit"));
    job.history.execute(&job.world, GenerateOperation::new(&job.world, "Opening").expect("again"));
    assert_eq!(status(&job), OpStatus::Stale, "a shallow opening");
    let mut job = made();
    job.history.execute(&job.world, AlignPartToSetup::angles(&job.world, "Setup2", [0.0, 0.0, 31.0]).expect("turn"));
    assert_eq!(status(&job), OpStatus::Stale, "another turn");
    let mut job = made();
    job.history.execute(&job.world, ActivateSetup::new(&job.world, Some("Setup1")).expect("Setup1"));
    job.stock([100.0, 40.0, 32.0], 0.0);
    assert_eq!(status(&job), OpStatus::Stale, "another block");
}

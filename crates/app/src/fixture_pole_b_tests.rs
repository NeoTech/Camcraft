//! A swing between the upright and A 90 is read at the B that the post writes (#9840).
//! Provenance: the numbers of the issue; the machines of the tests of #9778 and #8085.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::fixture::FixtureBox;
use crate::fixture_table_head::tests::endless_b_table;
use crate::fixture::a_turn_tests::{machine as a_table_with, seam_world};
use crate::geometry::Point3;

const KINDS: [MoveKind; 2] = [MoveKind::Feed, MoveKind::Rapid];

/// One move for each pose [A, B], all at the tip of the issue. An A 0 B 0 is the upright as stated.
fn swing(kind: MoveKind, poses: &[[f64; 2]]) -> Toolpath {
    let p = Point3::new(13.375, 39.968, 2.728);
    let feed = (kind == MoveKind::Feed).then_some(500.0);
    Toolpath::new(poses.iter().map(|[a, b]| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(kind, p, p, feed) }).collect())
}

/// The moves of `path` that strike the box of the issue on `m`, the box standing still or riding the part.
fn struck(m: &Machine, path: &Toolpath, stands_still: bool) -> Vec<usize> {
    let steel = FixtureBox { min: Point3::new(1.068, 16.481, 16.093), max: Point3::new(9.732, 20.087, 23.212) };
    struck_by(m, path, steel, stands_still, 10.0)
}

/// A 1 mm box on the tool axis, `up` mm from the tip, with the tool at A `a` and B `b`.
fn on_the_tool(up: f64, a: f64, b: f64) -> FixtureBox {
    let tip = swing(MoveKind::Rapid, &[[0.0, 0.0]]).moves[0].to;
    let axis = angles_to_axis([a, b, 0.0]).expect("an axis");
    let at = |d: f64| Point3::new(tip.x + up * axis[0] + d, tip.y + up * axis[1] + d, tip.z + up * axis[2] + d);
    FixtureBox { min: at(-0.5), max: at(0.5) }
}

/// A `holder` of 3 mm is no wider than the shank: the law reads a wider one with a margin at its nose.
fn struck_by(m: &Machine, path: &Toolpath, steel: FixtureBox, stands_still: bool, holder: f64) -> Vec<usize> {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: holder, holder_len: 20.0 };
    let steel = [steel];
    let (turning, fixed) = if stands_still { (&[][..], &steel[..]) } else { (&steel[..], &[][..]) };
    let wh = Workholding { a_turn_short: false, turning, fixed, axis: None, chain: None };
    let hits = swept_hits(&world, &op, path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0)).expect("judged");
    crate::fixture_struck::warned_moves(&hits)
}

/// The row of the issue: the strike is 1.8 mm deep with B held at 0, for each stated B.
#[test]
fn a_swing_to_the_pole_strikes_for_each_stated_b() {
    let m = endless_b_table();
    for (kind, b) in KINDS.into_iter().flat_map(|k| (-17..=17).map(move |i| (k, f64::from(i) * 10.0))) {
        for stands_still in [false, true] {
            assert_eq!(struck(&m, &swing(kind, &[[0.0, 0.0], [90.0, b]]), stands_still), vec![1], "{kind:?} B{b}, stands still: {stands_still}");
            // Back up again: the swing away from the pole sweeps the same space.
            assert_eq!(struck(&m, &swing(kind, &[[0.0, 0.0], [90.0, b], [0.0, 0.0]]), stands_still), vec![1, 2], "{kind:?} B{b} and back");
        }
    }
}

/// B 180 and B -180 are one pose, and the sweep turns between them through B 0. The table does not turn:
/// the swing is at B 180, where the box is.
#[test]
fn a_swing_to_the_pole_at_the_seam_is_read_at_the_held_b() {
    let m = endless_b_table();
    let steel = on_the_tool(15.0, 55.0, 180.0);
    for (kind, held, stated) in KINDS.into_iter().flat_map(|k| [(180.0, 180.0), (180.0, -180.0), (-180.0, 180.0), (-180.0, -180.0)].map(|(h, s)| (k, h, s))) {
        let path = swing(kind, &[[20.0, held], [90.0, stated]]);
        assert_eq!(struck_by(&m, &path, steel, false, 3.0), vec![1], "{kind:?}: B{held} held, B{stated} stated");
    }
}

/// A half turn out of the pole: the table goes to B -180 through B -90, and the letters say B 180.
#[test]
fn a_half_turn_out_of_the_pole_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [90.0, 0.0], [20.0, 180.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 55.0, -90.0), false, 3.0), vec![2], "{kind:?}");
    }
}

/// The function that the post gate calls, with the tool of the operation: steel on the shank half
/// way up the swing is struck. A swing at B 90 passes 7 mm beside it.
#[test]
fn the_post_gate_reads_the_swing_at_the_held_b() {
    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]]);
    let tip = path.moves[0].to;
    let s = 15.0 * std::f64::consts::FRAC_1_SQRT_2;
    let at = |d: f64| Point3::new(tip.x + d, tip.y - s + d, tip.z + s + d);
    let steel = [FixtureBox { min: at(-0.5), max: at(0.5) }];
    let hits = |m: &Machine| {
        machine::set(&world, "m.mch", Some(m));
        crate::fixture_struck::warned_moves(&crate::fixture_struck::op_hits(&world, &op, &path, &steel, &[], &[]).expect("judged"))
    };
    let held = endless_b_table();
    let mut stated = held.clone();
    stated.axes.iter_mut().find(|a| a.rotary && a.name == "B").expect("the B").travel = Some((-360.0, 360.0));
    assert_eq!(hits(&held), vec![1], "the table holds B 0");
    assert_eq!(hits(&stated), Vec::<usize>::new(), "a table with a travel turns to B 90 on the way");
}

/// The two laws of the post gate on one path, upright to A 90 with B 90 stated. A table that holds its B
/// is struck at the posted B (#9840), with a clamp that stands still in the job too. A lone A table cannot
/// stand the tool of that turn upright, so the clamp that stands still is refused by name (#9833).
#[test]
fn the_posted_b_and_the_lone_table_are_both_judged() {
    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let mut op = crate::model::operation_of(&world, &e).expect("operation");
    // A 3+2 kind: a rotary kind turns about a line of its own, and the lone table law leaves it alone.
    op.params = operation::OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: operation::Height::fixed(60.0),
        cut_z: operation::Height::fixed(0.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 90.0]]);
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    let mut clamp = rides;
    (clamp[0].min.x, clamp[0].max.x) = (900.0, 901.0);
    let said = |m: &Machine, fixed: &[FixtureBox]| {
        machine::set(&world, "m.mch", Some(m));
        crate::fixture_struck::op_hits(&world, &op, &path, &rides, fixed, &[]).map(|w| crate::fixture_struck::warned_moves(&w))
    };
    assert_eq!(said(&endless_b_table(), &clamp), Ok(vec![1]), "the table holds B 0");
    let why = said(&a_table_with(None), &clamp).expect_err("a lone table");
    assert!(why.contains("a fixture that stands still is not judged") && why.contains("no turn about its line"), "{why}");
    assert!(said(&a_table_with(None), &[]).is_ok(), "nothing stands still");
}

/// An A table under a B head goes to B 0 at the pole, whatever B the path states.
#[test]
fn a_chain_with_a_outside_is_read_at_b_zero() {
    let m = a_table_with(Some("b_head"));
    for (kind, b) in KINDS.into_iter().flat_map(|k| [-150.0, -40.0, 60.0, 170.0].map(|b| (k, b))) {
        assert_eq!(struck(&m, &swing(kind, &[[0.0, 0.0], [90.0, b]]), false), vec![1], "{kind:?} B{b}");
    }
}

/// The B along each path, by the machine: held, zero, or as stated.
#[test]
fn the_pole_takes_the_b_that_the_solver_writes() {
    let b_of = |m: &Machine, poses: &[[f64; 2]]| {
        posted(m, &swing(MoveKind::Rapid, poses)).map(|p| p.moves.iter().map(|mv| axis_to_angles(mv.axis.expect("stated"))[1].round()).collect::<Vec<_>>())
    };
    let endless = endless_b_table();
    assert_eq!(b_of(&endless, &[[0.0, 0.0], [90.0, 45.0]]), Some(vec![0.0, 0.0]));
    assert_eq!(b_of(&endless, &[[60.0, 30.0], [-90.0, 70.0], [90.0, 100.0]]), Some(vec![30.0, 30.0, 30.0]), "held from the lean before");
    // The sign of a half turn is the one that the table holds.
    assert_eq!(b_of(&endless, &[[20.0, 180.0], [90.0, -180.0]]), Some(vec![180.0, 180.0]));
    assert_eq!(b_of(&endless, &[[0.0, 0.0], [90.0, 0.0], [20.0, 180.0]]), Some(vec![0.0, 0.0, -180.0]));
    // One and a half turns on, the table at B 540 still comes from B 170: it stays B 180.
    let round = [[20.0, 90.0], [20.0, 180.0], [20.0, -90.0], [20.0, 0.0], [90.0, 0.0], [20.0, 170.0], [20.0, 180.0]];
    assert_eq!(b_of(&endless, &round), None, "one and a half turns");
    // The post writes these as stated: no second reading.
    assert_eq!(b_of(&endless, &[[90.0, 45.0]]), None, "nothing is held yet");
    assert_eq!(b_of(&endless, &[[0.0, 0.0], [60.0, 45.0]]), None, "no pole");
    let mut limited = endless_b_table();
    limited.axes.iter_mut().find(|a| a.rotary && a.name == "B").expect("the B").travel = Some((-360.0, 360.0));
    for (what, m) in [("a lone A", a_table_with(None)), ("a B on an A", a_table_with(Some("b_on_a"))), ("a B with a travel", limited)] {
        assert_eq!(b_of(&m, &[[0.0, 0.0], [90.0, 45.0]]), None, "{what}");
    }
}

/// #9955 (r5086867149): standing steel is read once on the source path, so a
/// clear box that only the re-solved `at_posted_b` path turns into is not
/// falsely held at a half turn.
#[test]
fn standing_steel_at_half_turn_is_judged_on_the_source_path_only() {
    let m = endless_b_table();
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(&m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: 10.0, holder_len: 20.0 };
    let stack = HolderStack::cylinder(&tool);
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 0.0], [20.0, 180.0]]);
    let alt = posted(&m, &path).expect("half-turn path has posted B");
    let run_src = machine_path_of(&world, &op, &path).expect("src").expect("table-head");
    let run_alt = machine_path_of(&world, &op, &alt).expect("alt").expect("table-head");
    let box_at = |x: f64, y: f64, z: f64| FixtureBox { min: Point3::new(x - 0.5, y - 0.5, z - 0.5), max: Point3::new(x + 0.5, y + 0.5, z + 0.5) };
    // Find a standing box that the re-solved `alt` hits while the real machine path `run_src` clears.
    let cand = [
        (-20.0, 15.0, 25.0),
        (20.0, 15.0, 25.0),
        (-20.0, -15.0, 25.0),
        (20.0, -15.0, 25.0),
        (25.0, 10.0, 25.0),
        (-25.0, 10.0, 25.0),
        (15.0, 0.0, 25.0),
        (-15.0, 0.0, 25.0),
    ]
    .into_iter()
    .map(|(x, y, z)| box_at(x, y, z))
    .find(|b| {
        standing_hits(&run_src, (&tool, &stack), std::slice::from_ref(b), None, &[], 0.0).is_empty()
            && !standing_hits(&run_alt, (&tool, &stack), std::slice::from_ref(b), None, &[], 0.0).is_empty()
    })
    .or_else(|| {
        // Fallback grid matching the review's 5 mm scan over standing space.
        (-30..=30)
            .step_by(5)
            .flat_map(|x| (-30..=30).step_by(5).flat_map(move |y| (10..=40).step_by(5).map(move |z| (x, y, z))))
            .map(|(x, y, z)| box_at(f64::from(x), f64::from(y), f64::from(z)))
            .find(|b| {
                standing_hits(&run_src, (&tool, &stack), std::slice::from_ref(b), None, &[], 0.0).is_empty()
                    && !standing_hits(&run_alt, (&tool, &stack), std::slice::from_ref(b), None, &[], 0.0).is_empty()
            })
    })
    .expect("review fixture must have a standing box clear on run_src and struck on run_alt");
    assert_eq!(struck_by(&m, &path, cand, true, 10.0), Vec::<usize>::new(), "false hold for {cand:?}");
}

/// #9955 (r5088625363): `fixture_clearance_gate::chain_not_checked` reports
/// "not computed" when `fixture_pole_b::posted` yields a second path.
#[test]
fn fixture_clearance_reports_not_checked_at_pole_with_different_posted_b() {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(&endless_b_table()));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let path = swing(MoveKind::Rapid, &[[0.0, 0.0], [90.0, 45.0]]);
    let why = crate::fixture_clearance::chain_not_checked(&world, &e, &op, &path, "OP")
        .expect("must report not computed");
    assert!(why.contains("not computed") && why.contains("posted B"), "{why}");
}

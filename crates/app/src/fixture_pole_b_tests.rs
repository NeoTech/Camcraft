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
    let steel = [steel];
    let (turning, fixed) = if stands_still { (&[][..], &steel[..]) } else { (&steel[..], &[][..]) };
    struck_on(m, path, (turning, fixed), holder).0
}

/// The moves of `path` that strike the steel that rides the part or the steel that stands still, and
/// those of them that only the other way round of the table has.
fn struck_on(m: &Machine, path: &Toolpath, (turning, fixed): (&[FixtureBox], &[FixtureBox]), holder: f64) -> (Vec<usize>, Vec<usize>) {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: holder, holder_len: 20.0 };
    let wh = Workholding { a_turn_short: false, turning, fixed, axis: None, chain: None };
    let (hits, other) = swept_hits(&world, &op, path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0)).expect("judged");
    (crate::fixture_struck::warned_moves(&hits), crate::fixture_struck::warned_moves(&other))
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

/// An A table under a B head, with the `rollover` of its A as given.
fn a_table_b_head(rollover: Option<bool>) -> Machine {
    let mut m = a_table_with(Some("b_head"));
    m.axes.iter_mut().find(|a| a.rotary && a.name == "A").expect("the A").rollover = rollover;
    m
}

/// A 1 mm box where the tip of [`swing`] stands when the A table is at 180 (about X, the pivot at the origin).
fn at_a180() -> FixtureBox {
    let tip = swing(MoveKind::Rapid, &[[0.0, 0.0]]).moves[0].to;
    let at = |d: f64| Point3::new(tip.x + d, d - tip.y, d - tip.z);
    FixtureBox { min: at(-0.5), max: at(0.5) }
}

/// One job that needs the two laws. The swing to the pole strikes the steel that rides the part at the
/// posted B 0 only (#9840). The turn from A 120 to A -120 goes through A 0 as posted, and a control that
/// wraps the table goes through A 180, where a clamp stands still (#9841).
#[test]
fn the_posted_b_and_the_other_way_round_are_both_judged() {
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    let clamp = [at_a180()];
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [90.0, 60.0], [120.0, 0.0], [-120.0, 0.0]]);
        for rollover in [Some(true), None] {
            let m = a_table_b_head(rollover);
            assert_eq!(struck_on(&m, &path, (&rides, &clamp), 3.0), (vec![1, 3], vec![3]), "{kind:?} {rollover:?}");
            assert_eq!(struck_on(&m, &path, (&rides, &[]), 3.0), (vec![1], vec![]), "{kind:?} {rollover:?}: no clamp");
            assert_eq!(struck_on(&m, &path, (&[], &clamp), 3.0), (vec![3], vec![3]), "{kind:?} {rollover:?}: the clamp alone");
        }
        assert_eq!(struck_on(&a_table_b_head(Some(false)), &path, (&rides, &clamp), 3.0), (vec![1], vec![]), "{kind:?}: one way");
    }
}

/// One move has the two strikes: at the posted B on the steel that rides the part, and on the other way
/// round on the clamp. The posted program strikes, so the move is not one of the other way only.
#[test]
fn a_strike_at_the_posted_b_is_not_called_one_of_the_other_way() {
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    let clamp = [at_a180()];
    for kind in KINDS {
        let path = swing(kind, &[[-90.0, 0.0], [90.0, 60.0]]);
        let m = a_table_b_head(None);
        assert_eq!(struck_on(&m, &path, (&[], &clamp), 3.0), (vec![1], vec![1]), "{kind:?}: the clamp alone");
        assert_eq!(struck_on(&m, &path, (&rides, &[]), 3.0), (vec![1], vec![]), "{kind:?}: the steel on the part alone");
        assert_eq!(struck_on(&m, &path, (&rides, &clamp), 3.0), (vec![1], vec![]), "{kind:?}: the two");
    }
}

/// The same moves on a lone A table and on an A table under a B head. The first turns about X, in pieces that
/// each report their own move (#9863). The second goes to B 0, and can wrap (#9841). No machine has the two
/// laws: a table with no head beside it is not read on the other way round.
#[test]
fn a_lone_table_and_a_table_that_can_wrap_each_keep_their_law() {
    let rides = [on_the_tool(15.0, 45.0, 0.0)];
    let clamp = [at_a180()];
    for (kind, rollover) in KINDS.into_iter().flat_map(|k| [Some(true), None].map(|r| (k, r))) {
        let path = swing(kind, &[[0.0, 0.0], [0.0, 0.0], [90.0, 60.0], [120.0, 0.0], [-120.0, 0.0]]);
        let mut lone = a_table_with(None);
        lone.axes.iter_mut().find(|a| a.rotary).expect("the A").rollover = rollover;
        assert!(crate::swing_pieces::about_x(&lone, &path).is_some(), "the turns of a lone table");
        assert_eq!(struck_on(&lone, &path, (&rides, &[]), 3.0), (vec![2], vec![]), "{kind:?} {rollover:?}: a lone table");
        let pair = a_table_b_head(rollover);
        assert!(crate::swing_pieces::about_x(&pair, &path).is_none(), "the pair turns by its joints");
        assert_eq!(struck_on(&pair, &path, (&rides, &clamp), 3.0), (vec![2, 4], vec![4]), "{kind:?} {rollover:?}: a table and a head");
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

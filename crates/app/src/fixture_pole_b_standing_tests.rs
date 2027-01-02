//! Steel that stands still beside a table that turns in one move of the operation and stands in another
//! one (review 8210100917 of #9880).
//! Provenance: the job of that review; the machines of the parent module.

use super::*;
use crate::machine::Machine;

/// Steel on the shank half way to the pole, at the B 0 that the table holds.
fn on_the_way() -> FixtureBox {
    on_the_tool(15.0, 45.0, 0.0)
}

/// The table stands still while the head goes to A 90, and turns in a different move: later, before, or not at
/// all. The strike on the way to the pole is the same one. A box at the stated B is not on the way.
#[test]
fn a_turn_of_the_table_in_another_move_does_not_hide_a_clamp() {
    let m = endless_b_table();
    type Row<'a> = (&'a str, &'a [[f64; 2]], &'a [usize]);
    let rows: [Row; 3] = [
        ("no turn", &[[0.0, 0.0], [90.0, 90.0]], &[1]),
        ("a later turn", &[[0.0, 0.0], [90.0, 90.0], [0.0, 0.0], [0.0, 0.0], [30.0, 40.0]], &[1, 2]),
        ("a turn before", &[[30.0, 40.0], [0.0, 0.0], [90.0, 90.0]], &[2]),
    ];
    for (kind, (name, poses, want)) in KINDS.into_iter().flat_map(|k| rows.map(|r| (k, r))) {
        for joints in [true, false] {
            assert_eq!(struck_as(&m, &swing(kind, poses), on_the_way(), (true, 3.0), joints), want, "{kind:?}, {name}, joints: {joints}");
        }
    }
    for kind in KINDS {
        let path = swing(kind, rows[1].1);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 45.0, 90.0), true, 3.0), Vec::<usize>::new(), "{kind:?}: the stated B");
    }
}

/// The same on a table A under a head B: at B 90 the table keeps its A, and the head alone goes there.
#[test]
fn a_head_b_swings_past_a_clamp_with_the_table_at_zero() {
    let m = a_table_b_head(Some(false));
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [0.0, 90.0], [0.0, 0.0], [40.0, 0.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 0.0, 45.0), true, 3.0), vec![1, 2], "{kind:?}");
    }
}

/// Haas and Tormach write A alone, so a B table under an A head never turns: from the upright to A 120 the tool
/// goes over A 90. The letters say A 60 B 180, and the joints of the solver turn the table.
#[test]
fn a_post_that_writes_a_alone_leaves_the_b_table_at_zero() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [60.0, 180.0]]);
        let steel = on_the_tool(15.0, 90.0, 0.0);
        assert_eq!(struck_as(&m, &path, steel, (true, 3.0), false), vec![1], "{kind:?}: A goes over 90");
    }
    // The law of a feed puts an upright column round a leaning holder, so the control is a rapid.
    let path = swing(MoveKind::Rapid, &[[0.0, 0.0], [60.0, 180.0]]);
    assert_eq!(struck_as(&m, &path, on_the_tool(15.0, 90.0, 0.0), (true, 3.0), true), Vec::<usize>::new(), "the joints stop at A 60");
}

/// #10244. Two tables, or a pair that states nothing for either rotary. A clamp the part frame
/// already strikes stays a strike. A clamp that frame misses is refused by name. One A table keeps today's verdicts.
fn two_tables(inner: &str, outer: &str) -> Machine {
    let mut m = super::a_table_b_head(None);
    for r in m.axes.iter_mut().filter(|r| r.rotary) {
        r.turns_part = Some(true);
        r.axis = Some(if r.name == "A" { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] });
        r.parent = (r.name == inner).then(|| outer.to_owned());
    }
    m
}

fn nothing_stated() -> Machine {
    let mut m = super::a_table_b_head(None);
    for r in m.axes.iter_mut().filter(|r| r.rotary) {
        r.turns_part = None;
    }
    m
}

/// A fixture declared fixed, so the refusal names it. The box the caller
/// passes is the steel; this marker is what #10244 refuses on.
fn declare_clamp(world: &flecs_ecs::prelude::World) {
    let e = crate::model::spawn(world, "clamp");
    e.entity_view(world).set(crate::schema::FixtureDef { fixed: true, ..Default::default() });
}

/// The gate on one still clamp, with a shank that reaches 30 mm up the tool.
fn still(m: &Machine, path: &Toolpath, steel: FixtureBox) -> Result<Vec<usize>, String> {
    let (world, _h, _) = seam_world();
    declare_clamp(&world);
    machine::set(&world, "m.mch", Some(m));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 3.0, holder_len: 1.0 };
    let steel = [steel];
    let wh = Workholding { a_turn_short: false, turning: &[], fixed: &steel, axis: None, chain: None };
    swept_hits(&world, &op, path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0), true).map(|(hits, _)| crate::fixture_struck::warned_moves(&hits))
}

/// A tilt the operation holds. The path does not pass the upright, so a box on the upright tool is not on it.
fn held_a90() -> Toolpath {
    swing(MoveKind::Rapid, &[[90.0, 0.0], [90.0, 0.0]])
}

#[test]
fn an_a_table_that_carries_a_b_keeps_the_shank_strike() {
    let got = still(&two_tables("B", "A"), &held_a90(), on_the_tool(30.0, 90.0, 0.0)).expect("a strike stays");
    assert_eq!(got, vec![0, 1]);
}

#[test]
fn a_b_table_that_carries_an_a_keeps_the_shank_strike() {
    let got = still(&two_tables("A", "B"), &held_a90(), on_the_tool(30.0, 90.0, 0.0)).expect("a strike stays");
    assert_eq!(got, vec![0, 1]);
}

#[test]
fn a_clear_clamp_on_two_tables_is_refused_without_loading_again() {
    let path = held_a90();
    let steel = on_the_tool(30.0, 0.0, 0.0);
    for (what, m) in [("A carries B", two_tables("B", "A")), ("B carries A", two_tables("A", "B"))] {
        refused_clear(what, still(&m, &path, steel), true);
    }
}

#[test]
fn an_unstated_pair_keeps_a_strike_and_refuses_a_clear() {
    let m = nothing_stated();
    let strike = still(&m, &held_a90(), on_the_tool(30.0, 90.0, 0.0)).expect("a strike stays");
    assert_eq!(strike, vec![0, 1], "{strike:?}");
    refused_clear("the upright shank", still(&m, &held_a90(), on_the_tool(30.0, 0.0, 0.0)), false);
}

/// A 1 mm box on the upright machine-frame shank, 30 mm above the tip at the origin.
/// At A -90 the part-frame tool lies over, so this box is not on that tool.
fn upright_shank() -> FixtureBox {
    let p = crate::geometry::Point3::new;
    FixtureBox { min: p(-0.5, -0.5, 29.5), max: p(0.5, 0.5, 30.5) }
}

/// Poses [A, B] with the tip at the origin, so `upright_shank` is on the tool only while it stands up.
fn at_origin(poses: &[[f64; 2]]) -> Toolpath {
    let p = crate::geometry::Point3::new(0.0, 0.0, 0.0);
    Toolpath::new(poses.iter().map(|[a, b]| {
        crate::cl::Move { axis: crate::cl::angles_to_axis([*a, *b, 0.0]), ..crate::cl::Move::new(crate::cl::MoveKind::Rapid, p, p, None) }
    }).collect())
}

/// The post gate (`op_hits_by`) on one still clamp.
fn posted(m: &Machine, path: &Toolpath, steel: FixtureBox, joints: bool) -> Result<Vec<usize>, String> {
    let (world, _h, _) = seam_world();
    declare_clamp(&world);
    machine::set(&world, "m.mch", Some(m));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let steel = [steel];
    crate::fixture_struck::op_hits_by(&world, None, &op, path, (&[], &steel), &[], joints).map(|w| crate::fixture_struck::warned_moves(&w))
}

/// Two tables as a file from before #804: nested, and neither rotary states what it turns or a work length.
fn saved_before(inner: &str, outer: &str) -> Machine {
    let mut m = two_tables(inner, outer);
    for r in m.axes.iter_mut().filter(|r| r.rotary) {
        r.turns_part = None;
        r.nose_to_axis = None;
        r.axis_to_table = None;
    }
    m
}

/// A clear from the post gate is the bug. The refusal names the machine, and only an unstated pair says to load it again.
fn refused_clear(what: &str, got: Result<Vec<usize>, String>, stated_tables: bool) {
    let why = got.expect_err(what);
    assert!(why.contains("is not judged") && why.contains("clamp"), "{what}: {why}");
    if stated_tables {
        assert!(why.contains("turns the part on both") && !why.contains("load the machine again"), "{what}: {why}");
    } else {
        assert!(why.contains("does not state whether its rotaries") && why.contains("load the machine again"), "{what}: {why}");
    }
}

/// #10244: the shipped two-table machine, a held A-90, and no fixture. The
/// derived table is in the fixed list. That list alone does not refuse, so
/// the post posts.
#[test]
fn a_shipped_machine_with_no_fixture_posts_a_held_a90() {
    let m = crate::machine::parse_mch(include_str!("../../../assets/machines/horizontal-ab-5axis-g550style.mch")).expect("shipped");
    let (world, _h, _) = seam_world();
    machine::set(&world, "horizontal-ab-5axis-g550style.mch", Some(&m));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let (turning, fixed) = crate::fixture::workholding_for(&world, op.setup.as_deref());
    assert!(crate::fixture::fixed_names(&world, op.setup.as_deref()).is_empty(), "no declared fixture");
    assert!(!fixed.is_empty(), "the derived table stays in the list");
    let path = swing(MoveKind::Rapid, &[[-90.0, 0.0], [-90.0, 0.0]]);
    crate::fixture_struck::op_hits_by(&world, None, &op, &path, (&turning, &fixed), &[], true).expect("posts");
}

/// #10244: a file from before #804 nests the two tables and omits the work lengths. That is not a
/// tilting head. A held tilt, and a lean whose letters change, both miss the upright shank in the
/// part frame. The post refuses them by name. Both nest orders, and both joint orders.
#[test]
fn a_pre_804_nested_pair_does_not_post_the_upright_shank_clear() {
    let paths = [
        ("held A-90", &[[-90.0, 0.0], [-90.0, 0.0]][..]),
        ("A-80 dust", &[[-80.0, 0.0], [-80.001, 0.0]][..]),
        ("A-70 to A-75", &[[-70.0, 0.0], [-75.0, 0.0]][..]),
        ("B at A-45", &[[-45.0, 0.0], [-45.0, 10.0]][..]),
        ("A-45 to A-90", &[[-45.0, 0.0], [-90.0, 0.0]][..]),
    ];
    for (order, m) in [("B in A", saved_before("B", "A")), ("A in B", saved_before("A", "B"))] {
        for joints in [true, false] {
            for (name, poses) in paths {
                refused_clear(&format!("{order}, {name}, joints {joints}"), posted(&m, &at_origin(poses), upright_shank(), joints), false);
            }
        }
    }
}

/// Two stated tables already strike this upright shank, a held lean and a lean whose letters
/// change. The refusal must not hide that strike. A clear is refused in the tests above.
#[test]
fn a_stated_pair_keeps_the_upright_shank_strike() {
    let paths = [("dust", &[[-80.0, 0.0], [-80.001, 0.0]][..]), ("held", &[[-90.0, 0.0], [-90.0, 0.0]][..])];
    for (order, m) in [("B in A", two_tables("B", "A")), ("A in B", two_tables("A", "B"))] {
        for joints in [true, false] {
            for (name, poses) in paths {
                let hit = posted(&m, &at_origin(poses), upright_shank(), joints).expect("a strike stays");
                assert!(!hit.is_empty(), "{order}, {name}, joints {joints}: {hit:?}");
            }
        }
    }
}

#[test]
fn one_a_table_keeps_the_strike_and_the_clear_clamp() {
    let m = crate::fixture::a_turn_tests::machine(None);
    let path = held_a90();
    assert_eq!(still(&m, &path, on_the_tool(30.0, 90.0, 0.0)).expect("judged"), vec![0, 1], "the shank");
    assert_eq!(still(&m, &path, on_the_tool(30.0, 0.0, 0.0)).expect("judged"), Vec::<usize>::new(), "clear");
}

/// Stacked rotaries have a track with the joints of each move. Its steel is read there, and not again on the
/// pieces of a turn, whose numbers are not those of the moves.
#[test]
fn a_stacked_chain_is_read_on_its_track_and_not_on_the_pieces() {
    use crate::verify::{ChainLink, ChainSpan, RotaryAxis, TurningChain};
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(&endless_b_table()));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: 3.0, holder_len: 20.0 };
    let path = swing(MoveKind::Rapid, &[[0.0, 0.0], [90.0, 90.0]]);
    let tip = path.moves[0].to;
    let link = |name: &str, dir| ChainLink { name: name.into(), line: RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir } };
    // The track of move 1 holds the tool upright at the tip.
    let span = |at| ChainSpan { at, tip: [tip; 2], axis: [[0.0, 0.0, 1.0]; 2], joints: [vec![0.0; 2], vec![0.0; 2]] };
    let chain = TurningChain { links: vec![link("A", [1.0, 0.0, 0.0]), link("C", [0.0, 0.0, 1.0])], track: vec![span(0), span(1)] };
    let struck = |steel: FixtureBox| {
        let steel = [steel];
        let wh = Workholding { a_turn_short: false, turning: &[], fixed: &steel, axis: None, chain: Some(&chain) };
        let (hits, _) = swept_hits(&world, &op, &path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0), true).expect("judged");
        crate::fixture_struck::warned_moves(&hits)
    };
    assert!(struck(on_the_tool(15.0, 0.0, 0.0)).contains(&1), "on the track");
    assert_eq!(struck(on_the_way()), Vec::<usize>::new(), "on the pieces only");
}

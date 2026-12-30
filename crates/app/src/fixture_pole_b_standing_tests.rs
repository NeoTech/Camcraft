//! Steel that stands still beside a table that turns in one move of the operation and stands in another
//! one (review 8210100917 of #9880).
//! Provenance: the job of that review; the machines of the parent module.

use super::*;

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

/// The moves of `path` that the post gate says strike `steel`, which stands still, for the Rotary Parallel about
/// X of [`seam_world`] on machine `m`: with the line of that operation, as the gate takes it.
fn rotary_kind_struck(m: &Machine, path: &Toolpath, steel: FixtureBox, joints: bool) -> Vec<usize> {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    assert!(crate::fixture::fixed_rotary_axis_of(&world, &op).is_some(), "the operation has a line of its own");
    let hits = crate::fixture_struck::op_hits_by(&world, Some(&e), &op, path, (&[], &[steel]), &[], joints).expect("judged");
    crate::fixture_struck::warned_moves(&hits)
}

/// Two moves on one tip with the tool from below. The letters say A 0 B 180.
fn from_below(kind: MoveKind) -> Toolpath {
    swing(kind, &[[0.0, 180.0], [0.0, 180.0]])
}

/// The steel 15 mm along the shank of [`from_below`], where a table at A 180 puts it: over the turned tip.
fn on_the_shank_at_a180() -> FixtureBox {
    let mut steel = at_a180();
    (steel.min.z, steel.max.z) = (steel.min.z + 15.0, steel.max.z + 15.0);
    steel
}

/// #10232: a rotary kind about X that holds the tool on its head, on an A table under a B head. The post writes
/// A 0 B 180: the table stands, and the head turns over. A clamp is read there, and not with the table at A 180.
#[test]
fn a_tool_on_its_head_over_a_standing_a_table_strikes_a_clamp_under_the_tip() {
    let m = a_table_b_head(Some(false));
    for kind in KINDS {
        let path = from_below(kind);
        assert_eq!(rotary_kind_struck(&m, &path, on_the_tool(15.0, 0.0, 180.0), true), vec![0, 1], "{kind:?}: under the tip");
        assert_eq!(rotary_kind_struck(&m, &path, on_the_tool(15.0, 0.0, 0.0), true), Vec::<usize>::new(), "{kind:?}: over the tip");
        assert_eq!(rotary_kind_struck(&m, &path, on_the_shank_at_a180(), true), Vec::<usize>::new(), "{kind:?}: where A 180 puts it");
    }
}

/// The same path on a lone A table: there the part does turn, and the tool stands upright over the turned tip.
#[test]
fn a_lone_a_table_still_turns_the_part_under_a_tool_from_below() {
    let m = a_table_with(None);
    for kind in KINDS {
        let path = from_below(kind);
        assert_eq!(rotary_kind_struck(&m, &path, on_the_shank_at_a180(), true), vec![0, 1], "{kind:?}: over the turned tip");
        assert_eq!(rotary_kind_struck(&m, &path, on_the_tool(15.0, 0.0, 180.0), true), Vec::<usize>::new(), "{kind:?}: under the tip");
    }
}

/// The head alone goes from one lean to another over the standing A table. The way is that of our own kinematics:
/// the tool stands on its tip at (sin B, 0, cos B). A clamp on the shank anywhere on that way is found.
#[test]
fn no_clamp_on_the_way_of_the_head_is_missed_with_the_table_at_zero() {
    let m = a_table_b_head(Some(false));
    let leans = [-180.0, -135.0, -60.0, 45.0, 100.0, 180.0];
    let mut read = 0;
    for (from, to) in leans.into_iter().flat_map(|a| leans.map(|b| (a, b))) {
        let path = swing(MoveKind::Rapid, &[[0.0, from], [0.0, to]]);
        let Ok(poses) = crate::fixture_table_head::poses(&m, crate::verify::HeadTilt::B, &path) else { continue };
        if poses.iter().any(|p| p.table != 0.0) {
            continue; // the solver turns the table: #9778
        }
        read += 1;
        for s in [0.0, 0.3, 0.7, 1.0] {
            let b = (poses[0].head + (poses[1].head - poses[0].head) * s).to_radians();
            let tip = path.moves[0].to;
            let at = |d: f64| Point3::new(tip.x + 15.0 * b.sin() + d, tip.y + d, tip.z + 15.0 * b.cos() + d);
            let hits = rotary_kind_struck(&m, &path, FixtureBox { min: at(-0.5), max: at(0.5) }, true);
            assert!(hits.contains(&1), "B{from} to B{to}, posted {poses:?}, at {s}: {hits:?}");
        }
    }
    assert!(read >= 20, "{read} pairs keep the table at zero");
}

/// Which jobs leave the line of the operation: the table stands on the whole path. A post that writes A alone turns
/// an A table by its letter, so its reading stays. An A head never turns its B table there.
#[test]
fn only_a_table_that_stands_on_the_whole_path_leaves_the_line_of_the_operation() {
    use crate::fixture_table_head::table_stays_at_zero;
    let below = from_below(MoveKind::Feed);
    let turned = swing(MoveKind::Feed, &[[0.0, 180.0], [40.0, 0.0]]);
    let m = a_table_b_head(Some(false));
    assert!(table_stays_at_zero(&m, &below, true) && !table_stays_at_zero(&m, &below, false), "an A table");
    assert!(!table_stays_at_zero(&m, &turned, true), "the table turns in one move");
    assert!(!table_stays_at_zero(&a_table_with(None), &below, true), "a lone table");
    assert!(!table_stays_at_zero(&a_table_with(Some("b_on_a")), &below, true), "two tables");
    let (b_table, up) = (endless_b_table(), swing(MoveKind::Feed, &[[0.0, 0.0], [60.0, 0.0]]));
    assert!(table_stays_at_zero(&b_table, &up, true) && table_stays_at_zero(&b_table, &up, false), "a B table under an A head");
    for kind in KINDS {
        assert_eq!(rotary_kind_struck(&m, &from_below(kind), on_the_shank_at_a180(), false), vec![0, 1], "{kind:?}: A alone is written");
    }
}

/// The post gate and the clearance report on the job of the issue, with a clamp of the document that stands still.
#[test]
fn the_post_and_the_clearance_report_find_the_clamp_under_the_tip() {
    use crate::commands::{GenerateOperation, ImportModel, SelectPost, SetFixtureFixed, TagFixture};
    use crate::fixture_clearance::ClearanceStatus;
    for (steel, strikes) in [(on_the_tool(15.0, 0.0, 180.0), true), (on_the_shank_at_a180(), false)] {
        let (world, mut h, _) = seam_world();
        h.execute(&world, ImportModel::from_mesh("clamp", crate::geometry::cube(steel.min, steel.max)));
        h.execute(&world, TagFixture::new(&world, "clamp", None).expect("a fixture"));
        h.execute(&world, SetFixtureFixed::new(&world, "clamp", true).expect("stands still"));
        h.execute(&world, SelectPost::new(&world, crate::schema::PostRef::Named("Fanuc".into())).expect("post"));
        machine::set(&world, "m.mch", Some(&a_table_b_head(Some(false))));
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
        let e = crate::model::find_by_name(&world, "OP").expect("op");
        e.entity_view(&world).set(crate::schema::Toolpath::new(from_below(MoveKind::Feed), Vec::new()));
        let gate = crate::posting::verification_report(&world);
        let named = gate.problems.iter().zip(gate.kind_names()).any(|(p, k)| k == Some("fixture") && p.contains("clamp"));
        assert_eq!(named, strikes, "the post: {:?}", gate.problems);
        let report = crate::fixture_clearance::for_setup(&world, None);
        let row = report.operations.iter().find(|o| o.key == "OP").expect("the row of the operation");
        let hit = row.entries.iter().any(|e| e.fixture == "clamp" && e.collision);
        assert_eq!((hit, report.status == ClearanceStatus::Collision), (strikes, strikes), "the report: {row:?}");
    }
}

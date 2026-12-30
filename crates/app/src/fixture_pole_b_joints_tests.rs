//! The fixture laws on a turn that the joints make on a side of their own (#9846, #9954).
//! Provenance: as the parent module.

use super::*;

/// The travel of A leaves only A -90 B 180 (the pre-check of #9845): the tool goes round by +X. A cube on the
/// shank there is struck, and the stated way and the one at B 0 pass it 15 mm beside.
#[test]
fn a_chain_that_goes_to_a_minus_90_b_180_is_read_on_that_way() {
    let open = a_table_with(Some("b_head"));
    let flips = crate::pole_swing::tests::with_travel(open.clone(), "A", (-120.0, 30.0));
    let steel = on_the_tool(15.0, 0.0, 90.0);
    for (kind, b) in KINDS.into_iter().flat_map(|k| [0.0, 50.0, -50.0, 170.0].map(|b| (k, b))) {
        let path = swing(kind, &[[0.0, 0.0], [90.0, b]]);
        assert_eq!(struck_by(&flips, &path, steel, false, 3.0), vec![1], "{kind:?} B{b}: to A -90 B 180");
    }
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 0.0]]);
    assert_eq!(struck_by(&open, &path, steel, false, 3.0), Vec::<usize>::new(), "to A 90 B 0");
}

/// A half turn with no pole in the path: the table goes through B -90, and the letters through B 90.
#[test]
fn a_half_turn_with_no_pole_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 0.0], [20.0, 180.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 20.0, -90.0), false, 3.0), vec![1], "{kind:?}");
    }
}

/// The table that stands at B 180 goes on to B 360 (finding 5086867166): out of the pole back to the upright
/// it passes B 234 and not B 126.
#[test]
fn a_turn_out_of_the_pole_from_b_180_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 180.0], [90.0, 180.0], [0.0, 0.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 63.0, 234.0), false, 3.0), vec![2], "{kind:?}");
    }
}

/// Steel that stands still is read one time, at the joints (finding 5086867149): a clamp that the half turn
/// of the table to B -180 passes is not held for a turn to B 180.
#[test]
fn a_clamp_that_the_half_turn_passes_stays_clear() {
    let m = endless_b_table();
    // A 1 mm box of the grid of the finding, and one 5 mm nearer.
    let clamp = |x: f64| FixtureBox { min: Point3::new(x - 0.5, 14.5, 24.5), max: Point3::new(x + 0.5, 15.5, 25.5) };
    let half_turn = |kind| swing(kind, &[[0.0, 0.0], [90.0, 0.0], [20.0, 180.0]]);
    for kind in KINDS {
        assert_eq!(struck_by(&m, &half_turn(kind), clamp(-20.0), true, 3.0), Vec::<usize>::new(), "{kind:?}: off the way");
    }
    assert_eq!(struck_by(&m, &half_turn(MoveKind::Feed), clamp(-15.0), true, 3.0), vec![2], "on the way");
}

/// The mirror of A -90 B 180: a travel with A 90 only, and A -90 stated (finding 5086764288).
#[test]
fn a_stated_a_minus_90_that_posts_a_90_b_180_is_read_on_that_way() {
    let open = a_table_with(Some("b_head"));
    let flips = crate::pole_swing::tests::with_travel(open.clone(), "A", (-30.0, 120.0));
    let steel = on_the_tool(15.0, 0.0, 90.0);
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [-90.0, 0.0]]);
        assert_eq!(struck_by(&flips, &path, steel, false, 3.0), vec![1], "{kind:?}: to A 90 B 180");
        assert_eq!(struck_by(&open, &path, steel, false, 3.0), Vec::<usize>::new(), "{kind:?}: to A -90 B 0");
    }
}

/// The table stands at the seam and turns on through the pole (finding 5086764275): from B 180 to B 60.
#[test]
fn a_turn_on_from_the_seam_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 180.0], [90.0, 70.0], [35.0, 60.0]]);
        // Half way out of the pole the joints are A 62.5 B 120; the letters are at B 65. (The letters of move 1
        // pass near that box too: the stated way counts as before.)
        let hits = struck_by(&m, &path, on_the_tool(15.0, 62.5, 120.0), false, 3.0);
        assert!(hits.contains(&2), "{kind:?}: {hits:?}");
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 62.5, 0.0), false, 3.0), Vec::<usize>::new(), "{kind:?}: off the way");
    }
}

/// The upright to a lean with an A and a B on a chain with A outside, no pole in it (row 4 of #9954).
#[test]
fn a_chain_with_a_outside_is_read_in_its_joints_with_no_pole() {
    let m = a_table_with(Some("b_head"));
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [30.0, -150.0]]);
        let half = at_joints(&m, &path, 1, 0.5);
        let steel = around(along(path.moves[1].to, half, 15.0), 0.5);
        assert_eq!(struck_by(&m, &path, steel, false, 3.0), vec![1], "{kind:?}");
        let mirror = around(along(path.moves[1].to, [half[0], -half[1], half[2]], 15.0), 0.5);
        assert_eq!(struck_by(&m, &path, mirror, false, 3.0), Vec::<usize>::new(), "{kind:?}: the mirror image");
    }
}

fn along(tip: Point3, axis: [f64; 3], up: f64) -> Point3 {
    Point3::new(tip.x + up * axis[0], tip.y + up * axis[1], tip.z + up * axis[2])
}

fn around(c: Point3, half: f64) -> FixtureBox {
    FixtureBox { min: Point3::new(c.x - half, c.y - half, c.z - half), max: Point3::new(c.x + half, c.y + half, c.z + half) }
}

/// The tool axis at share `s` of move `at`, by the joints that the post writes for `path`.
fn at_joints(m: &Machine, path: &Toolpath, at: usize, s: f64) -> [f64; 3] {
    let mut track = crate::machine::tilt_chain::JointTrack::new(m);
    let solved = |mv: &Move| track.step(mv).or_else(|| track.step_upright(mv)).expect("posed").expect("solved").joints;
    let j: Vec<[f64; 3]> = path.moves.iter().map(solved).collect();
    track.axis_at([0, 1].map(|k| j[at - 1][k] + (j[at][k] - j[at - 1][k]) * s))
}

/// Random turns against the exact cylinder of the shank, on each kind of chain: a small box inside the tool at a
/// random share of a move is struck (#9954).
#[test]
fn no_random_strike_on_the_way_of_the_joints_is_missed() {
    let chain = a_table_with(Some("b_head"));
    let turned = |lo, hi| crate::pole_swing::tests::with_travel(chain.clone(), "A", (lo, hi));
    let limited = crate::pole_swing::tests::with_travel(endless_b_table(), "B", (-360.0, 360.0));
    let machines = [
        ("endless B table", endless_b_table()),
        ("limited B table", limited),
        ("A outside", chain.clone()),
        ("A -120 to 30", turned(-120.0, 30.0)),
        ("A -30 to 120", turned(-30.0, 120.0)),
    ];
    let mut seed = 9954_u64;
    let mut random = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as f64 / f64::from(1_u32 << 31)
    };
    for (name, m) in &machines {
        for case in 0..160_usize {
            let mut pose = || match (random() * 6.0) as u32 {
                0 => [90.0, random() * 360.0 - 180.0],
                1 => [-90.0, random() * 360.0 - 180.0],
                2 => [random() * 60.0, 180.0],
                3 => [0.0, 0.0],
                _ => [random() * 170.0 - 85.0, random() * 360.0 - 180.0],
            };
            let poses = [pose(), pose(), pose()];
            let path = swing(KINDS[case % 2], &poses);
            let (at, s) = (1 + case / 2 % 2, random());
            let axis = at_joints(m, &path, at, s);
            // Beside the axis, inside the radius of 3 mm: the box has a half diagonal of 0.35 mm.
            let across = [axis[1], -axis[0]];
            let long = across[0].hypot(across[1]).max(1e-9);
            let (up, out) = (4.0 + 13.0 * random(), 5.0 * random() - 2.5);
            let c = along(path.moves[at].to, axis, up);
            let steel = around(Point3::new(c.x + out * across[0] / long, c.y + out * across[1] / long, c.z), 0.2);
            let hits = struck_by(m, &path, steel, false, 3.0);
            assert!(hits.contains(&at), "{name}, case {case}: {poses:?}, move {at} at {s}, {up} up, {out} out: {hits:?}");
        }
    }
}

/// Steel that stands still is not read in the frame of the part where the table turns: a half turn of the table
/// takes the tool past this clamp there, and on the machine the tool stays clear of it.
#[test]
fn a_clamp_that_stands_still_is_read_at_the_table_and_not_in_the_part() {
    let m = endless_b_table();
    let path = swing(MoveKind::Rapid, &[[20.0, 0.0], [20.0, 180.0]]);
    for up in [12.0, 15.0, 18.0] {
        let steel = on_the_tool(up, 20.0, -30.0);
        assert_eq!(struck_by(&m, &path, steel, false, 3.0), vec![1], "{up}: it rides the part");
        assert_eq!(struck_by(&m, &path, steel, true, 3.0), Vec::<usize>::new(), "{up}: it stands still");
    }
}

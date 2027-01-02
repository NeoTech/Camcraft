//! A pair of rotaries whose stated line leans out of level, for the two kinds of steel (#10211, the finding of
//! the two reviews of #9964): a head that is held at B 180 counts as not used only where it is right.
//! Provenance: the probes of those reviews; our own forward kinematics here, a rotation about each stated line.

use super::posted::said;
use super::*;
use crate::pole_swing::tests::with_travel;

#[path = "fixture_lean_line_random_tests.rs"]
mod random;

type V = [f64; 3];
const X: V = [1.0, 0.0, 0.0];
const Y: V = [0.0, 1.0, 0.0];
/// The line of the reviews: 2.3 deg out of level. And the same angle inside the level plane.
const LEANS: V = [0.0, 0.9992, 0.04];
const LEVEL: V = [0.04, 0.9992, 0.0];
const RIDES: bool = false;
const STANDS: bool = true;

/// `v` turned by `deg` about the line `k`.
fn turned(v: V, k: V, deg: f64) -> V {
    let n = k.iter().map(|c| c * c).sum::<f64>().sqrt();
    let k = k.map(|c| c / n);
    let (s, c) = deg.to_radians().sin_cos();
    let dot = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
    let cross = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
    [0, 1, 2].map(|i| v[i] * c + cross[i] * s + k[i] * dot * (1.0 - c))
}

/// The tool on the part at the joints A and B: an A table on X under a B head on `line`.
fn tool(line: V, [a, b]: [f64; 2]) -> V {
    turned(turned([0.0, 0.0, 1.0], line, b), X, a)
}

/// An A table on X under a B head on `line`, one way round, with the travel of its A.
fn head_on(line: V, travel: Option<(f64, f64)>) -> Machine {
    let mut m = a_table_b_head(Some(false));
    m.axes.iter_mut().filter(|r| r.rotary && r.name == "B").for_each(|r| r.axis = Some(line));
    match travel {
        Some(t) => with_travel(m, "A", t),
        None => m,
    }
}

/// A cube of `size` on the tool that the machine holds at `joints`, `up` mm from the tip, and `side` mm from its
/// middle on the side away from the pose that is read about Y.
fn jaw_at(line: V, joints: [f64; 2], (size, up, side): (f64, f64, f64)) -> FixtureBox {
    let (u, read) = (tool(line, joints), tool(Y, joints));
    let dot = (0..3).map(|k| u[k] * read[k]).sum::<f64>();
    let away = [0, 1, 2].map(|k| u[k] * dot - read[k]);
    let n = away.iter().map(|c| c * c).sum::<f64>().sqrt();
    let away = if n > 1e-9 { away.map(|c| c / n) } else { X };
    let tip = swing(MoveKind::Rapid, &[[0.0, 0.0]]).moves[0].to;
    let at = |d: f64| {
        let [x, y, z] = [0, 1, 2].map(|k| up * u[k] + side * away[k] + d);
        Point3::new(tip.x + x, tip.y + y, tip.z + z)
    };
    FixtureBox { min: at(-0.5 * size), max: at(0.5 * size) }
}

fn refused(said: Result<Vec<usize>, String>, steel: &str, what: &str) {
    let why = said.expect_err(what);
    assert!(why.starts_with(&format!("a fixture that {steel} is not judged: ")) && why.contains("rotary"), "{what}: {why}");
}

/// The jaw probe of thread 5103411813: the tool on its head at A0 B180, then the letters A60 B0, which the
/// machine reaches at A-120 B180. The struck jaw was clear at the first of the 15 places, for a feed and for a rapid.
#[test]
fn a_jaw_on_a_turn_with_the_head_held_at_b_180_is_refused_when_its_line_leans() {
    for (kind, place) in KINDS.into_iter().flat_map(|k| (0..15).map(move |i| (k, i))) {
        let path = swing(kind, &[[0.0, 180.0], [60.0, 0.0]]);
        let jaw = |line| jaw_at(line, [-8.0 * f64::from(place), 180.0], (1.0, 36.0, 2.4));
        refused(said(&head_on(LEANS, None), &path, jaw(LEANS), RIDES, true), "rides the part", "a line that leans");
        for line in [Y, LEVEL] {
            let hits = said(&head_on(line, None), &path, jaw(line), RIDES, true).expect("judged");
            assert!(hits.contains(&1), "{kind:?} {place} {line:?}: {hits:?}");
        }
    }
}

/// The case of thread 5103420811: no path states B180. The travel of A sends the tool from A-100 to A-60 to the
/// joints A80 B180 and A120 B180. The struck jaw was clear for the rapid.
#[test]
fn a_travel_that_sends_the_head_to_b_180_is_refused_when_its_line_leans() {
    let travel = Some((-30.0, 180.0));
    for kind in KINDS {
        let path = swing(kind, &[[-80.0, 180.0], [-60.0, 0.0]]);
        let jaw = |line| jaw_at(line, [120.0, 180.0], (0.5, 28.0, 3.0));
        refused(said(&head_on(LEANS, travel), &path, jaw(LEANS), RIDES, true), "rides the part", "a line that leans");
        for line in [Y, LEVEL] {
            let hits = said(&head_on(line, travel), &path, jaw(line), RIDES, true).expect("judged");
            assert!(hits.contains(&1), "{kind:?} {line:?}: {hits:?}");
        }
    }
}

/// The same machine holds a tilt and turns nothing: no move has a way of its own, and the pose of the letters
/// A-60 B0 is A120 B180. And the head alone, on a table that stays at zero: that was the pose of the letters for
/// each law, for the steel on the part and for the steel that stands still.
#[test]
fn a_held_tilt_and_a_tilt_of_the_head_alone_are_refused_when_the_line_leans() {
    for (what, travel, letters, joints) in [
        ("held at B180 by the travel", Some((-30.0, 180.0)), [[-60.0, 0.0], [-60.0, 0.0]], [120.0, 180.0]),
        ("held at B180, the table at zero", None, [[0.0, 180.0], [0.0, 180.0]], [0.0, 180.0]),
        ("the head goes to B60", None, [[0.0, 0.0], [0.0, 60.0]], [0.0, 60.0]),
        ("held at B60", None, [[0.0, 60.0], [0.0, 60.0]], [0.0, 60.0]),
    ] {
        for (kind, stands) in KINDS.into_iter().flat_map(|k| [(k, RIDES), (k, STANDS)]) {
            let path = swing(kind, &letters);
            let jaw = |line| jaw_at(line, joints, (1.0, 30.0, 2.0));
            let steel = if stands { "stands still" } else { "rides the part" };
            refused(said(&head_on(LEANS, travel), &path, jaw(LEANS), stands, true), steel, what);
            if joints[0] != 0.0 && stands {
                continue; // the table is off zero, and that law reads each line (#9778)
            }
            assert!(said(&head_on(Y, travel), &path, jaw(Y), stands, true).is_ok(), "{what} {kind:?}: the exact line");
            // Half a turn about a level line stands the tool on its head. At B60 it does not stand as read (#10231).
            let level = said(&head_on(LEVEL, travel), &path, jaw(LEVEL), stands, true);
            if joints[1] == 180.0 { assert!(level.is_ok(), "{what} {kind:?}: {level:?}") } else { refused(level, steel, what) }
        }
    }
}

/// #10231: the head alone goes from B0 to B-160 and back over a table that stays at zero, on a level line that is
/// 2.5 deg off Y. A box 0.2 mm in the tool, on the side to which the stated line moves it, was clear with no message.
#[test]
fn a_box_beside_a_head_alone_on_a_level_line_that_is_off_is_refused() {
    const OFF: V = [0.0432, 1.0, 0.0];
    for (kind, stands) in KINDS.into_iter().flat_map(|k| [(k, RIDES), (k, STANDS)]) {
        let path = swing(kind, &[[0.0, 0.0], [0.0, -160.0], [0.0, 0.0]]);
        let steel = if stands { "stands still" } else { "rides the part" };
        for b in [-60.0, -80.0, -90.0] {
            let jaw = |line| jaw_at(line, [0.0, b], (0.2, 14.0, 2.8));
            let why = said(&head_on(OFF, None), &path, jaw(OFF), stands, true);
            assert!(why.as_ref().is_err_and(|why| why.contains("B rotary is not along +Y")), "{kind:?} B{b}: {why:?}");
            refused(why, steel, "a level line that is off");
            // The exact line keeps its verdict: it is judged, and the tool on it strikes the box beside it.
            let hits = said(&head_on(Y, None), &path, jaw(Y), stands, true).expect("judged");
            assert!(hits.contains(&1), "{kind:?} B{b}: {hits:?}");
        }
    }
}

/// Two rotaries of one kind, two tables or two heads, with A outside. The lines and the travel of A and of B.
fn two_of(tables: bool, lines: [V; 2], travel: [(f64, f64); 2]) -> Machine {
    let mut m = a_table_b_head(Some(false));
    for r in m.axes.iter_mut().filter(|r| r.rotary) {
        let k = usize::from(r.name == "B");
        (r.axis, r.travel, r.turns_part) = (Some(lines[k]), Some(travel[k]), Some(tables));
        // The outer one of two tables is the carried one, and of two heads the one that carries.
        r.parent = (tables == (k == 0)).then(|| ["B", "A"][k].to_owned());
    }
    m
}

/// The probes P1A and P1B of the review of #10277. The travel sends a rotary through half a turn, and the post
/// writes that joint with no sign. About -Y or -X the tool then goes the other way round from the one that is read,
/// and a jaw on the real way was clear with no message, for the exact line and for one that leans by 2e-6.
#[test]
fn a_line_along_minus_x_or_minus_y_is_refused_where_the_joints_use_it() {
    const WHOLE: (f64, f64) = (-360.0, 360.0);
    for (tables, kind, z) in [false, true].into_iter().flat_map(|t| KINDS.into_iter().flat_map(move |k| [(t, k, 0.0), (t, k, 2e-6)])) {
        for (lines, travel, letters, joints, says) in [
            ([X, [0.0, -1.0, z]], [(-30.0, 180.0), WHOLE], [-60.0, 0.0], [120.0, 180.0], "B rotary"),
            ([[-1.0, 0.0, z], Y], [WHOLE, (-90.0, 90.0)], [0.0, 120.0], [180.0, 60.0], "A rotary"),
        ] {
            let path = swing(kind, &[[0.0, 0.0], letters]);
            // The tool halfway on the machine.
            let jaw = |[a, b]: [V; 2]| {
                let (tip, u) = (path.moves[0].to, turned(turned([0.0, 0.0, 1.0], b, 0.5 * joints[1]), a, 0.5 * joints[0]));
                let at = |d: f64| Point3::new(tip.x + 15.0 * u[0] + d, tip.y + 15.0 * u[1] + d, tip.z + 15.0 * u[2] + d);
                FixtureBox { min: at(-0.5), max: at(0.5) }
            };
            let what = format!("tables {tables} {kind:?} {lines:?}");
            let why = said(&two_of(tables, lines, travel), &path, jaw(lines), RIDES, true);
            assert!(why.as_ref().is_err_and(|why| why.contains(says)), "{what}: {why:?}");
            refused(why, "rides the part", &what);
            let hits = said(&two_of(tables, [X, Y], travel), &path, jaw([X, Y]), RIDES, true).expect("judged");
            assert!(hits.contains(&1), "{what}, the exact lines: {hits:?}");
        }
        // The rotary on the other line stays at zero: it is not used.
        let (far, path) = (on_the_tool(400.0, 0.0, 90.0), swing(kind, &[[0.0, 0.0], [60.0, 0.0]]));
        assert_eq!(said(&two_of(tables, [X, [0.0, -1.0, z]], [WHOLE; 2]), &path, far, RIDES, true), Ok(vec![]), "tables {tables} {kind:?}");
    }
    // A post that writes A alone gives the word its sign: an A along -X keeps its verdict.
    let (far, path) = (on_the_tool(400.0, 0.0, 90.0), swing(MoveKind::Feed, &[[0.0, 0.0], [60.0, 0.0]]));
    assert_eq!(said(&table_on([-1.0, 0.0, 0.0]), &path, far, RIDES, false), Ok(vec![]), "A alone");
}

/// An A table on `line` under a B head on Y.
fn table_on(line: V) -> Machine {
    let mut m = a_table_b_head(Some(false));
    m.axes.iter_mut().filter(|r| r.rotary && r.name == "A").for_each(|r| r.axis = Some(line));
    m
}

/// The probes P2 and P4 of the review of #10277. A table that is held at half a turn on a level line that is off
/// takes the part to a different place: the tip was 3.4 mm beside the one that is read, with no message. Only a head
/// has nothing on it but the tool.
#[test]
fn a_table_held_at_half_a_turn_on_a_level_line_that_is_off_is_refused() {
    const OFF: V = [0.9992, 0.04, 0.0];
    let path = swing(MoveKind::Feed, &[[0.0, 180.0], [0.0, 180.0]]);
    let (far, whole) = (on_the_tool(400.0, 0.0, 90.0), [(-360.0, 360.0); 2]);
    for (stands, steel) in [(RIDES, "rides the part"), (STANDS, "stands still")] {
        // The post writes A alone: A180 of the table.
        refused(said(&table_on(OFF), &path, far, stands, false), steel, "an A table");
        assert!(said(&table_on(X), &path, far, stands, false).is_ok(), "{steel}: the exact line");
        // B180 of two tables, and of two heads.
        refused(said(&two_of(true, [X, LEVEL], whole), &path, far, stands, true), steel, "two tables");
        assert!(said(&two_of(true, [X, Y], whole), &path, far, stands, true).is_ok(), "{steel}: the exact lines of two tables");
        assert!(said(&two_of(false, [X, LEVEL], whole), &path, far, stands, true).is_ok(), "{steel}: a head");
    }
}

/// A line that is nearer to Y than the older limit of an exact one, and off by more than the step of the program at
/// B90 (probe P3 of the review of #10277).
#[test]
fn a_line_that_counts_as_exact_is_off_by_less_than_the_step_of_the_program() {
    let path = swing(MoveKind::Feed, &[[0.0, 90.0], [0.0, 90.0]]);
    let on = |x: f64| said(&head_on([x, 1.0, 0.0], None), &path, on_the_tool(400.0, 90.0, 0.0), RIDES, true);
    assert!(on(4.4e-5).is_err_and(|why| why.contains("not along +Y")));
    assert_eq!(on(1e-6), Ok(vec![]));
}

/// A line that leans and that the job does not use holds nothing: the head stays at zero, or the post writes A
/// alone and the head never turns.
#[test]
fn a_line_that_leans_and_is_not_used_holds_nothing() {
    let m = head_on(LEANS, None);
    let far = on_the_tool(400.0, 0.0, 90.0);
    for (kind, stands) in KINDS.into_iter().flat_map(|k| [(k, RIDES), (k, STANDS)]) {
        for poses in [[[0.0, 0.0], [60.0, 0.0]], [[60.0, 0.0], [60.0, 0.0]], [[0.0, 0.0], [0.0, 0.0]]] {
            if stands && poses[1] != [0.0, 0.0] {
                continue; // the table turns, and that law reads each line (#9778)
            }
            assert_eq!(said(&m, &swing(kind, &poses), far, stands, true), Ok(vec![]), "{kind:?} {poses:?}");
        }
        if !stands {
            assert_eq!(said(&m, &swing(kind, &[[0.0, 180.0], [60.0, 0.0]]), far, RIDES, false), Ok(vec![]), "{kind:?}: A alone");
        }
    }
}

/// The rule itself, at the angles that a list would name and beside them.
#[test]
fn a_rotary_is_not_used_only_where_the_tool_stands_as_it_is_read() {
    use crate::fixture_lean_line::stands;
    let on = |line: V| {
        let mut b = head_on(Y, None).axes.into_iter().find(|r| r.rotary && r.name == "B").expect("the B");
        b.axis = Some(line);
        b
    };
    let held = |line, inner, at: f64| stands(&on(line), Y, inner, (at, at));
    for turns in [0.0, 360.0, -360.0, 720.0] {
        assert!(held(LEANS, true, turns) && held(LEANS, false, turns) && held(LEVEL, false, turns), "{turns}: whole turns");
    }
    for half in [180.0, -180.0, 540.0] {
        assert!(held(LEVEL, true, half), "{half}: half a turn about a level line stands the tool on its head");
        assert!(!held(LEANS, true, half) && !held(LEVEL, false, half), "{half}: the line leans, or it carries a tilted tool");
    }
    for at in [5.0, 60.0, 90.0, 179.0, 181.0, 355.0, f64::NAN] {
        assert!(!held(LEANS, true, at) && !held(LEVEL, true, at), "{at}");
    }
    assert!([1.0, 90.0, 180.0].iter().all(|at| held(Y, true, *at)), "the exact line");
    assert!(!stands(&on(LEVEL), Y, true, (0.0, 360.0)) && !stands(&on(LEVEL), Y, true, (0.0, 180.0)), "a turn between two such places");
    // A line that leans by 5e-6 rad is 1e-5 rad off at half a turn: under the step of the program.
    assert!(held([0.0, 1.0, 5e-6], true, 180.0) && !held([0.0, 1.0, 5e-5], true, 180.0));
}

/// The clearance report has the text of the gate, for the steel that rides and for the steel that stands still.
#[test]
fn the_clearance_report_does_not_pass_steel_beside_a_head_that_leans() {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(&head_on(LEANS, None)));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [0.0, 60.0]]);
    for (stands, steel) in [(RIDES, "rides the part"), (STANDS, "stands still")] {
        let why = crate::fixture_clearance::steel_not_read(&world, &op, &path, "OP", stands).expect("not read");
        assert!(why.starts_with(&format!("OP: a fixture that {steel} is not judged")), "{why}");
    }
}

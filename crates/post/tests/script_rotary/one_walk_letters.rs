//! THE one walk, pinned at the record (#5013): the same multi-
//! operation program the sim-side pin walks
//! (`sim::tests::the_one_walk_feeds_every_consumer`), posted through
//! `post::dump` - the record's commanded A/B letters are the walk's
//! resolved letters, move for move, on a machine whose strokes state
//! A -170..170, B -180..180; the return to upright commands the
//! in-stroke branch home, never the [180, 180] swing; the second
//! operation's first lean reads canonical (the fresh walk); and the
//! machine check judges the SAME walk: it passes the record but for
//! the feed back to upright, whose in-stroke branch home is a turn
//! back inside the cut (refused by name, as the record refuses it).
//! Two more probes on a narrow-stroke machine: a lean that fits only
//! on its canonical branch commands the canonical pair (never the
//! unchecked A100 the round-2 review saw), and a lean no branch fits
//! is refused by name. The narrow-B-stroke probe of the same check is
//! in `one_walk_narrow_b`.
//!
//! Provenance: RS-274 modal rotary words; the branch law is
//! `cl::pose`'s own. Gate map: covers post::dump (the walk), the
//! machine check (`pose_problems` on the resolved letters) and
//! `cl::pose::letters`.

use camcraft_post::cl::{Move, MoveKind, RotaryTravel, Toolpath, angles_to_axis};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::tilt_chain::of_machine;
use camcraft_post::machine::{MachineCheck, parse_mch};
use camcraft_post::post::{self, Dump, cnc, engine};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 { x, y, z }
}

pub(super) fn axis(a: f64, b: f64) -> [f64; 3] {
    angles_to_axis([a, b, 0.0]).expect("the letters state a direction")
}

pub(super) fn feed(from: [f64; 3], to: [f64; 3], axis: Option<[f64; 3]>) -> Move {
    let m = Move::new(
        MoveKind::Feed,
        p(from[0], from[1], from[2]),
        p(to[0], to[1], to[2]),
        Some(600.0),
    );
    match axis {
        Some(a) => m.with_axis(a),
        None => m,
    }
}

fn rapid(from: [f64; 3], to: [f64; 3], axis: Option<[f64; 3]>) -> Move {
    let m = Move::new(
        MoveKind::Rapid,
        p(from[0], from[1], from[2]),
        p(to[0], to[1], to[2]),
        None,
    );
    match axis {
        Some(a) => m.with_axis(a),
        None => m,
    }
}

/// The sim-side pin's program, byte for byte.
fn program() -> (Toolpath, Toolpath) {
    let up = [0.0, 0.0, 1.0];
    let op1 = Toolpath::new(vec![
        feed([0.0, 0.0, 20.0], [0.0, 0.0, 22.0], Some(axis(80.0, -10.0))),
        rapid([0.0, 0.0, 22.0], [0.0, 0.0, 24.0], Some(up)),
        feed([0.0, 0.0, 24.0], [0.0, 0.0, 26.0], Some(axis(85.0, -175.0))),
        feed([0.0, 0.0, 26.0], [0.0, 0.0, 28.0], Some(axis(60.0, -120.0))),
        feed([0.0, 0.0, 28.0], [0.0, 0.0, 30.0], Some(axis(60.0, -60.0))),
        feed([0.0, 0.0, 30.0], [0.0, 0.0, 32.0], Some(up)),
        feed([0.0, 0.0, 32.0], [0.0, 0.0, 34.0], Some(axis(30.0, -170.0))),
    ]);
    let op2 = Toolpath::new(vec![
        feed([0.0, 0.0, 45.0], [0.0, 0.0, 47.0], Some(axis(30.0, -170.0))),
        feed([0.0, 0.0, 47.0], [0.0, 0.0, 49.0], Some(axis(30.0, -150.0))),
    ]);
    (op1, op2)
}

/// A tilting machine JSON with stated strokes per letter, in the
/// parts-tree shape the post's own reader parses. The nest is stated
/// by structure (#4417): B hangs off A (a table chain, #804 - B is the
/// rotary nearest the work), so `tilt_nest` is Letters - the chain's
/// joint angles ARE the letters, and the check judges the words the
/// record commands, move for move.
pub(super) fn head(a: (f64, f64), b: (f64, f64)) -> serde_json::Value {
    serde_json::json!({
        "general": { "model": "ONE WALK TILTHEAD" },
        "kinematics": { "default": { "parts": [
            { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "travel": { "min": a.0, "max": a.1 },
              "parts": [
                { "id": "b", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0], "travel": { "min": b.0, "max": b.1 } }
              ] }
        ] } }
    })
}

pub(super) fn dump_of(path: &Toolpath, name: &str, travel: RotaryTravel) -> Vec<post::cnc::Record> {
    let d = Dump {
        op_name: name,
        tool_number: 1,
        tool_name: "BN-0600",
        tool_diameter: 6.0,
        rpm: 8000.0,
        clearance_z: 20.0,
        retract_z: 10.0,
        top_z: 0.0,
        wcs: 1,
        origin: [0.0; 3],
        stock: [-20.0, 20.0, -20.0, 20.0],
        stock_top_z: 0.0,
        rotary_travel: travel,
        ..Default::default()
    };
    post::dump(path, &d)
}

/// The commanded A/B letters of the record's moves.
pub(super) fn letters_of(records: &[post::cnc::Record]) -> Vec<[f64; 3]> {
    records
        .iter()
        .filter_map(|r| match r {
            post::cnc::Record::Move(m) => m.abc.map(|a| [a[0], a[1], a[2]]),
            _ => None,
        })
        .collect()
}

pub(super) fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
}

#[test]
fn the_one_walk_posts_the_same_letters() {
    let travel = RotaryTravel {
        a: Some((-170.0, 170.0)),
        b: Some((-180.0, 180.0)),
    };
    let (op1, op2) = program();
    let want = [
        vec![
            [80.0, -10.0, 0.0],
            [0.0; 3],
            [95.0, 5.0, 0.0],
            [120.0, 60.0, 0.0],
            [120.0, 120.0, 0.0],
            [0.0; 3],
            [150.0, 10.0, 0.0],
        ],
        vec![[30.0, -170.0, 0.0], [30.0, -150.0, 0.0]],
    ];
    // The record: two sections, one stream, one walk per section.
    let mut records = dump_of(&op1, "Op1", travel);
    records.extend(dump_of(&op2, "Op2", travel));
    let read = letters_of(&records);
    assert_eq!(read.len(), 9, "one lettered record per move: {read:?}");
    for (k, w) in want.iter().flatten().enumerate() {
        assert!(
            close(read[k], *w),
            "the record's letters {k}: {:?} != {:?}",
            read[k],
            w
        );
    }
    // The check reads the SAME walk: it passes each move but move 5, the
    // FEED back to upright, whose in-stroke branch home lies farther than
    // its near branch A180 B180 - the far branch inside the cut, refused by
    // name in the record's own words (the review of e96edce6e).
    let m =
        parse_mch(&head((-170.0, 170.0), (-180.0, 180.0)).to_string()).expect("the machine parses");
    let mut check = MachineCheck::default();
    check.check_path(&m, None, &op1, [0.0; 3], [false; 3], true);
    check.check_path(&m, None, &op2, [0.0; 3], [false; 3], true);
    let refusal = "move 5 takes the far branch inside a cut, A120.000 B120.000 to A0.000 B0.000: \
                   its near branch A180.000 B180.000 is outside the stated rotary travel - refused";
    assert_eq!(check.problems, vec![format!("program: {refusal}")], "the check judged the same walk");
    let warned: Vec<&str> = records
        .iter()
        .filter_map(|r| match r {
            post::cnc::Record::Warn { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(warned, vec![refusal], "the record refuses the same move");
}

#[test]
fn a_lean_that_fits_only_canonical_commands_canonical() {
    // The round-2 probe on a narrow machine: an upright rapid, then a
    // lean whose canonical pair (A80, B170) is in stroke and whose
    // flipped branch (A100, B-10) is the nearer turn from home but
    // outside an A stroke of -90..90. The record commands the
    // canonical pair - the unchecked A100 of the round-2 review never
    // posts - and the check passes it.
    let travel = RotaryTravel {
        a: Some((-90.0, 90.0)),
        b: Some((-180.0, 180.0)),
    };
    let t = Toolpath::new(vec![
        rapid([0.0, 0.0, 50.0], [0.0, 0.0, 20.0], Some([0.0, 0.0, 1.0])),
        feed([0.0, 0.0, 20.0], [10.0, 0.0, 20.0], Some(axis(80.0, 170.0))),
    ]);
    let records = dump_of(&t, "F1", travel);
    let read = letters_of(&records);
    assert_eq!(read.len(), 2, "{read:?}");
    assert_eq!(read[0], [0.0; 3], "the #3300 opening zeros");
    assert!(
        close(read[1], [80.0, 170.0, 0.0]),
        "the canonical pair, never the out-of-stroke A100: {:?}",
        read[1]
    );
    let m =
        parse_mch(&head((-90.0, 90.0), (-180.0, 180.0)).to_string()).expect("the machine parses");
    let mut check = MachineCheck::default();
    check.check_path(&m, None, &t, [0.0; 3], [false; 3], true);
    assert!(
        check.problems.is_empty(),
        "the check passes the in-stroke branch: {:?}",
        check.problems
    );
}

#[test]
fn a_lean_no_branch_fits_is_refused_by_name() {
    // Both branches of the lean sit outside the strokes: the walk
    // stands on its nearest branch and the check refuses the move by
    // name - never a silent pass.
    let travel = RotaryTravel {
        a: Some((-90.0, 90.0)),
        b: Some((-90.0, 90.0)),
    };
    let t = Toolpath::new(vec![feed(
        [0.0, 0.0, 20.0],
        [0.0, 0.0, 22.0],
        Some(axis(0.0, 180.0)),
    )]);
    let records = dump_of(&t, "NoFit", travel);
    let read = letters_of(&records);
    assert_eq!(read.len(), 1, "{read:?}");
    assert!(
        close(read[0], [0.0, 180.0, 0.0]),
        "the first stated pose keeps canonical (the walk's pinned guard): {:?}",
        read[0]
    );
    let m = parse_mch(&head((-90.0, 90.0), (-90.0, 90.0)).to_string()).expect("the machine parses");
    let mut check = MachineCheck::default();
    check.check_path(&m, None, &t, [0.0; 3], [false; 3], true);
    assert!(
        check
            .problems
            .iter()
            .any(|s| s.contains("move 0") && s.contains("B") && s.contains("the travel is")),
        "refused by name: {:?}",
        check.problems
    );
}

#[test]
fn the_posted_joints_are_the_judged_joints_after_a_branch_change() {
    // #5013 x #4417: on an A-and-B chain whose outer rotary is A
    // (B hangs off A with a head below - #804's head chain), the
    // machine's A/B words are the JOINTS the prelude's chainAngles
    // solves from the record's letters, not the letters. The merged
    // check must judge the same solve: the walk's letters step the
    // JointTrack, so the travel gate names the joint word and never a
    // canonical re-derivation of the axis.
    let aouter = |b: (f64, f64)| {
        serde_json::json!({
            "general": { "model": "A OUTER CHAIN" },
            "kinematics": { "default": { "parts": [
                { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0],
                  "travel": { "min": -180.0, "max": 180.0 },
                  "parts": [
                    { "id": "b", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0],
                      "travel": { "min": b.0, "max": b.1 },
                      "parts": [ { "id": "sp", "type": "head" } ] }
                  ] }
            ] } }
        })
    };
    let lat = |v: f64| (v * 1000.0).round() / 1000.0;
    // The branch-change probe: an upright rapid, a lean at the
    // canonical A80 B170, then a lean whose canonical pair A85 B-175
    // resolves to the near branch A95 B5 (the letters the machine
    // holds, not the canonical pair).
    let t = Toolpath::new(vec![
        rapid([0.0, 0.0, 50.0], [0.0, 0.0, 20.0], Some([0.0, 0.0, 1.0])),
        feed([0.0, 0.0, 20.0], [10.0, 0.0, 20.0], Some(axis(80.0, 170.0))),
        feed(
            [0.0, 0.0, 20.0],
            [12.0, 0.0, 20.0],
            Some(axis(85.0, -175.0)),
        ),
    ]);
    let m = parse_mch(&aouter((-2.5, 2.0)).to_string()).expect("the roomy machine parses");
    let records = dump_of(&t, "Joint", m.rotary_travel());
    let read = letters_of(&records);
    assert_eq!(read.len(), 3, "{read:?}");
    assert!(
        close(read[1], [80.0, 170.0, 0.0]) || close(read[1], [100.0, -10.0, 0.0]),
        "the first lean commands a branch of its canonical pair: {:?}",
        read[1]
    );
    // The posted joints: what chainAngles solves from the record's
    // letters, with the held state it keeps (#4417's own law).
    let chain = of_machine(&m);
    let s1 = chain
        .solve(read[1], None, true)
        .expect("the first lean solves");
    let s2 = chain
        .solve(read[2], s1.held, true)
        .expect("the second lean solves");
    assert!(
        !close(s2.joints, read[2]),
        "on an AOuter nest the joints differ from the letters: {:?} vs {:?}",
        s2.joints,
        read[2]
    );
    // The roomy machine: the check passes the record - it judged the
    // joints of the RESOLVED letters, which sit in the strokes.
    let mut check = MachineCheck::default();
    check.check_path(&m, None, &t, [0.0; 3], [false; 3], true);
    assert!(
        check.problems.is_empty(),
        "the check judged the same solve: {:?}",
        check.problems
    );
    // And the NC carries the joint words, never the letter words.
    let cps = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/posts/fanuc.cps"
    ))
    .expect("fanuc.cps");
    let out = engine::run(&cps, &aouter((-2.5, 2.0)), &cnc::serialize(&records))
        .expect("the roomy machine posts");
    let want = format!("B{}", lat(s2.joints[1]));
    let got: Vec<String> = out
        .program
        .lines()
        .filter_map(|l| {
            l.split_whitespace()
                .find(|w| w.starts_with('B'))
                .map(str::to_owned)
        })
        .collect();
    assert!(
        got.contains(&want),
        "the NC carries the joint word {want}: {got:?}
program:
{}",
        out.program
    );
    assert!(
        got.iter().all(|w| {
            let Ok(v) = w[1..].parse::<f64>() else {
                return true;
            }; // "BN-0600" and kin
            let v = lat(v);
            v == 0.0 || v == lat(s1.joints[1]) || v == lat(s2.joints[1])
        }),
        "no letter word rides out: {got:?}"
    );
    // The narrow machine: the second lean's joints leave the stroke.
    // (The band keeps 0 and the first lean's joints - a stroke that
    // shut out the rest state could not home at all.) The check
    // refuses them BY THE JOINT WORD - never the letters
    // (5.000 / 170.000 / -175.000), which a canonical re-derivation or
    // a letter-judging gate would name.
    let narrow = parse_mch(&aouter((-0.2, 2.0)).to_string()).expect("the narrow machine parses");
    let mut check = MachineCheck::default();
    check.check_path(&narrow, None, &t, [0.0; 3], [false; 3], true);
    let word = format!("{:.3}", lat(s2.joints[1]));
    assert!(
        check
            .problems
            .iter()
            .any(|s| s.contains(&word) && s.contains("the travel is")),
        "the gate names the joint word {word}: {:?}",
        check.problems
    );
    assert!(
        !check
            .problems
            .iter()
            .any(|s| s.contains("170.000") || s.contains("-175.000") || s.contains("5.000")),
        "no letter word is judged: {:?}",
        check.problems
    );
    let err = engine::run(&cps, &aouter((-0.2, 2.0)), &cnc::serialize(&records))
        .expect_err("the prelude refuses the same joints");
    assert!(
        format!("{err}").contains(&word),
        "the prelude names the same joint word: {err}"
    );
}

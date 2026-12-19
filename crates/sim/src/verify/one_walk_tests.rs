//! THE one walk, pinned across every sim-side consumer (#5013): one
//! multi-operation program - a stated rapid between two leans, a
//! return to upright, a second operation after a tilted first - walked
//! by the replay (`sim::script`), the sweep law (`held_letters`),
//! `midpose::letter_poses` (and through it every interval reader) and
//! the stock chords (`rotary_chords_law`). All four read the same
//! `cl::pose::letters` under the same stated strokes, so all four
//! carry the same letters; the post record's twin lives at the post
//! crate's `script_rotary` suite (`the_one_walk_posts_the_same_letters`).
//! Provenance: our own tests over our own replay, sweep and verify consumers of `cl::pose`.

use crate::cl::{Move, MoveKind, RotaryTravel, Toolpath, angles_to_axis};
use crate::geometry::Point3;
use crate::stock_sim::{ChordLaw, rotary_chords_law};
use crate::verify::midpose::letter_poses;
use crate::verify::rotary::RotaryAxis;
use crate::verify::sweep::held_letters;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn axis(a: f64, b: f64) -> [f64; 3] {
    angles_to_axis([a, b, 0.0]).expect("the letters state a direction")
}

fn feed(from: [f64; 3], to: [f64; 3], axis: Option<[f64; 3]>) -> Move {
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

/// The reviewer's pin program. The machine's strokes state
/// A -170..170, B -180..180: the leans keep their nearest branches,
/// the return to upright takes the in-stroke branch home (never the
/// [180, 180] swing - A180 is out of stroke), and the second
/// operation's first lean reads canonical (the fresh walk), which the
/// threaded walk's branch [80, 80] would not.
fn program() -> (Toolpath, Toolpath) {
    let up = [0.0, 0.0, 1.0];
    let op1 = Toolpath::new(vec![
        feed([0.0, 0.0, 20.0], [0.0, 0.0, 22.0], Some(axis(80.0, -10.0))),
        // The stated rapid between the two leans: a retract that
        // commands the return-to-upright zeros (#3300).
        rapid([0.0, 0.0, 22.0], [0.0, 0.0, 24.0], Some(up)),
        feed([0.0, 0.0, 24.0], [0.0, 0.0, 26.0], Some(axis(85.0, -175.0))),
        feed([0.0, 0.0, 26.0], [0.0, 0.0, 28.0], Some(axis(60.0, -120.0))),
        feed([0.0, 0.0, 28.0], [0.0, 0.0, 30.0], Some(axis(60.0, -60.0))),
        // The return to upright.
        feed([0.0, 0.0, 30.0], [0.0, 0.0, 32.0], Some(up)),
        // ...and one more lean, so the op ends tilted.
        feed([0.0, 0.0, 32.0], [0.0, 0.0, 34.0], Some(axis(30.0, -170.0))),
    ]);
    let op2 = Toolpath::new(vec![
        feed([0.0, 0.0, 45.0], [0.0, 0.0, 47.0], Some(axis(30.0, -170.0))),
        feed([0.0, 0.0, 47.0], [0.0, 0.0, 49.0], Some(axis(30.0, -150.0))),
    ]);
    (op1, op2)
}

/// The letters each op's walk commands: the record's words, the
/// replay's seg targets, the laws' lerp ends.
fn expected() -> Vec<Vec<[f64; 3]>> {
    vec![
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
    ]
}

fn travel() -> RotaryTravel {
    RotaryTravel {
        a: Some((-170.0, 170.0)),
        b: Some((-180.0, 180.0)),
    }
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
}

#[test]
fn the_one_walk_feeds_every_consumer() {
    let travel = travel();
    let (op1, op2) = program();
    let want = expected();
    // 1. The replay: one script over both operations, the machine's
    // strokes riding the Traverse. The connector between the ops
    // carries the section's upright return; every seg ends on the
    // walk's letters, the stated rapid's turn included.
    let tr = crate::sim::Traverse {
        rotary_travel: travel,
        ..crate::sim::Traverse::default()
    };
    let sc = crate::sim::script([("Op1", &op1), ("Op2", &op2)], &tr);
    let mut segs = sc.segs.iter().map(|s| s.abc.1);
    // Op1's seven move segs, then the connector, then Op2's two.
    for (k, w) in want[0].iter().enumerate() {
        let read = segs.next().expect("a seg per move");
        assert!(
            close(read, *w),
            "the replay's op1 seg {k}: {read:?} != {w:?}"
        );
    }
    // The connector seg between the ops: the section's upright return,
    // from the tilt the first op ended on to home.
    let connector = segs.next().expect("the connector");
    assert!(
        close(connector, [0.0; 3]),
        "the connector returned home: {connector:?}"
    );
    assert!(
        close(sc.segs[7].abc.0, [150.0, 10.0, 0.0]),
        "the connector turned FROM the tilt"
    );
    for (k, w) in want[1].iter().enumerate() {
        let read = segs.next().expect("a seg per move");
        assert!(
            close(read, *w),
            "the replay's op2 seg {k}: {read:?} != {w:?}"
        );
    }
    assert_eq!(segs.count(), 0, "every seg read");
    // 2. The sweep law, per path: the same ends.
    for (k, t) in [&op1, &op2].into_iter().enumerate() {
        let hl = held_letters(t, &travel);
        for (i, w) in want[k].iter().enumerate() {
            assert!(
                close(hl[i].1, *w),
                "the sweep's op {} move {}: {:?} != {:?}",
                k + 1,
                i,
                hl[i].1,
                w
            );
        }
    }
    // 3. The midpose letters (every interval reader's source), per
    // path: the same ends; the first move starts on its own pose.
    for (k, t) in [&op1, &op2].into_iter().enumerate() {
        let lp = letter_poses(t, &travel);
        for (i, w) in want[k].iter().enumerate() {
            assert!(
                close(lp[i].1, *w),
                "midpose's op {} move {}: {:?} != {:?}",
                k + 1,
                i,
                lp[i].1,
                w
            );
        }
        assert!(
            close(lp[0].0, lp[0].1),
            "the first move starts on its own pose"
        );
    }
    // 4. The stock chords: the subdivision of each op's turns follows
    // the walk's letter travel - the return-to-upright turn runs the
    // walk's 240 letter-degrees (120, 120 -> home), never the
    // canonical pair's 120, so the chord count says which walk ran.
    // The tips ride the Z axis line, so the reach is just r + shank.
    let ax = RotaryAxis {
        origin: p(0.0, 0.0, 0.0),
        dir: [0.0, 0.0, 1.0],
    };
    let (r, shank, pose_tol) = (3.0f64, 4.0f64, 0.01f64);
    let alpha = (1.0 - pose_tol / (r + shank)).clamp(-1.0, 1.0).acos();
    let subs = |dth_deg: f64| ((dth_deg.to_radians()) / (2.0 * alpha)).ceil().max(1.0) as usize;
    // The turns the walk commands, in degrees: op1's five (home ->
    // [95, 5]; [95, 5] -> [120, 60]; [120, 60] -> [120, 120]; the
    // return home; home -> [100, 100]) and op2's one (the fresh
    // canonical pair, 20 degrees apart).
    let want_chords: [(usize, usize, usize); 2] = [
        (
            0usize,
            5usize,
            subs(100.0) + subs(80.0) + subs(60.0) + subs(240.0) + subs(160.0),
        ),
        (1, 1, subs(20.0)),
    ];
    for (k, t) in [&op1, &op2].into_iter().enumerate() {
        let law = ChordLaw {
            r,
            shank,
            pose_tol,
            ball: true,
            flute_tol: None,
            reach: None,
            travel,
        };
        let (_, stats) = rotary_chords_law(&t.moves, &ax, &law).expect("the chords run");
        let (turns, sub) = want_chords
            .iter()
            .find(|(o, _, _)| *o == k)
            .map(|(_, t, s)| (*t, *s))
            .expect("the op's own turns");
        assert_eq!(
            stats.turning_moves,
            turns,
            "op {}: the turns the walk commands",
            k + 1
        );
        assert_eq!(
            stats.sub_chords,
            sub,
            "op {}: the chords divide the WALK's letter travel",
            k + 1
        );
    }
}

#[test]
fn the_steel_laws_sweep_the_walks_own_branch() {
    // The round-4 supplemental's S2 class: the fixture steel laws
    // (`posed_steel::sweep`, and through `letter_poses` the mesh law's
    // own poses) must read the machine's strokes, or they sweep a
    // branch the record does not command - a fixture collision in the
    // real swing passes without a warning. On an A -90..90 machine
    // after the stated upright rapid, the lean at canonical A80 B170
    // keeps the IN-STROKE branch [80, 170]; the stroke-less walk takes
    // the nearer [100, -10]. A box standing in the [80, 170] swing's
    // stack path and clear of the [100, -10] swing's convicts only
    // the walk that read the strokes.
    let up = [0.0, 0.0, 1.0];
    let t = Toolpath::new(vec![
        rapid([0.0, 0.0, 50.0], [0.0, 0.0, 20.0], Some(up)),
        feed([0.0, 0.0, 20.0], [10.0, 0.0, 20.0], Some(axis(80.0, 170.0))),
    ]);
    let travel = RotaryTravel { a: Some((-90.0, 90.0)), b: Some((-180.0, 180.0)) };
    // The laws' pose reads are the pose walk's own pairs.
    let mp = super::mesh_steel::move_poses(&t, travel);
    let mp_bare = super::mesh_steel::move_poses(&t, RotaryTravel::unstated());
    assert!(close(mp[1].lb, [80.0, 170.0, 0.0]), "the mesh law reads the in-stroke branch: {:?}", mp[1].lb);
    assert!(close(mp_bare[1].lb, [100.0, -10.0, 0.0]), "the stroke-less read takes the nearer branch: {:?}", mp_bare[1].lb);
    // The posed sweep: the box the in-stroke swing's shank sweeps
    // (the branch leans toward +X), clear of the nearer branch's
    // (whose axis stays near the Y/Z plane - its x never reaches the
    // box).
    let box_on_the_x_swing = [crate::fixture::FixtureBox {
        min: p(15.0, -20.0, 20.0),
        max: p(25.0, -10.0, 24.0),
    }];
    let tool = crate::tools::ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 10.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 15.0,
        holder_len: 30.0,
    };
    let holder = camcraft_tools::holder_profile::HolderStack::cylinder(&tool);
    let v = super::posed_steel::sweep(&t, &tool, &holder, &box_on_the_x_swing, None, 0.01, false, None, travel);
    assert!(
        matches!(v[1], super::posed_steel::Verdict::Hit(_)),
        "the in-stroke swing sweeps the box: {:?}",
        v[1]
    );
    let bare = super::posed_steel::sweep(&t, &tool, &holder, &box_on_the_x_swing, None, 0.01, false, None, RotaryTravel::unstated());
    assert!(
        matches!(bare[1], super::posed_steel::Verdict::Clear),
        "the nearer branch's swing does not: {:?}",
        bare[1]
    );
}

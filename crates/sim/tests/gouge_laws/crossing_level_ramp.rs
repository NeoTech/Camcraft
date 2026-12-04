//! #4698: a level Feed chord crossing a ramp strictly between the
//! ramp's start and end depths is a crossing; a graze at the ramp's
//! start or end depth stays exempt. Both the all-pairs reference and
//! the grid-bucketed broad phase must agree.
//!
//! Gate map (#4698): covers camcraft_sim::verify (crossing).
//!
//! Provenance: the orientation predicate (O'Rourke, "Computational
//! Geometry in C") and uniform-grid broad phase (Franklin 1989) cited
//! in `crossing`; our own fixtures.

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::Point3;
use camcraft_sim::tools::ToolGeom;
use camcraft_sim::verify::{
    Mode, VerifyContext, Warning, crossed_pairs, crossed_pairs_all, verify,
};

fn mv(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move::new(
        MoveKind::Feed,
        Point3::new(a.0, a.1, a.2),
        Point3::new(b.0, b.1, b.2),
        Some(500.0),
    )
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath {
        moves,
        ..Toolpath::default()
    }
}

fn check_both(t: &Toolpath, want: &[[usize; 2]]) {
    assert_eq!(crossed_pairs_all(t, 0.05), want, "crossed_pairs_all");
    assert_eq!(crossed_pairs(t, 0.05), want, "crossed_pairs");
}

#[test]
fn audit_f2_level_ramp_crossing() {
    // Exact #4698 repro: level feed at z = 5 crosses ramp 10 -> 0.
    let p = path(vec![
        mv((0.0, 0.0, 5.0), (20.0, 20.0, 5.0)),
        mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
    ]);
    check_both(&p, &[[0, 1]]);
}

#[test]
fn level_chord_crossing_ramp_interior_warns_in_both_orders_and_directions() {
    let cases = [
        // Level first, descending ramp second.
        (
            mv((0.0, 0.0, 5.0), (20.0, 20.0, 5.0)),
            mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
        ),
        // Descending ramp first, level second.
        (
            mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
            mv((0.0, 0.0, 5.0), (20.0, 20.0, 5.0)),
        ),
        // Level first, ascending ramp second.
        (
            mv((0.0, 0.0, 2.5), (20.0, 20.0, 2.5)),
            mv((0.0, 20.0, 0.0), (20.0, 0.0, 10.0)),
        ),
        // Ascending ramp first, level second (negative Z).
        (
            mv((0.0, 20.0, -8.0), (20.0, 0.0, -2.0)),
            mv((0.0, 0.0, -5.0), (20.0, 20.0, -5.0)),
        ),
    ];
    for (m0, m1) in cases {
        let t = path(vec![m0, m1]);
        check_both(&t, &[[0, 1]]);
    }

    // Verify() also reports Warning::Crossing when Mode::Area is active.
    let region = Region::new(vec![
        Loop::new(vec![
            Point2::new(-50.0, -50.0),
            Point2::new(70.0, -50.0),
            Point2::new(70.0, 70.0),
            Point2::new(-50.0, 70.0),
        ])
        .expect("loop"),
    ])
    .expect("region");
    let tool = ToolGeom {
        radius: 2.0,
        flute_len: 30.0,
        shank_radius: 2.0,
        shank_len: 20.0,
        holder_radius: 5.0,
        holder_len: 20.0,
        nose_radius: 0.0,
    };
    let cx = VerifyContext {
        region: &region,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: 0.0,
        clearance_z: 10.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    let warns = verify(
        &path(vec![
            mv((0.0, 0.0, -5.0), (20.0, 20.0, -5.0)),
            mv((0.0, 20.0, 0.0), (20.0, 0.0, -10.0)),
        ]),
        &cx,
    );
    assert!(
        warns.contains(&Warning::Crossing { moves: [0, 1] }),
        "expected Crossing warning: {warns:?}"
    );
}

#[test]
fn level_chord_grazing_ramp_start_or_end_depth_is_exempt() {
    let grazes = [
        // Graze at descending ramp start depth (10.0).
        (
            mv((0.0, 0.0, 10.0), (20.0, 20.0, 10.0)),
            mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
        ),
        // Graze at descending ramp end depth (0.0).
        (
            mv((0.0, 0.0, 0.0), (20.0, 20.0, 0.0)),
            mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
        ),
        // Ramp first, level second at start depth.
        (
            mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
            mv((0.0, 0.0, 10.0), (20.0, 20.0, 10.0)),
        ),
        // Ramp first, level second at end depth.
        (
            mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
            mv((0.0, 0.0, 0.0), (20.0, 20.0, 0.0)),
        ),
        // Disjoint Z (level above and below ramp).
        (
            mv((0.0, 0.0, 11.0), (20.0, 20.0, 11.0)),
            mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
        ),
        (
            mv((0.0, 0.0, -1.0), (20.0, 20.0, -1.0)),
            mv((0.0, 20.0, 10.0), (20.0, 0.0, 0.0)),
        ),
    ];
    for (m0, m1) in grazes {
        let t = path(vec![m0, m1]);
        check_both(&t, &[]);
    }
}

#[test]
fn two_ramps_endpoint_graze_exempt_while_overlap_warns() {
    let graze = path(vec![
        mv((0.0, 0.0, 10.0), (20.0, 20.0, 5.0)),
        mv((0.0, 20.0, 5.0), (20.0, 0.0, 0.0)),
    ]);
    check_both(&graze, &[]);

    let overlap = path(vec![
        mv((0.0, 0.0, 10.0), (20.0, 20.0, 4.0)),
        mv((0.0, 20.0, 6.0), (20.0, 0.0, 0.0)),
    ]);
    check_both(&overlap, &[[0, 1]]);
}

#[test]
fn bucketed_and_all_pairs_agree_across_dense_grid_and_wide_chords() {
    let mut moves = Vec::new();
    // Dense narrow comb at z = -5.0.
    for k in 0..20 {
        let x = k as f64 * 0.5;
        moves.push(mv((x, -2.0, -5.0), (x, 2.0, -5.0)));
    }
    // Wide ramp strictly spanning z = -5.0 (from 0.0 to -10.0), crossing the comb.
    moves.push(mv((-100.0, 0.0, 0.0), (100.0, 0.0, -10.0)));
    // Wide ramp grazing z = -5.0 at its end depth (from 0.0 to -5.0): exempt.
    moves.push(mv((-100.0, 0.5, 0.0), (100.0, 0.5, -5.0)));
    // Narrow ramp strictly spanning z = -5.0 crossing the comb at x = 2.25.
    moves.push(mv((1.75, 0.0, 0.0), (2.75, 0.0, -10.0)));

    let t = path(moves);
    let all = crossed_pairs_all(&t, 0.05);
    let bucketed = crossed_pairs(&t, 0.05);
    assert_eq!(bucketed, all);
    // Comb indices 0..20 cross wide ramp (20), NOT exempt ramp (21), and comb 4 (x=2.0) crosses narrow ramp (22)?
    // Wait: comb 4 is x=2.0, comb 5 is x=2.5; narrow ramp goes (1.75, 0) -> (2.75, 0), crossing x=2.0 and x=2.5!
    assert!(all.contains(&[0, 20]));
    assert!(all.contains(&[4, 22]));
    assert!(all.contains(&[5, 22]));
    assert!(!all.iter().any(|p| p.contains(&21)));
}

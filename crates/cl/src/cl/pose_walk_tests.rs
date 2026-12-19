//! The one walk's own pins (#5013): `letters` (the per-move commanded
//! letters) and the in-stroke branch preference of
//! `nearest_letters_in_travel`. The consumers' agreement is pinned at
//! their own crates (`sim::tests::the_one_walk_feeds_every_consumer`,
//! the post's `script_rotary` record twin); this file pins the law
//! itself.
//! Provenance: our own tests over our own `cl::pose` letter walk.

use super::moves::{Move, MoveKind};
use super::path::Toolpath;
use super::pose::{
    RotaryTravel, angles_to_axis, axis_to_angles, is_vertical, letters, nearest_letters_in_travel,
};
use crate::geometry::Point3;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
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

/// The unit axis of the letters (a stated pose).
fn axis(a: f64, b: f64) -> [f64; 3] {
    angles_to_axis([a, b, 0.0]).expect("the letters state a direction")
}

/// The canonical letters of the axis `(a, b)` states - the round trip
/// speaks with float accents, so every letter read compares closely.
fn canonical(a: f64, b: f64) -> [f64; 3] {
    axis_to_angles(axis(a, b))
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath::new(moves)
}

#[test]
fn a_return_to_upright_prefers_the_in_stroke_branch() {
    // The reviewer's probe: the walk holds A120 B120 (in a -120..120
    // A stroke) and the stated Z column returns it home. Letter
    // travel alone would take the [180, 180] branch (120 letter-
    // degrees, out of stroke); the in-stroke preference takes home
    // itself (#5013).
    let travel = RotaryTravel {
        a: Some((-120.0, 120.0)),
        b: Some((-120.0, 120.0)),
    };
    let t = path(vec![
        rapid([0.0, 0.0, 50.0], [0.0, 0.0, 20.0], Some([0.0, 0.0, 1.0])),
        feed([0.0, 0.0, 20.0], [10.0, 0.0, 20.0], Some(axis(80.0, -10.0))),
        feed(
            [10.0, 0.0, 20.0],
            [20.0, 0.0, 20.0],
            Some(axis(85.0, -175.0)),
        ),
        feed(
            [20.0, 0.0, 20.0],
            [30.0, 0.0, 20.0],
            Some(axis(60.0, -120.0)),
        ),
        feed(
            [30.0, 0.0, 20.0],
            [40.0, 0.0, 20.0],
            Some(axis(60.0, -60.0)),
        ),
        feed([40.0, 0.0, 20.0], [50.0, 0.0, 20.0], Some([0.0, 0.0, 1.0])),
    ]);
    let steps = letters(&t.moves, &travel);
    let read: Vec<[f64; 3]> = steps.iter().map(|s| s.to).collect();
    assert_eq!(read[0], [0.0; 3], "the opening zeros (#3300)");
    assert!(
        close(read[1], [80.0, -10.0, 0.0]),
        "the first stated lean keeps canonical: {:?}",
        read[1]
    );
    assert!(
        close(read[2], [95.0, 5.0, 0.0]),
        "the second lean's nearest in-stroke branch: {:?}",
        read[2]
    );
    assert!(close(read[3], [120.0, 60.0, 0.0]));
    assert!(close(read[4], [120.0, 120.0, 0.0]));
    assert_eq!(
        read[5], [0.0; 3],
        "the return takes the in-stroke branch home, not the [180, 180] swing"
    );
    assert!(steps[5].commanded, "the return is commanded");
}

#[test]
fn a_branch_out_of_stroke_is_refused_when_no_branch_fits() {
    // A lean whose every branch is out of stroke keeps its nearest
    // branch and the travel check refuses it by name - the walk never
    // silently picks an out-of-stroke branch while one fits, and never
    // hides the case where none does.
    let travel = RotaryTravel {
        a: Some((-90.0, 90.0)),
        b: Some((-90.0, 90.0)),
    };
    // canonical (0, 180): the branches read (0, +-180) and (180, 0) -
    // B 180 and A 180 are each outside -90..90: no candidate fits.
    let canonical = canonical(0.0, 180.0);
    let held = nearest_letters_in_travel(canonical, Some([0.0; 3]), &travel);
    assert!(
        close(held, [0.0, -180.0, 0.0]),
        "the nearest branch stands (the wrapped tie wins the candidate order), for the check to refuse: {held:?}"
    );
}

#[test]
fn an_in_stroke_branch_outranks_a_nearer_out_of_stroke_one() {
    // canonical (80, 170) against home: the flipped branch (100, -10)
    // is the nearer turn (110 letter-degrees vs 250) but sits outside
    // an A stroke of -90..90 - the walk takes the canonical pair, and
    // the F1 record never commands A100 unchecked.
    let travel = RotaryTravel {
        a: Some((-90.0, 90.0)),
        b: Some((-180.0, 180.0)),
    };
    let held = nearest_letters_in_travel(canonical(80.0, 170.0), Some([0.0; 3]), &travel);
    assert!(close(held, [80.0, 170.0, 0.0]), "{held:?}");
}

#[test]
fn unstated_travel_resolves_on_letter_travel_alone() {
    // The strokes unstated: the walk is the old nearest_letters, byte
    // for byte - every consumer without a machine keeps its reading.
    let travel = RotaryTravel::unstated();
    let held = nearest_letters_in_travel(canonical(80.0, 170.0), Some([0.0; 3]), &travel);
    assert!(
        close(held, [100.0, -10.0, 0.0]),
        "the nearer branch, as ever: {held:?}"
    );
    assert_eq!(
        nearest_letters_in_travel(canonical(80.0, 170.0), None, &travel),
        canonical(80.0, 170.0),
        "no branch in play: canonical"
    );
}

#[test]
fn a_stated_axis_rapid_resolves_like_a_cut_and_no_axis_holds() {
    // The three shapes the review named, ONE law each: a stated-axis
    // rapid commands letters (the turn), a stated-axis feed the same,
    // and a move stating nothing commands nothing (the modal hold).
    let t = path(vec![
        rapid([0.0, 0.0, 50.0], [0.0, 0.0, 20.0], Some([0.0, 0.0, 1.0])),
        rapid([0.0, 0.0, 20.0], [0.0, 0.0, 20.0], Some(axis(80.0, 170.0))),
        feed([0.0, 0.0, 20.0], [10.0, 0.0, 20.0], Some(axis(80.0, 170.0))),
        feed([10.0, 0.0, 20.0], [20.0, 0.0, 20.0], None),
        rapid([20.0, 0.0, 20.0], [30.0, 0.0, 20.0], None),
    ]);
    let steps = letters(&t.moves, &RotaryTravel::unstated());
    assert_eq!(steps[0].to, [0.0; 3], "the opening zeros");
    assert!(
        close(steps[1].to, [100.0, -10.0, 0.0]),
        "the stated rapid commands the near branch, as the record does: {:?}",
        steps[1].to
    );
    assert!(
        close(steps[2].to, steps[1].to),
        "the feed holds the commanded letters"
    );
    assert!(
        !steps[3].commanded && steps[3].to == steps[2].to,
        "a no-axis cut holds"
    );
    assert!(
        !steps[4].commanded && steps[4].to == steps[2].to,
        "a no-axis rapid holds"
    );
}

#[test]
fn a_c_command_hands_the_walk_home() {
    // The C live-tool command writes A0 B0 Cc (the post's own record
    // arm), so the machine's A/B stand at zero and the next lean
    // resolves against home.
    let t = path(vec![
        feed([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], Some(axis(80.0, 170.0))),
        Move {
            rotary: Some(45.0),
            ..feed([10.0, 0.0, 0.0], [20.0, 0.0, 0.0], None)
        },
        feed([20.0, 0.0, 0.0], [30.0, 0.0, 0.0], Some(axis(80.0, 170.0))),
    ]);
    let steps = letters(&t.moves, &RotaryTravel::unstated());
    assert!(close(steps[0].to, [80.0, 170.0, 0.0]));
    assert_eq!(
        steps[1].to,
        [0.0, 0.0, 45.0],
        "the C command's zeros are the commanded letters"
    );
    assert!(
        close(steps[2].to, [100.0, -10.0, 0.0]),
        "the next lean resolves against the zeros: {:?}",
        steps[2].to
    );
}

#[test]
fn the_first_stated_lean_keeps_canonical_even_out_of_stroke() {
    // The pinned guard: with no branch in play the canonical pair is
    // read even where the other branch is nearer home; out of stroke,
    // the check refuses it by name - the walk does not guess a
    // different first reading.
    let travel = RotaryTravel {
        a: Some((-90.0, 90.0)),
        b: Some((-90.0, 90.0)),
    };
    let t = path(vec![feed(
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        Some(axis(0.0, 180.0)),
    )]);
    let steps = letters(&t.moves, &travel);
    assert!(
        close(steps[0].to, [0.0, 180.0, 0.0]),
        "canonical, for the check to refuse: {:?}",
        steps[0].to
    );
    assert!(steps[0].commanded);
}

#[test]
fn the_vertical_zeros_fire_tilted_or_at_the_leaning_open() {
    // #3300's two fires and the silence between them: a stated Z
    // column commands the zeros when the machine stands tilted, or at
    // the open of a stream that leans; otherwise it states nothing.
    let t = path(vec![
        feed([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], Some(axis(30.0, 0.0))),
        feed([10.0, 0.0, 0.0], [20.0, 0.0, 0.0], Some([0.0, 0.0, 1.0])),
        feed([20.0, 0.0, 0.0], [30.0, 0.0, 0.0], Some([0.0, 0.0, 1.0])),
    ]);
    let steps = letters(&t.moves, &RotaryTravel::unstated());
    assert!(
        steps[1].commanded && steps[1].to == [0.0; 3],
        "tilted: the zeros are commanded"
    );
    assert!(!steps[2].commanded, "upright already: silence");
    // The open of a leaning stream, nothing commanded yet.
    let t2 = path(vec![
        rapid([0.0, 0.0, 50.0], [0.0, 0.0, 20.0], Some([0.0, 0.0, 1.0])),
        feed([0.0, 0.0, 20.0], [10.0, 0.0, 20.0], Some(axis(30.0, 0.0))),
    ]);
    let steps2 = letters(&t2.moves, &RotaryTravel::unstated());
    assert!(
        steps2[0].commanded && steps2[0].to == [0.0; 3],
        "the #3300 opening zeros"
    );
    // A stream that never leans: silence throughout.
    let t3 = path(vec![feed(
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        Some([0.0, 0.0, 1.0]),
    )]);
    let steps3 = letters(&t3.moves, &RotaryTravel::unstated());
    assert!(!steps3[0].commanded, "no lean, no zeros");
}

#[test]
fn the_upright_is_vertical_and_the_walk_stands_still_on_nowhere() {
    // The exactness contract the walker leans on: is_vertical is the
    // raw read, and a move that is nowhere holds.
    assert!(is_vertical(&[0.0, 0.0, 1.0]));
    assert!(!is_vertical(&[0.0, 0.0, -1.0]), "end over end is a pose");
    let mut bad = Move::new(
        MoveKind::Feed,
        p(0.0, 0.0, 0.0),
        p(f64::NAN, 0.0, 0.0),
        Some(600.0),
    );
    bad = bad.with_axis(axis(30.0, 0.0));
    let t = path(vec![bad]);
    let steps = letters(&t.moves, &RotaryTravel::unstated());
    assert_eq!(steps[0].to, [0.0; 3], "nowhere: the walk holds home");
    assert!(!steps[0].commanded);
}

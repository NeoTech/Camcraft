//! #9743, review 8204680189 of PR #9820: a block that is relieved between its ends stands on
//! two edges as a plain one does, a rough side does not, and the words say which way to turn.
//! Provenance: our own fixtures; the relieved block is that of the review.

use super::corner_contact::*;
use super::no_corner_contact::casting;
use super::own_stock::{Job, VISE, holds};
use super::*;

use camcraft_app::commands::MoveFixture;

/// A block of 100 x 60 x 50, turned by `deg`. Both long sides stand back by `deep` between
/// lands of `land` at the ends.
fn relieved(land: f64, deep: f64, deg: f64) -> Mesh {
    let (x, y) = (50.0 - land, 30.0 - deep);
    let half = [(-50.0, -30.0), (-x, -30.0), (-x, -y), (x, -y), (x, -30.0), (50.0, -30.0)];
    let all: Vec<(f64, f64)> = half.into_iter().chain(half.map(|(x, y)| (-x, -y))).collect();
    let all = turned(&all, deg);
    let p = |k: usize, z: f64| Point3::new(all[k % 12].0, all[k % 12].1, z);
    let sides = (0..12).flat_map(|k| [Triangle::new(p(k, 0.0), p(k + 1, 0.0), p(k + 1, 50.0)), Triangle::new(p(k, 0.0), p(k + 1, 50.0), p(k, 50.0))]);
    let caps = [[0, 1, 10], [0, 10, 11], [1, 2, 9], [1, 9, 10], [2, 3, 8], [2, 8, 9], [3, 4, 7], [3, 7, 8], [4, 5, 6], [4, 6, 7]];
    let ends = caps.iter().flat_map(|[a, b, c]| [Triangle::new(p(*a, 0.0), p(*c, 0.0), p(*b, 0.0)), Triangle::new(p(*a, 50.0), p(*b, 50.0), p(*c, 50.0))]);
    Mesh::from_facets(sides.chain(ends).collect())
}

#[test]
fn a_block_with_a_relief_in_its_sides_is_on_two_edges() {
    for (land, deep) in [(10.0, 10.0), (12.0, 10.0), (10.0, 15.0), (20.0, 10.0)] {
        for (deg, held) in [(0.0, true), (90.0, true), (3.5, false), (5.0, false), (20.0, false), (37.0, false)] {
            let mut j = body_in_a_vise(relieved(land, deep, deg));
            let all = holds(&j.0);
            assert_eq!(all.is_empty(), held, "{land}, {deep}, {deg}: {all:?}");
            assert!(held || all[0].contains(EDGES), "{land}, {deep}, {deg}: {all:?}");
            if land == 10.0 && deep == 10.0 && (deg == 0.0 || deg == 5.0) {
                top(&mut j, 49.0);
                assert_eq!(posting::post_setup_unwritten(&j.0).is_ok(), held, "{deg}");
            }
        }
    }
}

/// Points up to 3 mm deep: the sides lean by more than a degree, and it is still a casting.
#[test]
fn a_very_rough_side_is_not_two_edges() {
    for seed in 0..60 {
        let all = holds(&body_in_a_vise(casting(3.0, seed, 0.0)).0);
        assert!(all.iter().all(|t| !t.contains(EDGES)), "{seed}: {all:?}");
    }
}

/// The side of a casting with points 25 mm apart that leans the most of 8000: 1.56 degrees.
#[test]
fn a_rough_side_that_leans_by_more_than_a_degree_is_not_two_edges() {
    let near = [0.23, 0.96, 2.67, 1.68, 2.74];
    let far = [2.0, 0.17, 1.83, 1.99, 1.89];
    let p = |k: usize, back: f64, way: f64, z: f64| Point3::new(25.0 * k as f64 - 50.0, way * (30.0 - back), z);
    let mut t = Vec::new();
    let mut quad = |p: Point3, q: Point3, r: Point3, u: Point3| t.extend([Triangle::new(p, q, r), Triangle::new(p, r, u)]);
    let a = |k: usize, z: f64| p(k, near[k], -1.0, z);
    let b = |k: usize, z: f64| p(k, far[k], 1.0, z);
    for k in 0..4 {
        quad(a(k, 0.0), a(k + 1, 0.0), a(k + 1, 50.0), a(k, 50.0));
        quad(b(k + 1, 0.0), b(k, 0.0), b(k, 50.0), b(k + 1, 50.0));
        quad(b(k, 0.0), b(k + 1, 0.0), a(k + 1, 0.0), a(k, 0.0));
        quad(a(k, 50.0), a(k + 1, 50.0), b(k + 1, 50.0), b(k, 50.0));
    }
    quad(b(0, 0.0), a(0, 0.0), a(0, 50.0), b(0, 50.0));
    quad(a(4, 0.0), b(4, 0.0), b(4, 50.0), a(4, 50.0));
    let all = holds(&body_in_a_vise(Mesh::from_facets(t)).0);
    assert!(all.is_empty(), "{all:?}");
}

/// The turn that the words give, its number and its way, brings the block to a flat face.
#[test]
fn the_turn_in_the_words_helps() {
    for deg in [5.0, -5.0, 20.0, -20.0, 0.5, -0.5] {
        let all = holds(&from_mesh(&turned(&BLOCK, deg)).0);
        let way = if deg > 0.0 { "clockwise" } else { "counterclockwise" };
        assert!(all.len() == 1 && all[0].contains(&format!("({:.2} degrees {way} to a flat face", f64::abs(deg))), "{deg}: {all:?}");
        assert!(holds(&from_mesh(&turned(&turned(&BLOCK, deg), -deg)).0).is_empty(), "{deg}");
    }
}

/// Ends that lean by up to 0.12 mm: the small turn takes the end past the upright at the
/// jaw that has no side of its own flat then.
#[test]
fn a_block_with_ends_that_lean_is_judged_as_one_with_square_ends() {
    for lean in [-0.12, -0.06, 0.06, 0.12] {
        let o = [(-50.0 - lean, -30.0), (50.0 - lean, -30.0), (50.0 + lean, 30.0), (-50.0 + lean, 30.0)];
        for (deg, held) in [(0.0, true), (0.1, true), (-0.1, true), (0.2, false), (-0.2, false), (5.0, false), (-5.0, false)] {
            let all = holds(&from_mesh(&turned(&o, deg)).0);
            assert_eq!(all.is_empty(), held, "{lean}, {deg}: {all:?}");
        }
    }
}

/// The vise of the job, moved by `x` along its jaws.
fn along(j: &mut Job, x: f64) {
    let to = pose(&j.0, VISE);
    j.1.execute(&j.0, MoveFixture::new(&j.0, VISE, at(to.x + x, to.y, to.z)).expect("move"));
}

fn jaw_width(j: &Job) -> f64 {
    fixture::def_of(&j.0, &model::find_by_name(&j.0, VISE).expect("vise")).and_then(|d| d.vise).expect("vise").jaw_width
}

/// #8587: a flat side with only its last bit between the jaws is no edge. It is a small
/// grip: a warning, and the program posts as it does on `main`.
#[test]
fn a_flat_side_that_ends_in_the_jaws_is_a_small_grip_and_no_edge() {
    for cut in [false, true] {
        for bit in [0.05, 0.1, 0.19, 0.3, 0.9] {
            for way in [1.0, -1.0] {
                let mut j = from_mesh(&BLOCK);
                if cut {
                    top(&mut j, 49.0);
                }
                let x = way * (50.0 + 0.5 * jaw_width(&j) - bit);
                along(&mut j, x);
                let all = seat_check::findings(&j.0);
                assert!(!all.is_empty() && all.iter().all(|f| f.level == Level::Unchecked && !f.what.contains(EDGES)), "{cut} {bit} {way}: {all:?}");
            }
        }
    }
}

/// The control: a corner that stands at the end of the jaws is an edge there too.
#[test]
fn a_corner_at_the_end_of_the_jaws_is_an_edge() {
    let square = regular(4, 60.0, 90.0);
    for bit in [0.05, 0.5, 2.0] {
        for way in [1.0, -1.0] {
            let mut j = from_mesh(&square);
            close_by_hand(&mut j, 0.0);
            let x = way * (0.5 * jaw_width(&j) - bit);
            along(&mut j, x);
            let all = seat_check::findings(&j.0);
            assert!(all.iter().any(|f| f.level == Level::Hold && f.what.contains(EDGES)), "{bit} {way}: {all:?}");
        }
    }
}

/// A round that is only just past its middle in the jaws is a round there too.
#[test]
fn a_round_whose_middle_is_near_the_end_of_the_jaws_is_no_edge() {
    for deg in [0.0, 1.5, 43.1, 104.2, 133.4] {
        let bar = regular(48, 44.0, deg);
        for past in [1.0, 1.5, 2.1] {
            for way in [1.0, -1.0] {
                let mut j = from_mesh(&bar);
                let x = way * (0.5 * jaw_width(&j) - past);
                along(&mut j, x);
                let all = seat_check::findings(&j.0);
                assert!(all.is_empty(), "{deg} {past} {way}: {all:?}");
            }
        }
    }
}

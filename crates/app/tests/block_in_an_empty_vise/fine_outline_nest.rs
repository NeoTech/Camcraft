//! A block in the wall of a soft jaw's nest whose outline has very many short chords
//! (e.g. 4,076 points, 0.0185 mm chords) must still hold the post (#10414).
//! Provenance: our own fixtures over the reproduction in #10414.

use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::MoveFixture;

use super::*;

fn fine_circle_nest(radius: f64, points: usize) -> Nest {
    let pts: Vec<[f64; 2]> = (0..points)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / points as f64;
            [radius * a.cos(), radius * a.sin()]
        })
        .collect();
    Nest { shape: NestShape::Outline { loops: vec![pts] }, depth: 20.0, clearance: 0.0 }
}

fn jaw_job(points: usize) -> (Job, String) {
    let mut j = Job::new([130.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
    j.block([40.0, 40.0, 8.0], Location::default());
    let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 40.0, spec: JawSpec { nest: Some(fine_circle_nest(12.0, points)), ..JawSpec::default() } };
    let jaw_name = j.insert(&jaw, spot(150.0, 22.0, 0.0, 0.0));
    (j, jaw_name)
}

#[test]
fn block_in_wall_of_4076_point_nest_holds_and_move_posts() {
    let (mut j, jaw) = jaw_job(4076);
    // Centre 16.75 mm from nest centre (150, 22) at 135 deg -> (138.156, 33.844, 0).
    let a = 135.0_f64.to_radians();
    let pos = (150.0 + 16.75 * a.cos(), 22.0 + 16.75 * a.sin());
    let name = j.block([6.0, 6.0, 10.0], spot(pos.0, pos.1, 0.0, 0.0));
    let holds = j.holds();
    assert_eq!(holds.len(), 1, "{holds:?}");
    let text = holds[0].text();
    assert!(holds[0].kind == "fixture_in_a_jaw" && text.contains(&name) && text.contains(&jaw), "{text}");
    assert!(j.hole(AWAY.0, AWAY.1).is_err());

    // Moving the block up out of the jaw (height 10) clears the hold.
    let deep: f64 = holds[0].what.split(' ').find_map(|w| w.parse().ok()).expect("stated distance");
    assert!(deep > 0.5, "{holds:?}");
    j.h.execute(&j.world, MoveFixture::new(&j.world, &name, spot(pos.0, pos.1, 20.0, 0.0)).expect("move up"));
    assert!(j.holds().is_empty(), "moved clear: {:?}", j.holds());

    // And a move along the jaw's shortest exit (-Y by `deep`) lets a fresh job post.
    let (mut j2, _) = jaw_job(4076);
    let name2 = j2.block([6.0, 6.0, 10.0], spot(pos.0, pos.1, 0.0, 0.0));
    let holds2 = j2.holds();
    let deep2: f64 = holds2[0].what.split(' ').find_map(|w| w.parse().ok()).expect("stated distance");
    j2.h.execute(&j2.world, MoveFixture::new(&j2.world, &name2, spot(pos.0, pos.1 - deep2, 0.0, 0.0)).expect("move by deep"));
    j2.posts(AWAY, "moved by stated distance out of 4076-point nest jaw");
}

#[test]
fn block_half_mm_past_wall_at_45_deg_holds() {
    let (mut j, jaw) = jaw_job(4076);
    // Nest radius 12; block 6x6 has half-diagonal 3*sqrt(2). Place far corner at radius 12.5 along 45 deg.
    let dist = 12.5 - 3.0 * std::f64::consts::SQRT_2;
    let a = 45.0_f64.to_radians();
    let name = j.block([6.0, 6.0, 10.0], spot(150.0 + dist * a.cos(), 22.0 + dist * a.sin(), 0.0, 0.0));
    let holds = j.holds();
    assert_eq!(holds.len(), 1, "{holds:?}");
    assert!(holds[0].kind == "fixture_in_a_jaw" && holds[0].text().contains(&name) && holds[0].text().contains(&jaw), "{holds:?}");
    assert!(j.hole(AWAY.0, AWAY.1).is_err());
}

#[test]
fn block_in_open_part_or_touching_wall_of_4076_point_nest_posts() {
    // Open centre (150, 22) has full circle radius 12; 6x6 block sits well inside.
    let (mut j, _) = jaw_job(4076);
    j.block([6.0, 6.0, 10.0], spot(150.0, 22.0, 0.0, 0.0));
    j.posts(AWAY, "open centre of 4076-point nest");

    // Far corners at x = 147, 153 touch the r = 12 circle exactly when far y = 22 + sqrt(144 - 9).
    let (mut j, _) = jaw_job(4076);
    j.block([6.0, 6.0, 10.0], spot(150.0, 22.0 + 135.0_f64.sqrt() - 3.0, 0.0, 0.0));
    j.posts(AWAY, "touching wall of 4076-point nest");
}

//! A soft jaw standing upside down (turned 180 degrees about Y or X, back against the vise jaw,
//! foot on the vise floor) holds steel drawn in its face just like one right way up (#10351).
//! Provenance: our own fixtures over plain vise practice; the dimensions are those of #10351.

use camcraft_app::accessory::nest::{Nest, NestShape};

use super::*;

fn upside_down_vise(nest: Option<Nest>) -> Job {
    let mut j = Job::new([130.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
    j.vise(&sized(CENTRED, 44.0), Location::default());
    j.block([40.0, 40.0, 8.0], Location::default());
    j.empty = j.vise(&sized(CENTRED, 84.0), spot(128.5, 0.0, 0.0, 0.0));
    let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec { nest, ..JawSpec::default() } };
    // + jaw: 180 deg about Y places its origin at top (Z20), body in Y22..42, Z0..20.
    let plus = Location { pos: Point3::new(128.5, 22.0, 20.0), rot: quat_from_axis_angle(1, std::f64::consts::PI) };
    // - jaw: 180 deg about X places its origin at top (Z20), body in Y-42..-22, Z0..20.
    let minus = Location { pos: Point3::new(128.5, -22.0, 20.0), rot: quat_from_axis_angle(0, std::f64::consts::PI) };
    j.insert(&jaw, plus);
    j.insert(&jaw, minus);
    j
}

#[test]
fn a_block_in_an_upside_down_soft_jaw_does_not_post() {
    for (side, label) in [(1.0, "plus"), (-1.0, "minus")] {
        for into in [0.03, 10.0] {
            let mut j = upside_down_vise(None);
            let name = j.block([20.0, 20.0, 20.0], spot(83.5, side * (12.0 + into), 0.0, 0.0));
            let case = format!("{label} side, {into} mm in upside-down soft jaw");
            j.does_not_post(&name, into, "the soft jaw '", AWAY, &case);
        }
    }
}

#[test]
fn a_block_against_or_clear_of_an_upside_down_soft_jaw_posts() {
    for (side, into, label) in [(1.0, 0.0, "touch plus"), (-1.0, 0.0, "touch minus"), (1.0, -2.0, "clear plus"), (-1.0, -2.0, "clear minus")] {
        let mut j = upside_down_vise(None);
        j.block([20.0, 20.0, 20.0], spot(83.5, side * (12.0 + into), 0.0, 0.0));
        j.posts(AWAY, label);
    }
}

#[test]
fn an_upside_down_soft_jaw_with_a_through_nest_frees_the_bore_and_holds_the_wall() {
    // Off-center bore at local x = +15.0: flipped 180 deg about Y puts it at world X = 113.5.
    let nest = Nest { shape: NestShape::Circle { diameter: 40.0, centre: [15.0, 0.0] }, depth: 20.0, clearance: 0.0 };
    let mut clear = upside_down_vise(Some(nest.clone()));
    clear.block([10.0, 20.0, 8.0], spot(113.5, 29.0, 0.0, 0.0));
    clear.posts(AWAY, "block in the through nest of upside-down soft jaw");

    let mut held = upside_down_vise(Some(nest));
    let name = held.block([10.0, 20.0, 8.0], spot(143.5, 29.0, 0.0, 0.0));
    let holds = held.holds();
    assert!(holds.len() == 1 && holds[0].what.contains(&name) && holds[0].what.contains("the soft jaw '"), "wall hold: {holds:?}");
    let why = held.hole(AWAY.0, AWAY.1).expect_err("wall must refuse post");
    assert!(why.contains(&holds[0].what), "{why}");
}

#[test]
fn parallels_in_an_upside_down_soft_jaw_do_not_post() {
    let mut j = upside_down_vise(None);
    let pair = Accessory::Parallels { height: 12.0, thickness: 6.0, length: 40.0, spacing: 42.0 };
    // Outer bars span Y in [-27, 27], 5 mm in each jaw; move +5 Y to stand 10 mm in + jaw.
    let name = j.insert(&pair, spot(128.5, 5.0, 0.0, 0.0));
    let holds = j.holds();
    assert_eq!(holds.len(), 1, "{holds:?}");
    let text = &holds[0].what;
    assert!(text.contains(&name) && text.contains("10.000 mm in the soft jaw '"), "{text}");
    let why = j.hole(AWAY.0, AWAY.1).expect_err("parallels in upside-down jaw must refuse post");
    assert!(why.contains(text), "{why}");
}

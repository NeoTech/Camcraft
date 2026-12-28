//! Pins of the depth per pass of a new Face (#7910, owner decision of
//! 23 Dec). Provenance: our own pins over `face_step`.

use super::*;
use crate::operation::{seed_params, OpType};
use crate::tools::catalog;

fn mill(d: f64, flute: f64) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    Tool { diameter: d, flute_len: flute, cutting: Vec::new(), ..base }
}

fn step_of(tool: &Tool) -> Option<f64> {
    let mut p = seed_params(OpType::Face as usize);
    super::super::tool_seed::seed_from_tool(&mut p, tool, None);
    let OpParams::Face { stepdown, .. } = p else { panic!("face") };
    stepdown
}

#[test]
fn an_end_mill_takes_half_its_diameter_and_never_more_than_its_flutes() {
    assert_eq!(face_step(&mill(10.0, 22.0)), Some(5.0));
    assert_eq!(face_step(&mill(10.0, 3.0)), Some(3.0));
}

#[test]
fn a_face_mill_takes_two_millimetres_at_most() {
    let mut t = mill(50.0, 30.0);
    t.center_cutting = false;
    assert_eq!(face_step(&t), Some(2.0));
    t.diameter = 3.0;
    assert_eq!(face_step(&t), Some(1.5));
}

#[test]
fn a_tool_with_no_diameter_gives_none_and_the_kind_keeps_its_step() {
    assert_eq!(face_step(&mill(f64::NAN, 10.0)), None);
    assert_eq!(face_step(&mill(0.0, 10.0)), None);
    assert_eq!(step_of(&mill(0.0, 10.0)), Some(crate::operation::FACING_STEPDOWN));
}

#[test]
fn a_new_face_seeds_its_step_from_the_tool() {
    assert_eq!(step_of(&mill(10.0, 22.0)), Some(5.0));
}

#[test]
fn a_face_in_one_level_stays_in_one_level() {
    let mut p = seed_params(OpType::Face as usize);
    if let OpParams::Face { stepdown, .. } = &mut p {
        *stepdown = None;
    }
    seed(&mut p, &mill(10.0, 22.0));
    assert!(matches!(p, OpParams::Face { stepdown: None, .. }));
}

/// The stamp of a Face moves with the row direction and the even rows (both
/// move the path), and an earlier Face keeps the stamp it had.
#[test]
fn the_stamp_of_a_face_follows_its_rows() {
    use crate::machining2d::FaceRows;
    let world = crate::world::new_world();
    let stamp = |p: &OpParams| {
        let mut h = std::hash::DefaultHasher::new();
        p.stamp_with(&world, None, None, &mut h);
        std::hash::Hasher::finish(&h)
    };
    let with = |rows: FaceRows, fitted: bool| {
        let mut p = seed_params(OpType::Face as usize);
        if let OpParams::Face { picks, .. } = &mut p {
            (picks.face_rows, picks.fitted) = (rows, fitted);
        }
        p
    };
    let old = with(FaceRows::AlongX, false);
    let mut plain = seed_params(OpType::Face as usize);
    if let OpParams::Face { picks, .. } = &mut plain {
        *picks = Default::default();
    }
    assert_eq!(stamp(&old), stamp(&plain), "an earlier Face keeps its stamp");
    let all = [with(FaceRows::AlongX, true), with(FaceRows::AlongY, false), with(FaceRows::Auto, false), with(FaceRows::Auto, true)];
    for (i, a) in all.iter().enumerate() {
        assert_ne!(stamp(a), stamp(&old), "case {i} moves the stamp");
        for b in &all[i + 1..] {
            assert_ne!(stamp(a), stamp(b));
        }
    }
}

//! #7794 with #8896: each level asks for the angle of its own pitch, no
//! helix starts above the clearance plane, and the note of a lowered helix
//! names a level that was lowered, with the angle that this level asked.
//! Provenance: our own tests; the angles are worked out by hand.

use camcraft_pathkernel::entry::{EntryChoice, EntryKind, Heights, MaterialChoice};

use super::super::super::super::offset_v2::offset_v2;
use super::*;
use crate::machining2d::v2_shared::helix_start::{flattest, lowered, under_clearance};

const SAID: &str = "the entry helix goes down at less than";

/// The notes of a lowered helix.
fn said(path: &Toolpath) -> Vec<&String> {
    path.notes.iter().filter(|n| n.contains(SAID)).collect()
}

/// The angle (degrees) of each helix of `path`.
fn angles(path: &Toolpath) -> Vec<f64> {
    pitches(path).iter().map(|p| (p / (std::f64::consts::TAU * HELIX_R)).atan().to_degrees()).collect()
}

/// The angles (asked, planned) of a level `depth` under the top that asks for
/// `angle`, with 0.5 mm of air under a plane 1 mm over the top.
fn level(angle: f64, depth: f64) -> (f64, f64) {
    let c = EntryChoice::new(EntryKind::Helix, 0.0, vec![]).expect("choice").with_material(MaterialChoice::new(angle, Some(HELIX_R)).expect("material"));
    let fit = under_clearance(&c, Heights::new(depth, 0.5, depth + 1.0).expect("heights")).expect("fits");
    (angle, fit.material().angle())
}

/// 10 degrees is 0.8309 mm a half turn: from 2.5 mm it takes 4 of them and
/// starts 3.32 mm over the floor, so it is lowered to 0.625 a half turn, 7.55
/// degrees. 3 degrees is 0.2470: from 4.5 mm it takes 19 and starts at 4.69,
/// under the plane at 5, so it stays. The flat level that stays is not the
/// one that the note names, on whichever level it stands.
#[test]
fn of_two_levels_of_different_angles_the_note_names_the_lowered_one() {
    let (steep, flat) = (level(10.0, 2.0), level(3.0, 4.0));
    assert!((steep.1 - 7.555).abs() < 0.01, "lowered: {steep:?}");
    assert_eq!(flat, (3.0, 3.0), "kept to the bit");
    assert_eq!(flattest(&[steep, flat]), Some(steep));
    assert_eq!(flattest(&[flat, steep]), Some(steep));
    // Two lowered levels: the flattest one, with its own angle. 20 degrees is
    // 1.715 a half turn: 2 of them start at 3.43, lowered to 1.25, 14.86 degrees.
    let steeper = level(20.0, 2.0);
    assert!((steeper.1 - 14.857).abs() < 0.01, "lowered: {steeper:?}");
    assert_eq!(flattest(&[steeper, steep, flat]), Some(steep));
    assert_eq!(flattest(&[steep, flat, steeper]), Some(steep));
}

#[test]
fn levels_of_different_angles_with_none_lowered_have_no_note() {
    assert_eq!(flattest(&[(10.0, 10.0), (3.0, 3.0)]), None);
    assert_eq!(flattest(&[(3.0, 3.0), (10.0, 10.0)]), None);
    assert_eq!(flattest(&[]), None);
}

/// With no pitch both levels ask for the ramp angle. At a plane 1 mm over the
/// top the first is lowered and the second (6 half turns, 4.985 mm) stays.
/// 2D Offset enters the same way.
#[test]
fn a_path_with_one_lowered_level_says_the_angle_of_that_level() {
    let walls = round(15.0);
    let p = PocketParams { clearance_z: 1.0, ..params(Links { ramp_angle: 10.0, ..Links::PLANAR }) };
    let path = pocket_v2(&p, &walls, &CornerRelief::default()).expect("plans");
    let got = angles(&path);
    assert!(got.len() == 2 && (got[0] - 7.555).abs() < 0.01 && (got[1] - 10.0).abs() < 0.01, "{got:?}");
    assert_eq!(said(&path), [&lowered(V2_POCKET, 10.0, got[0])]);
    let offset = offset_v2(&p, &walls, &CornerRelief::default()).expect("plans");
    assert_eq!((angles(&offset), said(&offset).len()), (got, 1), "2D Offset");
}

/// A pitch is fitted to start exactly at the top plus the air, so no level of
/// such a job is lowered: no note, also where a level is flatter than the
/// ramp angle of the links, which it does not read.
#[test]
fn levels_with_a_pitch_of_their_own_are_not_lowered_and_say_nothing() {
    let base = Links { ramp_angle: 10.0, ..Links::PLANAR };
    let pitch = |helix_pitch: f64| Links { approach: crate::approach::Approach { helix_pitch, ..base.approach }, ..base };
    let walls = round(15.0);
    for clearance in [0.3, 1.0, 10.0] {
        for (what, links) in [
            ("0.3, then 0.8", Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..pitch(0.3) }),
            ("2, then 0.3", Links { transition: Some(Entry3D::Helix), helix_pitch: 0.3, ..pitch(2.0) }),
        ] {
            let p = PocketParams { clearance_z: clearance, ..params(links) };
            let what = format!("{what}, clearance {clearance}");
            check_laws(&what, &p, &walls);
            for path in [pocket_v2(&p, &walls, &CornerRelief::default()).expect("plans"), offset_v2(&p, &walls, &CornerRelief::default()).expect("plans")] {
                let got = angles(&path);
                assert!(got.len() == 2 && (got[0] - got[1]).abs() > 0.5 && got.iter().any(|a| *a < 3.0), "{what}: two angles: {got:?}");
                assert!(said(&path).is_empty(), "{what}: {:?}", path.notes);
            }
        }
    }
}

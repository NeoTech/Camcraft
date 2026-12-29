//! Unit pins for `stock_sim_carry_credits::insert_on_face` (#9908).
//!
//! Provenance: synthetic setup transforms testing upright, flipped, and
//! 90-degree rotated wire-insert bore credits; no vendor material consulted.

use super::*;
use crate::commands::{AlignPartToSetup, CreateSetup, History, ImportModel};
use crate::geometry::cube;
use crate::setup_align::{AlignPreset, axis_quat};
use crate::world::new_world;

fn sample_bore() -> InsertBore {
    InsertBore { x: 0.0, y: 0.0, nominal: 1.5, major: 1.8354, top: 20.0, floor: 8.0 }
}

fn two_setups(align: Option<Location>, preset: Option<AlignPreset>) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 20.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if let Some(p) = preset {
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", p).expect("preset"));
    } else if let Some(loc) = align {
        h.execute(&world, AlignPartToSetup::new(&world, "Setup2", Some(loc)).expect("align"));
    }
    world
}

#[test]
fn blind_insert_bore_credits_only_entry_face_and_through_credits_both() {
    let world = two_setups(None, Some(AlignPreset::FlipX));
    let frame = Some("Setup2".to_owned());
    let scope = CreditScope { world: &world, ops: &[], spanned: true, frame: &frame, tol: 0.005 };
    let b = sample_bore();

    // After FlipX, Setup1's entry face is Setup2's underside (want_bot = true).
    assert!(insert_on_face(&scope, Some("Setup1"), true, &b, false).is_some(), "blind entry face credited");
    assert!(insert_on_face(&scope, Some("Setup1"), false, &b, false).is_none(), "blind opposite face denied");

    // A through bore opens in both faces after FlipX.
    let top = insert_on_face(&scope, Some("Setup1"), false, &b, true).expect("through exit face credited");
    let bot = insert_on_face(&scope, Some("Setup1"), true, &b, true).expect("through entry face credited");
    assert!(top.is_sane() && bot.is_sane());

    // In the bore's own setup (spanned), a blind bore credits top only, not bottom.
    let own = Some("Setup1".to_owned());
    let own_scope = CreditScope { world: &world, ops: &[], spanned: true, frame: &own, tol: 0.005 };
    assert!(insert_on_face(&own_scope, Some("Setup1"), false, &b, false).is_some());
    assert!(insert_on_face(&own_scope, Some("Setup1"), true, &b, false).is_none());
}

#[test]
fn insert_bore_rotated_across_z_keeps_model_verdict() {
    let q = axis_quat(0, 90.0).expect("90 deg about X");
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: q };
    let world = two_setups(Some(loc), None);
    let frame = Some("Setup2".to_owned());
    let scope = CreditScope { world: &world, ops: &[], spanned: true, frame: &frame, tol: 0.005 };
    let b = sample_bore();

    assert!(insert_on_face(&scope, Some("Setup1"), false, &b, true).is_none(), "cross-Z top denied");
    assert!(insert_on_face(&scope, Some("Setup1"), true, &b, true).is_none(), "cross-Z bottom denied");
}

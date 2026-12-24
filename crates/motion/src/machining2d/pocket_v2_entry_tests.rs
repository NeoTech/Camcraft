//! #7794: the helix of each level of the V2 2D Pocket descends by the pitch
//! that the old planner reads for that level; a pre-drilled entry and each
//! other approach setting are refused by name. The app laws compare the
//! old planner (`view_prefs/planner_compare_pocket_entry.rs`).

use super::super::*;
use super::PREDRILLED;
use crate::cl::{Move, Toolpath};
use crate::geo2d::Loop as Ring;
use crate::links::Links;
use crate::machining2d::v2_links::APPROACH_SETTINGS;

const HELIX_R: f64 = 1.5;

/// A round pocket of radius 15, two levels of 2 mm, the Waterline.
fn params(links: Links) -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: HELIX_R,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links,
    }
}

fn plan(links: Links) -> Result<Toolpath, GenError> {
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(15.0 * a.cos(), 15.0 * a.sin())).collect();
    let walls = Region::new(vec![Ring::new(pts).expect("loop")]).expect("region");
    pocket_v2(&params(links), &walls, &CornerRelief::default())
}

/// The sweep (radians) of an arc move; a closed arc is a whole turn.
fn sweep(m: &Move) -> f64 {
    let Some(arc) = &m.arc else { return 0.0 };
    let c = arc.center;
    let (a0, a1) = ((m.from.y - c.y).atan2(m.from.x - c.x), (m.to.y - c.y).atan2(m.to.x - c.x));
    let s = if arc.ccw { (a1 - a0).rem_euclid(std::f64::consts::TAU) } else { (a0 - a1).rem_euclid(std::f64::consts::TAU) };
    if s < 1e-9 { std::f64::consts::TAU } else { s }
}

/// The pitch (drop per turn, mm) of each helix of `path`: each run of
/// descending arcs.
fn pitches(path: &Toolpath) -> Vec<f64> {
    let (mut out, mut drop, mut turn) = (Vec::new(), 0.0, 0.0);
    for m in &path.moves {
        if m.arc.is_some() && m.from.z > m.to.z + 1e-9 {
            drop += m.from.z - m.to.z;
            turn += sweep(m);
        } else if turn > 0.0 {
            out.push(drop / turn * std::f64::consts::TAU);
            (drop, turn) = (0.0, 0.0);
        }
    }
    if turn > 0.0 {
        out.push(drop / turn * std::f64::consts::TAU);
    }
    out
}

fn assert_pitches(path: &Toolpath, want: [f64; 2]) {
    let got = pitches(path);
    assert_eq!(got.len(), 2, "one helix for each level: {got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-4, "pitch {g}, want {w}: {got:?}");
    }
}

#[test]
fn each_helix_descends_by_the_pitch_that_the_old_planner_reads() {
    let of_angle = |deg: f64| std::f64::consts::TAU * HELIX_R * deg.to_radians().tan();
    let base = Links::PLANAR;
    // No pitch: the V2 law, the ramp angle of the links.
    let plain = plan(base).expect("plans");
    assert_pitches(&plain, [of_angle(base.ramp_angle); 2]);
    // The entry's pitch, and the entry's angle, at each level.
    let pitched = Links { approach: crate::approach::Approach { helix_pitch: 0.6, ..base.approach }, ..base };
    assert_pitches(&plan(pitched).expect("plans"), [0.6, 0.6]);
    let angled = Links { approach: crate::approach::Approach { helix_angle: 4.0, helix_pitch: 0.6, ..base.approach }, ..base };
    assert_pitches(&plan(angled).expect("plans"), [of_angle(4.0); 2]);
    // A Helix transition: the level after the first by its own pitch.
    let transition = Links { transition: Some(Entry3D::Helix), helix_pitch: 0.8, ..pitched };
    assert_pitches(&plan(transition).expect("plans"), [0.6, 0.8]);
    // With no transition the old planner does not read the transition's
    // pitch: nor does V2.
    assert_eq!(plan(Links { helix_pitch: 0.8, ..base }).expect("plans"), plain);
}

#[test]
fn a_pre_drilled_entry_and_each_other_approach_setting_are_refused_by_name() {
    let base = Links::PLANAR;
    let drilled = Links { approach: crate::approach::Approach { predrilled: true, ..base.approach }, ..base };
    let e = plan(drilled).expect_err("a pre-drilled entry").to_string();
    assert!(e.contains(PREDRILLED), "{e}");
    assert!(!pocket_v2_settings(&params(drilled), &CornerRelief::default()));
    // Only the two helix settings are planned: the sense of the helix is not.
    let cw = Links { approach: crate::approach::Approach { helix_cw: true, helix_pitch: 0.6, ..base.approach }, ..base };
    let e = plan(cw).expect_err("a clockwise helix").to_string();
    assert!(e.contains(APPROACH_SETTINGS), "{e}");
    assert!(pocket_v2_settings(&params(Links { approach: crate::approach::Approach { helix_pitch: 0.6, ..base.approach }, ..base }), &CornerRelief::default()));
}

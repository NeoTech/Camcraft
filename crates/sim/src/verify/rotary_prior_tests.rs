//! Unit pins for `verify::rotary_prior` (#9989): credited earlier cuts are
//! carved conservatively (shrunk by `margin`) before the current operation is
//! judged, while uncarved zones, rapids, arcs, C-axis moves, and invalid
//! margins leave the stock standing.
//!
//! Provenance: our own cylindrical bar fixtures; no vendor material.

use super::*;
use crate::cl::{ArcMove, ArcPlane, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::verify::probe::Cutter;
use crate::verify::rotary::{rotary_hits_after, RotaryAxis, RotaryLaw};
use crate::verify::RoundBar;
use crate::verify::Warning;

fn bar(r: f64) -> Vec<Triangle> {
    let at = |p: Point3| {
        let (s, c) = (std::f64::consts::PI / 32.0).sin_cos();
        Point3::new(p.z - 8.0, p.x * c - p.y * s, p.x * s + p.y * c)
    };
    crate::geometry::cylinder(2.0 * r, 16.0, 32)
        .facets
        .iter()
        .map(|t| Triangle::new(at(t.a), at(t.b), at(t.c)))
        .collect()
}

fn ball(flute: f64) -> Cutter {
    Cutter {
        radius: 3.0,
        corner_r: 3.0,
        tip_angle: 0.0,
        flute_len: flute,
        shank_radius: 3.0,
        shank_len: 60.0,
        holder_radius: 8.0,
        holder_len: 20.0,
        body: None,
        neck: None,
        undercut: None,
        pilot: None,
        outline: None,
    }
}

fn feed_x(x0: f64, x1: f64, z: f64) -> Move {
    Move {
        kind: MoveKind::Feed,
        from: Point3::new(x0, 0.0, z),
        to: Point3::new(x1, 0.0, z),
        feed: Some(300.0),
        arc: None,
        axis: Some([0.0, 0.0, 1.0]),
        rotary: None,
    }
}

fn path_of(moves: Vec<Move>) -> Toolpath {
    Toolpath { moves, ..Toolpath::default() }
}

fn judge(finish: &[Move], priors: &[PriorRotaryCut<'_>]) -> Vec<Warning> {
    let stock = bar(10.0);
    let part = bar(5.0);
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let round = RoundBar::of(&stock);
    rotary_hits_after(&path_of(finish.to_vec()), &ax, (Some(&stock), round), &part, &ball(2.5), &law, priors)
}

#[test]
fn prior_rough_clears_shank_hit_only_where_rough_actually_cut() {
    let finish_in_rough = [feed_x(-2.0, 2.0, 6.0)];
    let finish_outside_rough = [feed_x(-6.0, 6.0, 6.0)];
    // Without prior rough: shank is 1.5 mm inside the R 10 bar.
    assert!(matches!(judge(&finish_in_rough, &[]).as_slice(), [Warning::ShankHit { part: false, .. }]));

    // With a wider long-flute rough clearing x in [-4, 4] (past the finish's r=3.0 shank
    // wall): finish inside clears.
    let rough_moves = [feed_x(-4.0, 4.0, 6.0)];
    let mut wide_rough = ball(20.0);
    wide_rough.radius = 4.0;
    wide_rough.corner_r = 4.0;
    let priors = [PriorRotaryCut { moves: &rough_moves, cutter: &wide_rough, margin: 0.03 }];
    assert_eq!(judge(&finish_in_rough, &priors), vec![]);

    // Finish extending past x=4 meets uncut R 10 stock and stays refused.
    assert!(matches!(judge(&finish_outside_rough, &priors).as_slice(), [Warning::ShankHit { part: false, .. }]));

    // Same-width single-pass rough shrunk by 0.03 mm leaves the slot wall lip
    // standing (conservative margin never hides a shank rubbing the wall).
    let same_rough = ball(20.0);
    let tight = [PriorRotaryCut { moves: &rough_moves, cutter: &same_rough, margin: 0.03 }];
    assert!(matches!(judge(&finish_in_rough, &tight).as_slice(), [Warning::ShankHit { part: false, .. }]));
}

#[test]
fn prior_margin_rapids_arcs_rotary_and_invalid_margin_stay_conservative() {
    let finish = [feed_x(-2.0, 2.0, 6.0)];
    let rough_c = ball(20.0);

    // Rapid move never carves stock.
    let mut rapid = feed_x(-4.0, 4.0, 6.0);
    rapid.kind = MoveKind::Rapid;
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &[rapid], cutter: &rough_c, margin: 0.03 }]).is_empty());

    // Arc move is skipped (conservative).
    let mut arc = feed_x(-4.0, 4.0, 6.0);
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &[arc], cutter: &rough_c, margin: 0.03 }]).is_empty());

    // C-axis move is skipped (conservative).
    let mut rot = feed_x(-4.0, 4.0, 6.0);
    rot.rotary = Some(15.0);
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &[rot], cutter: &rough_c, margin: 0.03 }]).is_empty());

    // Invalid (negative / NaN) margin skips the prior cut.
    let rough = [feed_x(-4.0, 4.0, 6.0)];
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &rough, cutter: &rough_c, margin: -0.01 }]).is_empty());
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &rough, cutter: &rough_c, margin: f64::NAN }]).is_empty());
}

//! #8246: over a flat face the pose stands off the radial, and the rim of
//! a flat bottom reaches nearer the axis than the ball that plans the
//! passes. No rapid of a flat or bull-nose program may bring the cutter
//! into a round blank that the ball of its diameter would clear.
//!
//! Provenance: our own fixtures (the stadium bar of `flat_tool`).
//! Gate map (#8246): covers camcraft_motion::multiaxis
//! (rotary_flow_shaped, rotary_flow_shaped_ladder).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow_levels, rotary_flow_shaped, rotary_flow_shaped_ladder, AxisControl, Ladder, RotaryLinkStyle};

use crate::fixture::*;
use crate::flat_spiral::{cutters, STYLES};
use crate::flat_tool::{bar, loop_at, shaped, stadium, ARC, NONE};

/// The round blank's radius; the ball of 3 mm clears it at `BLANK_R + 1.5`.
const BLANK_R: f64 = 15.0;

/// The nearest the cutter's bottom (radius `r`, corner `c`) comes to the
/// axis on any rapid, read along the move at points of its rim.
fn nearest_rapid(path: &Toolpath, r: f64, c: f64) -> f64 {
    let (mut near, mut held) = (f64::INFINITY, None);
    for m in &path.moves {
        let to = m.axis.map(|a| p3(a[0], a[1], a[2])).expect("posed");
        let from: Point3 = held.unwrap_or(to);
        held = Some(to);
        if m.kind != MoveKind::Rapid {
            continue;
        }
        for k in 0..=32 {
            let u = f64::from(k) / 32.0;
            let lerp = |a: Point3, b: Point3| p3(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u, a.z + (b.z - a.z) * u);
            let (tip, l) = (lerp(m.from, m.to), lerp(from, to));
            let n = l.dot(l).sqrt();
            let a = p3(l.x / n, l.y / n, l.z / n);
            for j in -90i32..=90 {
                let b = std::f64::consts::FRAC_PI_2 * f64::from(j) / 90.0;
                let (w, h) = ((r - c) * f64::from(j.signum()) + c * b.sin(), c - c * b.cos());
                near = near.min((tip.x + h * a.x - w * a.y).hypot(tip.y + h * a.y + w * a.x));
            }
        }
    }
    near
}

#[test]
fn no_rapid_over_a_flat_brings_a_flat_bottom_into_the_blank_a_ball_clears() {
    let st: &dyn Fn(f64, usize) -> Point3 = &stadium;
    let n = 2 * (ARC + 1);
    let (chains, facets) = (vec![loop_at(n, 3.0, st), loop_at(n, 9.0, st)], bar(n, &[0.0, 3.0, 9.0, 12.0], st));
    let stock: Vec<Triangle> = prism(180, BLANK_R, 0.0, 12.0);
    for (what, t) in cutters() {
        let (cut, _) = shaped(&t);
        for style in [RotaryLinkStyle::Lift, STYLES[0], STYLES[1]] {
            let mut p = params(&t, Some(1.0));
            (p.clearance, p.link_style) = (BLANK_R + cut.radius, style);
            let ax = stated_axis();
            let c = AxisControl::default();
            let one = rotary_flow_shaped(&chains, &facets, &ax, &p, &c, (&cut, NONE)).expect("one level");
            // One level of a ladder, and one under a user clearance that
            // the stock's own link cylinder stands over.
            let ladder = Ladder { stepdown: 20.0, max_passes: None };
            let down = |p: &_| rotary_flow_shaped_ladder(&chains, &facets, Some(&stock), &ax, p, &c, (&ladder, &[]), (&cut, NONE)).expect("a ladder");
            let deep = down(&p);
            let mut low = p;
            low.clearance = 11.0;
            let low = down(&low);
            for (how, path) in [("no stepdown", one), ("one level", deep), ("low clearance", low)] {
                let near = nearest_rapid(&path, cut.radius, cut.corner);
                assert!(near >= BLANK_R - 1e-6, "{what}, {style:?}, {how}: a rapid stands {:.4} mm inside the blank", BLANK_R - near);
                assert!(path.notes.iter().any(|n| n.contains("mm higher")), "{what}, {style:?}, {how}: {:?}", path.notes);
            }
        }
    }
}

/// A round part poses on the radial: nothing is raised, and nothing says so.
#[test]
fn a_part_with_no_flat_keeps_the_stated_cylinders() {
    let (chains, facets) = crate::flat_spiral::oval_bar();
    for (what, t) in cutters() {
        let path = crate::flat_spiral::styled(&t, RotaryLinkStyle::Lift, &chains, &facets).expect("planned");
        assert!(!path.notes.iter().any(|n| n.contains("mm higher")), "{what}: {:?}", path.notes);
    }
}

/// The note on the foil at the rim stands exactly where the last level
/// tilts off a level above it: a stepdown of several levels over a flat.
/// Not on one level, not on a round part, not for a ball.
#[test]
fn the_foil_at_the_rim_is_said_only_for_a_stepdown_over_a_flat() {
    let st: &dyn Fn(f64, usize) -> Point3 = &stadium;
    let n = 2 * (ARC + 1);
    let flat = (vec![loop_at(n, 3.0, st), loop_at(n, 9.0, st)], bar(n, &[0.0, 3.0, 9.0, 12.0], st));
    let round = crate::flat_spiral::oval_bar();
    let (ax, c) = (stated_axis(), AxisControl::default());
    let said = |notes: &[String]| notes.iter().filter(|n| n.contains("more than one stepdown") && n.contains("0.05 mm wide")).count();
    // The flatted bar reaches 14 mm, the oval bar stays in a blank of 9.
    let (wide, slim) = (prism(180, 15.0, 0.0, 12.0), prism(180, 9.0, 0.0, 12.0));
    for (what, t) in cutters() {
        let (cut, _) = shaped(&t);
        for style in [RotaryLinkStyle::Lift, STYLES[0], STYLES[1]] {
            let mut p = params(&t, Some(1.0));
            (p.clearance, p.link_style) = (20.0, style);
            for (part, (chains, facets), stock, step, want) in [("flat", &flat, &wide, 2.0, 1), ("flat, one level", &flat, &wide, 20.0, 0), ("round", &round, &slim, 1.0, 0)] {
                let ladder = Ladder { stepdown: step, max_passes: None };
                let path = rotary_flow_shaped_ladder(chains, facets, Some(stock), &ax, &p, &c, (&ladder, &[]), (&cut, NONE)).expect("a ladder");
                assert_eq!(said(&path.notes), want, "{what}, {style:?}, {part}: {:?}", path.notes);
            }
            let one = rotary_flow_shaped(&flat.0, &flat.1, &ax, &p, &c, (&cut, NONE)).expect("one level");
            assert_eq!(said(&one.notes), 0, "{what}, {style:?}, no stepdown: {:?}", one.notes);
        }
    }
    let ball = ball(3.0);
    let mut p = params(&ball, Some(1.0));
    p.clearance = 20.0;
    let lv = rotary_flow_levels(&flat.0, &flat.1, Some(&wide), &ax, &p, &c, 0.0, &Ladder { stepdown: 2.0, max_passes: None }).expect("the ball's levels");
    assert!(lv.cut.len() > 1, "control: the ball has several levels");
    assert_eq!(said(&lv.notes), 0, "the ball: {:?}", lv.notes);
}

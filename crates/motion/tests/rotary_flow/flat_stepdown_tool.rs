//! #8246: Rotary Flow's radial stepdown with a flat end mill and a bull
//! nose, on the oval (two-lobed) bar of #7523 slice 2 in a round blank of
//! radius 9, stepdown 1 mm, with the Lift link style and each spiral
//! style.
//!
//! The ball plans the ladder; each level is seated for the real cutter,
//! a level held outside a floor against the part and a prism that holds
//! that floor inside it. The pins:
//! - every level generates, the ladder has the levels the 4 mm from the
//!   blank to the bar's narrow side need, and the last level rests on the
//!   part;
//! - no level cuts under its own floor - so never as deep as the level
//!   after it: the tip, read along every move (this file's own reading),
//!   never stands under the floor by more than the seat's proved depth;
//!   the ball's own levels go under it by more than twice that;
//! - the joined program generates and keeps a spiral level down;
//! - the suite's oracle (`flat_tool_oracle`, none of the kernel's code)
//!   reads the joined program within the proof against the part, and
//!   each level against its floor cylinder (heavy lane).
//!
//! Provenance: our own fixtures (the oval bar of `flat_tool`, a round
//! blank).
//! Gate map (#8246): covers camcraft_motion::multiaxis
//! (rotary_flow_shaped_ladder, rotary_flow_shaped, rotary_parallel_shaped).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow_levels, rotary_flow_shaped_ladder, rotary_flow_shaped_levels, AxisControl, Ladder, Levels, RotaryFlowParams, RotaryLinkStyle};
use camcraft_motion::tools::Tool;

use crate::fixture::*;
use crate::flat_spiral::{cutters, lifts_inside, oval_bar, STYLES};
use crate::flat_tool::{bar, loop_at, proved, shaped, stadium, ARC, NONE, PROVED, STEP};
use crate::flat_tool_oracle::read;

const BLANK_R: f64 = 9.0;
const LADDER: Ladder = Ladder { stepdown: 1.0, max_passes: None };

fn blank() -> Vec<Triangle> {
    prism(180, BLANK_R, 0.0, 12.0)
}

fn styled(t: &Tool, style: RotaryLinkStyle) -> RotaryFlowParams<'_> {
    let mut p = params(t, Some(1.0));
    (p.clearance, p.link_style) = (16.0, style);
    p
}

fn levels(t: &Tool, style: RotaryLinkStyle) -> Levels {
    let (chains, facets) = oval_bar();
    let (cut, _) = shaped(t);
    rotary_flow_shaped_levels(&chains, &facets, Some(&blank()), &stated_axis(), &styled(t, style), &AxisControl::default(), (&LADDER, &[]), (&cut, NONE))
        .unwrap_or_else(|e| panic!("{style:?}: the levels are seated and proved: {e}"))
}

fn ladder(t: &Tool, style: RotaryLinkStyle) -> Toolpath {
    let (chains, facets) = oval_bar();
    let (cut, _) = shaped(t);
    rotary_flow_shaped_ladder(&chains, &facets, Some(&blank()), &stated_axis(), &styled(t, style), &AxisControl::default(), (&LADDER, &[]), (&cut, NONE))
        .unwrap_or_else(|e| panic!("{style:?}: the ladder is seated and proved: {e}"))
}

/// The lowest radius the tip reaches along the cutting moves of `path`,
/// read at sixteen points of each straight move.
fn lowest_tip(path: &Toolpath) -> f64 {
    let r = |q: Point3| cyl(q).1;
    path.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .flat_map(|m| (0..=16).map(move |k| {
            let u = k as f64 / 16.0;
            p3(m.from.x + (m.to.x - m.from.x) * u, m.from.y + (m.to.y - m.from.y) * u, m.from.z + (m.to.z - m.from.z) * u)
        }))
        .map(r)
        .fold(f64::INFINITY, f64::min)
}

fn all_styles() -> [RotaryLinkStyle; 3] {
    [RotaryLinkStyle::Lift, STYLES[0], STYLES[1]]
}

#[test]
fn a_flat_end_mill_and_a_bull_nose_step_down_the_oval_bar_never_under_a_floor() {
    for (what, t) in cutters() {
        for style in all_styles() {
            let lv = levels(&t, style);
            assert!(lv.cut.len() >= 4, "{what}, {style:?}: {} levels for 4 mm at a 1 mm stepdown", lv.cut.len());
            assert_eq!(lv.cut.last().map(|(f, _)| *f), Some(None), "{what}, {style:?}: the last level is the finishing plan");
            let mut floors = Vec::new();
            for (floor, path) in &lv.cut {
                assert!(path.moves.iter().all(|m| m.arc.is_none()), "{what}, {style:?}: chords only");
                let low = lowest_tip(path);
                match *floor {
                    Some(f) => {
                        assert!(low >= f - PROVED, "{what}, {style:?}: the level held outside {f} takes the tip to {low:.5}");
                        floors.push(f);
                    }
                    None => assert!(low < 5.0 + 0.05, "{what}, {style:?}: the last level reaches the bar's narrow side ({low:.4})"),
                }
            }
            assert!(floors.windows(2).all(|w| w[1] < w[0] - 0.5), "{what}, {style:?}: each level holds deeper than the one above: {floors:?}");
        }
    }
}

/// The seat is what holds the flat tool over a floor: the ball's own
/// levels take its tip under it by more than twice the proved depth
/// (0.0084 mm here, read on this fixture).
#[test]
fn the_ball_levels_take_the_tip_under_their_floors() {
    let (chains, facets) = oval_bar();
    let b = ball(3.0);
    let lv = rotary_flow_levels(&chains, &facets, Some(&blank()), &stated_axis(), &styled(&b, RotaryLinkStyle::Lift), &AxisControl::default(), 0.0, &LADDER).expect("the ball's levels");
    let under = lv.cut.iter().filter_map(|(f, p)| f.map(|f| f - lowest_tip(p))).fold(0.0, f64::max);
    assert!(under > 2.0 * PROVED, "the ball's tips go only {under:.5} under a floor");
}

#[test]
fn the_joined_ladder_generates_and_a_spiral_stays_down_inside_each_level() {
    for (what, t) in cutters() {
        let lift = ladder(&t, RotaryLinkStyle::Lift);
        for style in STYLES {
            let path = ladder(&t, style);
            assert!(path.notes.iter().any(|n| n.contains("Rotary Flow: cut with")), "{what}, {style:?}: {:?}", path.notes);
            assert!(lifts_inside(&path) < lifts_inside(&lift), "{what}, {style:?}: {} retracts, Lift {}", lifts_inside(&path), lifts_inside(&lift));
        }
    }
}

/// The inscribed n-gon prism of the floor `f`: wholly inside the floor
/// cylinder, so a cutter clear of the cylinder is clear of it.
fn floor_inside(f: f64) -> Vec<Triangle> {
    prism(4096, f, -4.0, 16.0)
}

#[test]
#[ignore = "heavy lane: release --ignored (the gouge oracle reads every move of every level against every facet near it, minutes in debug)"]
fn the_stepdown_is_within_the_proof_on_the_part_and_on_every_floor() {
    let (_, facets) = oval_bar();
    for (what, t) in cutters() {
        let (_, cut) = shaped(&t);
        for style in all_styles() {
            proved(&format!("{what}, {style:?}, the joined ladder"), read(&ladder(&t, style), &facets, &cut, STEP));
            for (k, (floor, path)) in levels(&t, style).cut.iter().enumerate() {
                let Some(f) = *floor else { continue };
                let r = read(path, &floor_inside(f), &cut, STEP);
                assert!(r.cut <= PROVED, "{what}, {style:?}: level {} goes {:.5} under its floor {f} at move {}", k + 1, r.cut, r.at);
            }
        }
    }
}

/// Over the flatted bar each level is seated under its own law: a floor
/// level on the station radials, the last level square to each flat (a
/// seat under the other law refuses "a cut pose off the radial"), and a
/// turn of the joined program that ends on the letters' pole stops 1e-8 rad
/// short of it (#8554), and a move that does not travel turns the rest.
#[test]
fn a_stepdown_over_the_flatted_bar_seats_each_level_under_its_own_law() {
    let st: &dyn Fn(f64, usize) -> Point3 = &stadium;
    let n = 2 * (ARC + 1);
    let (chains, facets) = (vec![loop_at(n, 3.0, st), loop_at(n, 9.0, st)], bar(n, &[0.0, 3.0, 9.0, 12.0], st));
    let stock = prism(180, 15.0, 0.0, 12.0);
    let ladder = Ladder { stepdown: 3.0, max_passes: None };
    for (what, t) in cutters() {
        let (cut, _) = shaped(&t);
        let p = styled(&t, RotaryLinkStyle::Lift);
        let path = rotary_flow_shaped_ladder(&chains, &facets, Some(&stock), &stated_axis(), &p, &AxisControl::default(), (&ladder, &[]), (&cut, NONE))
            .unwrap_or_else(|e| panic!("{what}: the flatted bar's ladder: {e}"));
        let pose = |m: &camcraft_motion::cl::Move| m.axis.map(|a| p3(a[0], a[1], a[2])).expect("posed");
        let ang = |a: Point3, b: Point3| a.cross(b).dot(a.cross(b)).sqrt().atan2(a.dot(b));
        let flips = path.moves.windows(2).filter(|w| w[1].from == w[1].to && pose(&w[1]).y.abs() > 1.0 - 1e-9 && (0.9e-8..1.1e-8).contains(&ang(pose(&w[0]), pose(&w[1])))).count();
        assert!(flips > 0, "{what}: a turn onto the letters' pole is cut there");
    }
}

/// Each option the seat does not prove is refused by name on the
/// stepdown too, before any level is planned.
#[test]
fn the_stepdown_refuses_what_the_seat_does_not_prove_by_name() {
    let (chains, facets) = oval_bar();
    for (what, t) in cutters() {
        let (cut, _) = shaped(&t);
        let mut p = styled(&t, RotaryLinkStyle::Spiral);
        p.lateral_shift = 0.5;
        let e = rotary_flow_shaped_ladder(&chains, &facets, Some(&blank()), &stated_axis(), &p, &AxisControl::default(), (&LADDER, &[]), (&cut, NONE))
            .map(|p| p.moves.len())
            .expect_err("refused")
            .to_string();
        assert!(e.contains(": a lateral shift") && e.contains("is not proved for a flat or bull-nose tool yet"), "{what}: {e}");
    }
}

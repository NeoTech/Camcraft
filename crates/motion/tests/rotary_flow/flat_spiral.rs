//! #8246: Rotary Flow's spiral link styles with a flat end mill and a
//! bull nose, on the oval (two-lobed) bar of #7523 slice 2.
//!
//! The ball plans the spiral (its ramps, and on a full band the one
//! continuous curve); every point it states is seated for the real
//! cutter by the same seat as the Lift passes, every move between seated
//! points proved by it. The pins, per style and per cutter:
//! - the program generates, states chords only (the seat proves no arc),
//!   and keeps the cutter down between passes: no retract inside the
//!   band;
//! - the suite's own oracle (`flat_tool_oracle`, none of the kernel's
//!   code) reads no cut deeper than the seat's proof and no rapid in the
//!   part (heavy lane).
//!
//! Provenance: our own fixtures (the oval bar of `flat_tool`).
//! Gate map (#8246): covers camcraft_motion::multiaxis
//! (rotary_flow_shaped, rotary_parallel_shaped).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{rotary_flow_shaped, AxisControl, RotaryLinkStyle};
use camcraft_motion::tools::Tool;

use crate::fixture::*;
use crate::flat_tool::{bar, loop_at, oval, proved, shaped, tool, NONE, STEP};
use crate::flat_tool_oracle::read;

pub(crate) const STYLES: [RotaryLinkStyle; 2] = [RotaryLinkStyle::Spiral, RotaryLinkStyle::SpiralLap];

/// The oval bar and the two loops that bound its band.
pub(crate) fn oval_bar() -> (Vec<Vec<Point3>>, Vec<Triangle>) {
    let at: &dyn Fn(f64, usize) -> Point3 = &oval;
    (vec![loop_at(96, 3.0, at), loop_at(96, 9.0, at)], bar(96, &[0.0, 3.0, 9.0, 12.0], at))
}

/// The flat end mill and the bull nose of `flat_tool`.
pub(crate) fn cutters() -> [(&'static str, Tool); 2] {
    [("flat", tool(0.0, 3.0, 30.0)), ("bull nose", tool(0.5, 3.0, 30.0))]
}

/// The seated program of `t` with the link style `style`.
pub(crate) fn styled(t: &Tool, style: RotaryLinkStyle, chains: &[Vec<Point3>], facets: &[Triangle]) -> Result<Toolpath, GenError> {
    let mut p = params(t, Some(1.0));
    (p.clearance, p.link_style) = (16.0, style);
    let (cut, _) = shaped(t);
    rotary_flow_shaped(chains, facets, &stated_axis(), &p, &AxisControl::default(), (&cut, NONE))
}

/// The retracts between the first cut and the last: a Lift program
/// leaves the part at every pass, a spiral does not.
pub(crate) fn lifts_inside(path: &Toolpath) -> usize {
    let cuts: Vec<usize> = path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Feed).map(|(i, _)| i).collect();
    let (Some(&a), Some(&b)) = (cuts.first(), cuts.last()) else { return 0 };
    path.moves[a..b].iter().filter(|m| m.kind == MoveKind::Rapid).count()
}

#[test]
fn each_spiral_style_generates_with_a_flat_end_mill_and_a_bull_nose_and_stays_down() {
    let (chains, facets) = oval_bar();
    for (what, t) in cutters() {
        let lift = styled(&t, RotaryLinkStyle::Lift, &chains, &facets).unwrap_or_else(|e| panic!("{what}, Lift: {e}"));
        assert!(lifts_inside(&lift) >= 4, "{what}: the Lift program retracts at each pass ({})", lifts_inside(&lift));
        for style in STYLES {
            let path = styled(&t, style, &chains, &facets).unwrap_or_else(|e| panic!("{what}, {style:?}: the spiral is seated and proved: {e}"));
            assert!(path.moves.iter().all(|m| m.arc.is_none()), "{what}, {style:?}: a seated program states chords only");
            assert_eq!(lifts_inside(&path), 0, "{what}, {style:?}: the spiral keeps the cutter down between passes");
            assert!(path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count() > 100, "{what}, {style:?}: the band is cut");
            assert!(path.notes.iter().any(|n| n.contains("Rotary Flow: cut with")), "{what}, {style:?}: {:?}", path.notes);
        }
    }
}

#[test]
#[ignore = "heavy lane: release --ignored (the gouge oracle reads every move of the program against every facet near it, minutes in debug)"]
fn each_spiral_style_with_a_flat_end_mill_and_a_bull_nose_is_within_the_proof_on_the_oval_bar() {
    let (chains, facets) = oval_bar();
    for (what, t) in cutters() {
        let (_, cut) = shaped(&t);
        for style in STYLES {
            let path = styled(&t, style, &chains, &facets).unwrap_or_else(|e| panic!("{what}, {style:?}: {e}"));
            proved(&format!("oval bar, {what}, {style:?}"), read(&path, &facets, &cut, STEP));
        }
    }
}

/// What the seat cannot carry is still refused by name, never emitted:
/// the oval bar turned about Y, where every turn of the flat or
/// bull-nose cutter's pose wraps the controller's `B` through 180
/// degrees (`rotary_flow_letters`), with each spiral style, alone and
/// under a stepdown.
#[test]
fn a_spiral_the_letters_cannot_follow_is_refused_by_name() {
    let (chains, facets) = oval_bar();
    // (x, y, z) -> (x, z, -y): the bar's axis onto world Y.
    let about_y = |q: Point3| p3(q.x, q.z, -q.y);
    let chains: Vec<Vec<Point3>> = chains.iter().map(|c| c.iter().map(|&q| about_y(q)).collect()).collect();
    let facets: Vec<Triangle> = facets.iter().map(|t| Triangle::new(about_y(t.a), about_y(t.b), about_y(t.c))).collect();
    let stock: Vec<Triangle> = prism(180, 9.0, 0.0, 12.0).iter().map(|t| Triangle::new(about_y(t.a), about_y(t.b), about_y(t.c))).collect();
    let ax = camcraft_motion::multiaxis::axis::Axis { origin: Point3::ZERO, dir: p3(0.0, 1.0, 0.0) };
    let ladder = camcraft_motion::multiaxis::Ladder { stepdown: 1.0, max_passes: None };
    for (what, t) in cutters() {
        let (cut, _) = shaped(&t);
        for style in STYLES {
            let mut p = params(&t, Some(1.0));
            (p.clearance, p.link_style) = (16.0, style);
            let one = rotary_flow_shaped(&chains, &facets, &ax, &p, &AxisControl::default(), (&cut, NONE));
            let down = camcraft_motion::multiaxis::rotary_flow_shaped_ladder(&chains, &facets, Some(&stock), &ax, &p, &AxisControl::default(), (&ladder, &[]), (&cut, NONE));
            for (how, r) in [("one level", one), ("a stepdown", down)] {
                let e = r.map(|p| p.moves.len()).expect_err("refused").to_string();
                assert!(e.contains("Rotary Flow: move") && e.contains("B wraps through 180 degrees"), "{what}, {style:?}, {how}: {e}");
            }
        }
    }
}

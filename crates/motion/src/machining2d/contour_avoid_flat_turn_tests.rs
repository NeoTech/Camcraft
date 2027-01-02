//! Pins of `contour_avoid_flat_turn` (#8658, #8807) on paths made by hand.
//! Provenance: our own test; no vendor material.

use super::super::super::contour::{Lead, Side};
use super::*;
use crate::entry::{Entry3D, helix_about};
use crate::links::Links;
use camcraft_sim::verify::{AvoidSpec, ToolGeom};
use flat_turns::FlatTurns;

/// Tool radius 3 mm, stepdown 4 mm, the stock's top at Z0.
fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 5.0,
        top_z: 0.0,
        bottom_z: -12.0,
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Helix,
        helix_radius: 5.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// A flat end mill with flutes of 40 mm, a shank as wide, and a holder of 14 mm radius.
fn tool() -> Cutter {
    Cutter::flat(&ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 40.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 14.0, holder_len: 20.0 })
}

/// [`fly_flat`] in a run of a job. True where the run says that it made or noted a turn.
fn fly(b: &mut PathBuilder, at: &[usize], cutter: &Cutter, notes: &mut Vec<String>) -> bool {
    let (spec, turns) = (AvoidSpec { items: vec![], cutter: *cutter, clearance: 1.0 }, FlatTurns::default());
    let mut without = b.clone();
    fly_flat(&mut without, at, &params(), FlatTurns::none().beside(&spec), &mut Vec::new());
    assert_eq!(without.moves(), b.moves(), "no turn in a run without them");
    fly_flat(b, at, &params(), turns.beside(&spec), notes);
    turns.any()
}

const OUT: Point2 = Point2 { x: 12.0, y: 0.0 };
const THROUGH: Point2 = Point2 { x: -12.0, y: 1.0 };

/// One pass: a turn of a helix, radius 5 mm about (0, `y`), from `z0`
/// onto `z`, then a link to `to`. Returns its landing.
fn pass(b: &mut PathBuilder, y: f64, (z0, z): (f64, f64), to: Point2) -> Option<usize> {
    let (n0, start) = (b.moves_len(), Point2::new(5.0, y));
    b.push(MoveKind::Rapid, Point3::new(b.at().x, b.at().y, 15.0), None);
    b.push(MoveKind::Rapid, Point3::new(start.x, start.y, 15.0), None);
    b.push(MoveKind::Rapid, Point3::new(start.x, start.y, z0), None);
    helix_about(b, start, Point2::new(0.0, y), z0, z, 1.0, 200.0, true);
    b.push(MoveKind::Feed, Point3::new(to.x, to.y, z), Some(200.0));
    assert_eq!(landing(b, n0, z - 1.0), None, "no helix lands on another plane");
    landing(b, n0, z)
}

/// The path of the passes `(z0, z, link)` and its landings. A last helix goes down on
/// the same orbit from the last plane, as that of a next level does.
fn path(passes: &[(f64, f64, Point2)]) -> (PathBuilder, Vec<usize>) {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 15.0));
    let at = passes.iter().filter_map(|&(z0, z, to)| pass(&mut b, 0.0, (z0, z), to)).collect();
    if let Some(&(_, z, _)) = passes.last() {
        pass(&mut b, 0.0, (z, z - 4.0), OUT);
    }
    (b, at)
}

#[test]
fn a_turn_goes_in_at_each_landing_and_says_nothing() {
    let (mut b, at) = path(&[(0.0, -4.0, OUT), (-4.0, -8.0, OUT)]);
    let (before, mut notes) = (b.moves().to_vec(), Vec::new());
    assert!(fly(&mut b, &at, &tool(), &mut notes));
    assert_eq!((at.len(), b.moves_len(), notes.len()), (2, before.len() + 4, 0));
    for (n, z) in [(0, -4.0), (1, -8.0)] {
        let k = at[n] + 2 * n;
        let (d, far) = (Point3::new(5.0, 0.0, z), Point3::new(-5.0, 0.0, z));
        assert_eq!([b.moves()[k].to, b.moves()[k + 1].to, b.moves()[k + 2].to], [d, far, d]);
    }
}

/// The link of the first pass runs through its orbit, so that pass keeps
/// no turn. A turn of the second one would then cut up to 7 mm, through
/// the slope that the first helix left.
#[test]
fn no_turn_cuts_through_the_slope_of_a_pass_that_kept_none() {
    let (mut b, at) = path(&[(0.0, -4.0, THROUGH), (-1.0, -8.0, OUT)]);
    let before = b.moves().to_vec();
    assert!(!fly(&mut b, &at, &tool(), &mut Vec::new()));
    assert_eq!((at.len(), b.moves()), (2, &before[..]));
}

/// The same helices, and the first pass keeps its turn: its floor is flat, so
/// the turn of the second one cuts one stepdown and stays too.
#[test]
fn a_turn_that_stays_is_the_floor_of_the_next_one() {
    let (mut b, at) = path(&[(0.0, -4.0, OUT), (-1.0, -8.0, OUT)]);
    let n = b.moves_len();
    assert!(fly(&mut b, &at, &tool(), &mut Vec::new()));
    assert_eq!((at.len(), b.moves_len()), (2, n + 4));
}

/// A later level's extra passes come back to the plane of this one.
#[test]
fn a_turn_that_a_later_feed_crosses_is_left_out() {
    let (mut b, at) = path(&[(0.0, -4.0, OUT)]);
    for (kind, x, z) in [(MoveKind::Rapid, 12.0, 15.0), (MoveKind::Rapid, -12.0, 15.0), (MoveKind::Rapid, -12.0, -4.0), (MoveKind::Feed, 12.0, -4.0)] {
        b.push(kind, Point3::new(x, if x < 0.0 { 1.0 } else { b.at().y }, z), Some(200.0));
    }
    let before = b.moves().to_vec();
    assert!(!fly(&mut b, &at, &tool(), &mut Vec::new()));
    assert_eq!((at.len(), b.moves()), (1, &before[..]));
}

/// The link of the first pass runs through its orbit, so that pass keeps
/// no turn. The orbit of the second one, on the same plane, crosses only
/// the turn that is not there: it keeps its own.
#[test]
fn a_turn_that_was_left_out_leaves_out_no_other() {
    let (mut b, mut at) = path(&[(0.0, -4.0, THROUGH)]);
    at.extend(pass(&mut b, 8.0, (0.0, -4.0), Point2::new(12.0, 8.0)));
    pass(&mut b, 8.0, (-4.0, -8.0), Point2::new(12.0, 8.0));
    let (before, k) = (b.moves().to_vec(), at[1]);
    assert!(fly(&mut b, &at, &tool(), &mut Vec::new()));
    assert_eq!((b.moves_len(), &b.moves()[..=k]), (before.len() + 2, &before[..=k]));
    assert_eq!([b.moves()[k + 1].to, b.moves()[k + 2].to], [Point3::new(-5.0, 8.0, -4.0), Point3::new(5.0, 8.0, -4.0)]);
}

/// The pose said after the landing is not the one the helix holds, so
/// the builder refuses the turn: the path stays, and the notes say it.
#[test]
fn a_turn_the_builder_refuses_leaves_the_path_and_is_said() {
    let (mut b, at) = path(&[(0.0, -4.0, OUT)]);
    let (before, mut notes) = (b.moves().to_vec(), Vec::new());
    b.set_axis(Some([0.0, 0.0, 1.0]));
    assert!(fly(&mut b, &at, &tool(), &mut notes));
    assert_eq!(b.moves(), &before[..]);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("the flat turn of the helix onto Z -4.000 at (5.000, 0.000) could not go in"), "{}", notes[0]);
}

/// How many turns stay of a pass onto Z-4, with a helix from `z0` to `z` after it on the
/// orbit moved by `dy`, for `cutter`.
fn with_next(dy: f64, z: (f64, f64), cutter: &Cutter) -> usize {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 15.0));
    let at = Vec::from_iter(pass(&mut b, 0.0, (0.0, -4.0), OUT));
    pass(&mut b, dy, z, Point2::new(12.0, dy));
    let before = b.moves().to_vec();
    let made = fly(&mut b, &at, cutter, &mut Vec::new());
    assert_eq!(made, b.moves_len() > before.len());
    assert_eq!(b.moves().iter().filter(|m| !before.contains(m)).count(), b.moves_len() - before.len(), "main's moves stay");
    (b.moves_len() - before.len()) / 2
}

/// #8807: a clamp that the planner does not know stood between the turn and main's
/// helix. The turn stays only where main flies all of its orbit at Z-4 or under it too.
#[test]
fn a_turn_stays_only_where_main_flies_the_orbit_under_it_too() {
    assert_eq!(with_next(0.0, (-4.0, -8.0), &tool()), 1, "from the plane of the turn down");
    assert_eq!(with_next(0.0, (-5.0, -8.0), &tool()), 1, "from a lower plane down");
    assert_eq!(with_next(0.0, (-3.9, -8.0), &tool()), 0, "over the turn for a part of the orbit");
    assert_eq!(with_next(0.001, (-4.0, -8.0), &tool()), 0, "beside the orbit");
    assert_eq!(with_next(0.0, (15.0, 0.0), &tool()), 0, "nothing under the turn");
}

/// The flutes stand out over a thinner shank. With main's flights farther apart than the
/// flutes are long, the flutes of the turn go where only the shank goes on main's path.
#[test]
fn a_turn_stays_out_where_the_flutes_are_shorter_than_the_step_between_the_flights() {
    let thin = |flute_len: f64| Cutter { flute_len, shank_radius: 2.0, ..tool() };
    let next = (-4.0, -8.0);
    assert_eq!([thin(8.0), thin(7.9)].map(|c| with_next(0.0, next, &c)), [1, 0]);
    assert_eq!(with_next(0.0, next, &Cutter { flute_len: 7.9, ..tool() }), 1, "a shank as wide as the flutes");
    let over = |z0: f64| {
        let (mut b, at) = path(&[(z0, -4.0, OUT)]);
        let n = b.moves_len();
        let _ = fly(&mut b, &at, &thin(8.0), &mut Vec::new());
        b.moves_len() - n
    };
    assert_eq!([over(0.0), over(0.5)], [2, 0], "the helix that lands starts too far over the turn");
}

/// The arcs must close the circle, whichever way they go and wherever the first starts.
#[test]
fn arcs_go_all_round_only_without_a_gap() {
    let c = Point2::new(1.0, 2.0);
    let arc = |from: f64, to: f64| {
        let at = |a: f64| Point3::new(c.x + 5.0 * a.to_radians().cos(), c.y + 5.0 * a.to_radians().sin(), 0.0);
        let mut b = PathBuilder::new(at(from));
        b.push_arc(MoveKind::Feed, at(to), Some(200.0), c, to > from);
        b.moves()[0]
    };
    let round = |arcs: &[(f64, f64)]| all_round(arcs.iter().map(|&(a, b)| arc(a, b)).collect::<Vec<_>>().iter(), c, 1e-4);
    assert!(round(&[(100.0, 250.0), (250.0, 460.0)]), "over the start of the circle");
    assert!(round(&[(460.0, 250.0), (250.0, 100.0)]), "the other way");
    assert!(round(&[(10.0, 200.0), (200.0, 90.0), (190.0, 371.0)]), "one over the other");
    assert!(round(&[(360.0, 100.0), (100.0, -60.0)]), "the other way, one over the other");
    assert!(!round(&[(100.0, 250.0), (251.0, 460.0)]) && !round(&[(0.0, 359.0)]) && !round(&[]), "a gap");
}

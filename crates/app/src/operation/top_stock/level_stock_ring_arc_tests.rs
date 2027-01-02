//! #9276: pins of the two reads of the second plan. A ring arc that goes
//! back to the lines of its vertices is read as the arc of `main`, in the
//! box and along the sweep. The second plan is a real 2D Offset; the first
//! plan and the one standing cell are set by hand, because the first plan
//! of the same Offset has the same rings and reads that cell before.
//! Provenance: our own fixture, the pocket between two flat hollow walls of
//! `pocket2d_ring_arc_readers`.

use super::*;
use crate::machining2d::ring_arc_twin::watched;
use crate::machining2d::{CornerRelief, PassStart, PocketParams, PocketStrategy, StartSide, offset_picked_on};
use crate::machining3d::{Entry3D, LevelSeam};

/// The radius of the tool.
const R: f64 = 1.5;
/// The side of a grid cell.
const CELL: f64 = 0.5;

/// The upper side of the pocket, from its right end to its middle.
const LENS: [(f64, f64); 9] = [
    (10.311473, 0.0), (9.08004, 0.48653), (7.825758, 0.910693), (6.551783, 1.271423), (5.261321, 1.567812),
    (3.957619, 1.799113), (2.643959, 1.964746), (1.323645, 2.064292), (0.0, 2.097502),
];

/// The 2D Offset in that pocket. Its flat arcs go back to lines.
fn offset() -> Toolpath {
    let mut upper: Vec<Point2> = LENS.iter().map(|&(x, y)| Point2::new(x, y)).collect();
    upper.extend(LENS[1..8].iter().rev().map(|&(x, y)| Point2::new(-x, y)));
    let lower: Vec<Point2> = upper.iter().map(|p| Point2::new(-p.x, -p.y)).collect();
    upper.extend(lower);
    let region = Region::new(vec![Loop::new(upper).expect("a loop")]).expect("a region");
    let p = PocketParams {
        tool_diameter: 2.0 * R, stepover: 1.44, stock_to_leave: 0.0, clearance_z: 60.0,
        top_z: 36.5, bottom_z: 35.5, stepdown: 2.0, feed: 1000.0, plunge_feed: 300.0,
        climb: false, strategy: PocketStrategy::Waterline, retract_z: Some(50.0),
        entry: Entry3D::Plunge, helix_radius: 0.5, optimal_load: 0.25,
        blend_turns: false, blend_radius: None, links: crate::links::Links::PLANAR,
    };
    let (side, seam) = (StartSide::from(PassStart::Auto), LevelSeam::default());
    offset_picked_on(&region, &p, None, &CornerRelief::default(), &side, &seam).expect("the offset")
}

/// Whether the replan `again` after a short first plan is kept, with the
/// notes: all is cut to Z36.5, but one cell with its centre at `spot`
/// stands at Z47.
fn kept(again: &Toolpath, spot: Point2, along: bool) -> (bool, Vec<String>) {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 47.0)).facets.to_vec();
    let (x, y) = (spot.x - 80.5 * CELL, spot.y - 80.5 * CELL);
    let mut g = crate::stock_sim::Dexel::block(x, y, x + 161.0 * CELL, y + 161.0 * CELL, 36.5, CELL).expect("grid");
    let k = g.col(spot).expect("a cell");
    g.set(k, 47.0);
    let mut prior = PriorCell::of_grids(Some(g), None);
    let ls = LevelStock {
        upright: true, boxed: true, declared: Some(&stock), part: &stock, analytic: true,
        top: Some(36.5), tool_r: R, doubt: None, along,
    };
    let mut notes = Vec::new();
    let got = ls.reread(&mut prior, &mut notes, Some(47.0), &feed_to(1.0), |st, _| {
        assert_eq!(st.stock_top, Some(36.5), "the first plan reads cut stock");
        Ok::<_, ()>(again.clone())
    }, |p| p);
    (got.expect("plans").is_some(), notes)
}

/// The path of `main` for `path`, and its arc with the largest bow that
/// `path` has lines for: the middle of the arc, the direction from the
/// centre to it, and the bow over the lines there.
fn flat_arc(path: &Toolpath) -> (Toolpath, Point2, Point2, f64) {
    let main = main_of(path).into_owned();
    let gap = |p: Point2| {
        let to = |m: &Move| {
            let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
            let t = (((p.x - m.from.x) * dx + (p.y - m.from.y) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
            (p.x - m.from.x - t * dx).hypot(p.y - m.from.y - t * dy)
        };
        path.moves.iter().filter(|m| m.arc.is_none()).map(to).fold(f64::INFINITY, f64::min)
    };
    let mut best: Option<(Point2, Point2, f64)> = None;
    for mv in main.moves.iter().filter(|m| m.arc.is_some() && !path.moves.contains(m)) {
        let c = mv.arc.expect("an arc").center;
        for (a, b) in mv.chords(1e-4) {
            let (dx, dy) = ((a.x + b.x) * 0.5 - c.x, (a.y + b.y) * 0.5 - c.y);
            let (n, rad) = (Point2::new(dx / dx.hypot(dy), dy / dx.hypot(dy)), (mv.from.x - c.x).hypot(mv.from.y - c.y));
            let at = Point2::new(c.x + n.x * rad, c.y + n.y * rad);
            if best.is_none_or(|(.., bow)| gap(at) > bow) {
                best = Some((at, n, gap(at)));
            }
        }
    }
    let (at, n, bow) = best.expect("control: an arc of main has lines in its place");
    (main, at, n, bow)
}

/// The full circle of a flat arc reaches far past the pocket. Stock that
/// stands in the box of the arcs, and not in the box of the lines, refuses
/// the second plan as it does on `main`.
#[test]
fn the_box_of_a_replan_is_the_one_of_main() {
    watched(|| {
        let again = offset();
        let (main, ..) = flat_arc(&again);
        let (_, hi) = swept_bounds(&main, R).expect("bounds");
        let (_, low) = swept_bounds(&again, R).expect("bounds");
        assert!(hi.y > low.y + 10.0, "control: {hi:?} and {low:?}");
        let spot = Point2::new(0.0, (hi.y + low.y) * 0.5);
        let (stays, notes) = kept(&again, spot, false);
        assert_eq!((stays, notes.len()), (false, 1), "{notes:?}");
        assert!(notes[0].contains("reaches standing stock"), "{notes:?}");
        assert_eq!(kept(&again, spot, true), (true, Vec::new()), "control: it is not on the path");
    });
}

/// Stock at the edge of the sweep, that the bow of a ring arc meets and the
/// lines do not, refuses the second plan as it does on `main`.
#[test]
fn the_sweep_of_a_replan_is_the_one_of_main() {
    watched(|| {
        let again = offset();
        let (_, at, n, bow) = flat_arc(&again);
        assert!(bow > 0.001, "control: a bow of {bow}");
        // A cell counts within one cell diagonal of the sweep.
        let spot = |past: f64| {
            let reach = R + CELL * std::f64::consts::SQRT_2 + past;
            Point2::new(at.x + n.x * reach, at.y + n.y * reach)
        };
        let (stays, notes) = kept(&again, spot(-0.5 * bow), true);
        assert_eq!((stays, notes.len()), (false, 1), "{notes:?}");
        assert!(notes[0].contains("reaches standing stock"), "{notes:?}");
        assert_eq!(kept(&again, spot(0.1), true), (true, Vec::new()), "control: past the arc too");
    });
}

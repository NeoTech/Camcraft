//! Pins of the carried setup grid (#7236, review of #7435): it starts at a
//! bound of the stock read from the stock's shape, never at the carried
//! columns sampled at the cell centres.

use super::{Ahead, Held, PriorPlan, box_on_lattice, carried_cuts, carried_top, stock_state};
use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, LatticeTurn};

const QUARTER_Z: [[f64; 3]; 3] = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
const SIDE_X: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];

/// A 6 x 3 body of 1 mm cells read at Z2, with one column at Z12: the
/// sampled tops of a stock whose real rib (between two centres) is higher.
fn low_body() -> Held {
    let mut dex = Dexel::block(0.0, 0.0, 6.0, 3.0, 10.0, 1.0).expect("block");
    for k in 0..dex.nx * dex.ny {
        dex.lower(k, 2.0);
    }
    dex.set(7, 12.0);
    Held::Carried(CarriedStock::Column(Body::on_floor(dex, 0.0)))
}

/// Review of #7435 (BLOCKER): the sampled tops read Z12 at most, the
/// stock's own bound says Z20. Every column - the edge and corner columns
/// of a turned, non-square lattice included - starts at the bound.
#[test]
fn a_carried_setup_grid_starts_every_column_at_the_stock_bound() {
    let turn = CarryTurn::from_matrix(QUARTER_Z, [5.0, -2.0, 0.0]).expect("a quarter turn");
    let out = box_on_lattice(low_body(), [&turn].into_iter(), 20.0).expect("a readable carry");
    assert_eq!((out.nx, out.ny), (3, 6), "the quarter turn swaps the lattice");
    for k in 0..out.nx * out.ny {
        assert_eq!(out.top_at(k), 20.0, "column {k} starts at the bound, not at its sampled top");
    }
    for k in [0, out.nx - 1, out.nx * (out.ny - 1), out.nx * out.ny - 1] {
        assert_eq!(out.top_at(k), 20.0, "corner column {k} too");
    }
}

#[test]
fn the_bound_is_carried_through_each_turn() {
    let bound = Some((Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 20.0, 5.0)));
    let none: [&CarryTurn; 0] = [];
    assert_eq!(carried_top(bound, none.into_iter()), Some(5.0), "no turn: the box top");
    let quarter = CarryTurn::from_matrix(QUARTER_Z, [0.0, 0.0, 3.0]).expect("a quarter turn");
    assert_eq!(carried_top(bound, [&quarter].into_iter()), Some(8.0), "a turn about Z keeps the height, plus its shift");
    let side = CarryTurn::from_matrix(SIDE_X, [0.0, 0.0, 0.0]).expect("a side turn");
    assert_eq!(carried_top(bound, [&side].into_iter()), Some(20.0), "a part stood on its side: the old Y span is the new height");
    assert_eq!(carried_top(bound, [&side, &side].into_iter()), Some(0.0), "upside down: the old floor is the new top");
}

#[test]
fn no_bound_is_no_top() {
    let id = CarryTurn::Lattice(LatticeTurn::IDENTITY);
    assert_eq!(carried_top(None, [&id].into_iter()), None);
    let nan = Some((Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 1.0, f64::NAN)));
    assert_eq!(carried_top(nan, [&id].into_iter()), None);
}

/// Review of #7435 (SHOULD-FIX, cost): no cut ahead in the consumer's
/// setup is no grid - nothing is replayed, and the warning stays.
#[test]
fn no_cut_ahead_in_the_setup_reads_no_grid() {
    let plan = PriorPlan {
        source: stock_state::Source::Batch(Box::new(low_body())),
        ahead: Vec::new(),
        carried: vec![(CarryTurn::Lattice(LatticeTurn::IDENTITY), Vec::new())],
        box_xy: None,
        entry_top: Some(20.0),
        carried_grid: None,
    };
    assert!(plan.simulate_setup_sure().is_err());
}

fn feed(from: Point3, to: Point3) -> Move {
    Move::new(MoveKind::Feed, from, to, Some(500.0))
}

/// The turn by `deg` about Z, then `t`.
fn about_z(deg: f64, t: [f64; 3]) -> CarryTurn {
    let (s, c) = deg.to_radians().sin_cos();
    CarryTurn::from_matrix([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]], t).expect("a turn about Z")
}

/// A 40 x 24 x 10 block at the origin of 0.5 mm cells: the plan of `ops` cut
/// in it and carried through `turns`, with nothing ahead in the last setup.
fn plan(ops: Vec<Ahead>, turns: Vec<CarryTurn>) -> PriorPlan {
    let block = Dexel::block(0.0, 0.0, 40.0, 24.0, 10.0, 0.5).expect("block");
    let bound = Some((Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 24.0, 10.0)));
    PriorPlan {
        entry_top: carried_top(bound, turns.iter()),
        source: stock_state::Source::Batch(Box::new(Held::Carried(CarriedStock::Column(Body::on_floor(block, 0.0))))),
        ahead: ops,
        carried: turns.into_iter().map(|t| (t, Vec::new())).collect(),
        box_xy: None,
        carried_grid: None,
    }
}

/// #9059 (F1): each cell that a cut of an earlier setup lowers is in the
/// turned plan of that cut, at its turned height - a straight slot and an arc,
/// through a shift, a quarter turn, 30 degrees, and two turns together.
#[test]
fn a_cut_of_an_earlier_setup_lowers_only_the_cells_it_covers_after_the_turn() {
    let line = feed(Point3::new(8.0, 6.0, 4.0), Point3::new(30.0, 6.0, 4.0));
    let arc = feed(Point3::new(26.0, 14.0, 3.0), Point3::new(14.0, 14.0, 3.0)).with_arc(Point2::new(20.0, 14.0), true);
    let r = 3.0;
    // The height that the two moves leave at a point of the first frame.
    let left = |p: Point2| {
        let slot = (p.x - p.x.clamp(8.0, 30.0)).hypot(p.y - 6.0) <= r + 1e-6;
        let (dx, dy) = (p.x - 20.0, p.y - 14.0);
        let on_arc = if dy >= 0.0 { (dx.hypot(dy) - 6.0).abs() } else { (dx.abs() - 6.0).hypot(dy) };
        if on_arc <= r + 1e-6 { 3.0 } else if slot { 4.0 } else { 10.0 }
    };
    let shift = [7.25, -3.5, 2.0];
    let cases = [
        vec![(0.0, shift)],
        vec![(90.0, shift)],
        vec![(30.0, shift)],
        vec![(90.0, shift), (-25.0, [1.0, 2.0, 0.5])],
    ];
    for case in cases {
        let turns: Vec<CarryTurn> = case.iter().map(|(d, t)| about_z(*d, *t)).collect();
        let dz: f64 = case.iter().map(|(_, t)| t[2]).sum();
        let back = |mut p: Point2| {
            for (deg, t) in case.iter().rev() {
                let (s, c) = deg.to_radians().sin_cos();
                let (x, y) = (p.x - t[0], p.y - t[1]);
                p = Point2::new(c * x + s * y, c * y - s * x);
            }
            p
        };
        let out = plan(vec![Ahead::flat_mill(r, vec![line, arc])], turns).simulate_setup_sure().expect("a grid");
        assert!((out.stock_z - 10.0 - dz).abs() < 1e-9, "{case:?}: uncut top {}", out.stock_z);
        let mut lowered = 0;
        for iy in 0..out.ny {
            for ix in 0..out.nx {
                let top = out.top_at(ix + iy * out.nx) - dz;
                lowered += usize::from(top < 9.0);
                for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5), (0.3, 0.8)] {
                    let q = Point2::new(out.x0 + (ix as f64 + u) * out.cell, out.y0 + (iy as f64 + v) * out.cell);
                    assert!(left(back(q)) <= top + 1e-6, "{case:?}: at {q:?} stock stands to {}, the grid says {top}", left(back(q)));
                }
            }
        }
        // The two cuts are about 160 + 141 mm2, less what they share.
        let area = lowered as f64 * out.cell * out.cell;
        assert!(area > 180.0, "{case:?}: the cuts count, {area} mm2");
    }
}

/// #9059: a cut from a side that is now under or beside the part says nothing
/// about its new top. Turned back upright, the cut counts again.
#[test]
fn a_cut_from_another_side_is_left_out() {
    let slot = || Ahead::flat_mill(3.0, vec![feed(Point3::new(8.0, 6.0, 4.0), Point3::new(30.0, 6.0, 4.0))]);
    let side = || CarryTurn::from_matrix(SIDE_X, [0.0; 3]).expect("a side turn");
    let lean = {
        let (s, c) = 0.01f64.sin_cos();
        CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]], [0.0; 3]).expect("a small lean")
    };
    for turns in [vec![side()], vec![side(), side()], vec![lean]] {
        assert!(plan(vec![slot()], turns).simulate_setup_sure().is_err(), "no cut counts, no grid");
    }
    let ops = [slot()];
    let quarter = side();
    assert_eq!(carried_cuts(&ops, &[&quarter; 3]).len(), 0);
    assert_eq!(carried_cuts(&ops, &[&quarter; 4]).len(), 1, "four quarter turns stand it upright again");
}

/// #9059: an operation with a leaning tool is left out, and the others of its
/// setup still count.
#[test]
fn a_leaning_cut_of_an_earlier_setup_does_not_hide_the_others() {
    let (a, b) = (Point3::new(8.0, 6.0, 4.0), Point3::new(30.0, 6.0, 4.0));
    let leaning = || Ahead::flat_mill(3.0, vec![feed(a, b).with_axis([0.6, 0.0, 0.8])]);
    let turns = || vec![about_z(0.0, [0.0; 3])];
    assert!(plan(vec![leaning()], turns()).simulate_setup_sure().is_err());
    let out = plan(vec![leaning(), Ahead::flat_mill(3.0, vec![feed(Point3::new(8.0, 16.0, 5.0), Point3::new(30.0, 16.0, 5.0))])], turns());
    let out = out.simulate_setup_sure().expect("a grid");
    let top = |x: f64, y: f64| out.top_at(((x - out.x0) / out.cell) as usize + ((y - out.y0) / out.cell) as usize * out.nx);
    assert_eq!((top(20.1, 6.1), top(20.1, 16.1)), (10.0, 5.0));
}

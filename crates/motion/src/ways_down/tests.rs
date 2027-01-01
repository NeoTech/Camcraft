//! The readings of small paths that can be worked out by hand.

use super::*;
use crate::cl::{ArcMove, ArcPlane};
use crate::geometry::cube;
use crate::stock_sim::Dexel;

const R: f64 = 3.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, Some(100.0))
}

fn arc(a: Point3, b: Point3, center: (f64, f64), plane: ArcPlane) -> Move {
    Move { arc: Some(ArcMove { center: Point2::new(center.0, center.1), ccw: true, plane }), ..feed(a, b) }
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath::new(moves)
}

/// A block from X0 to X100 and Y0 to Y100 with its top at Z10.
fn block() -> Vec<Triangle> {
    cube(p(0.0, 0.0, 0.0), p(100.0, 100.0, 10.0)).facets.to_vec()
}

fn stock(facets: &[Triangle]) -> StartStock<'_> {
    StartStock { facets: Some(facets), left: None, sure: None, known: true }
}

fn read(moves: Vec<Move>) -> WaysDown {
    WaysDown::read(&path(moves), R, &stock(&block()), Bound::Most)
}

/// Down at (x, 50) from Z12 to Z6: 4 mm under the top of the block.
fn plunge(x: f64) -> Move {
    Move::new(MoveKind::Plunge, p(x, 50.0, 12.0), p(x, 50.0, 6.0), Some(100.0))
}

#[track_caller]
fn near(what: &str, got: f64, want: f64, by: f64) {
    assert!((got - want).abs() <= by, "{what}: {got} is not {want}");
}

#[test]
fn a_way_down_is_read_by_what_stands_under_the_disc() {
    let w = read(vec![plunge(50.0)]);
    assert_eq!((w.chords, w.deepest, w.total, w.reach), (0, 4.0, 4.0, R));
    near("the whole disc", w.bulk, 4.0, 1e-9);
    // 1 mm of the disc is over the block: a segment of 0.1096 of its area.
    let w = read(vec![plunge(-2.0)]);
    assert_eq!((w.deepest, w.total), (4.0, 4.0));
    near("a segment of the disc", w.bulk, 4.0 * 0.1096, 0.1);
    near("how far in", w.reach, 0.8, 1e-9);
    // Past the block, and with 0.05 mm of its rim over it.
    for x in [-20.0, -2.95] {
        assert_eq!(read(vec![plunge(x)]), WaysDown::default(), "X{x}");
    }
}

#[test]
fn each_way_down_counts_and_one_in_two_moves_is_one() {
    let over = |a: f64, b: f64| Move::new(MoveKind::Rapid, p(a, 50.0, 12.0), p(b, 50.0, 12.0), None);
    let w = read(vec![plunge(20.0), over(20.0, 40.0), plunge(40.0), over(40.0, -20.0), plunge(-20.0)]);
    assert_eq!((w.deepest, w.total), (4.0, 8.0));
    let (top, mid, low) = (p(50.0, 50.0, 12.0), p(50.0, 50.0, 8.0), p(50.0, 50.0, 6.0));
    let w = read(vec![feed(top, mid), feed(mid, low)]);
    assert_eq!((w.deepest, w.total), (4.0, 4.0));
    // The tool starts at Z8 in the block: 2 mm to go.
    assert_eq!(read(vec![feed(mid, low)]).deepest, 2.0);
}

#[test]
fn an_earlier_feed_takes_the_stock_away_to_its_height() {
    let over = |z0: f64, z1: f64| feed(p(20.0, 50.0, z0), p(80.0, 50.0, z1));
    assert_eq!(read(vec![over(6.0, 6.0), plunge(50.0)]), WaysDown::default());
    assert_eq!(read(vec![over(7.5, 7.5), plunge(50.0)]).deepest, 1.5);
    // A slope of 1 in 10, at Z6.6 over the place. The tool leaves each point of the disc at the lowest height that it has there: the first one,
    // at X47.1, when the axis is at X50.1.
    let w = read(vec![over(9.6, 3.6), plunge(50.0)]);
    assert_eq!(w.chords, 1);
    near("the wedge", w.deepest, 0.59, 1e-6);
    // Beside the place, with half of the disc in the cut.
    let w = read(vec![feed(p(50.0, 20.0, 6.0), p(50.0, 47.0, 6.0)), plunge(50.0)]);
    assert!(w.deepest == 4.0 && w.bulk > 1.0 && w.bulk < 3.0, "{w:?}");
    // A rapid cuts nothing, and a cut that comes later neither.
    let rapid = Move::new(MoveKind::Rapid, p(20.0, 50.0, 6.0), p(80.0, 50.0, 6.0), None);
    assert_eq!(read(vec![rapid, plunge(50.0)]).deepest, 4.0);
    assert_eq!(read(vec![plunge(50.0), over(6.0, 6.0)]).deepest, 4.0);
}

#[test]
fn an_arc_takes_the_stock_away_along_its_own_line() {
    // A half circle about (50, 50) of radius 20: over (70, 50) and (50, 70), and not over its chord at (50, 50).
    let half = || arc(p(70.0, 50.0, 6.0), p(30.0, 50.0, 6.0), (50.0, 50.0), ArcPlane::Xy);
    let at = |x: f64, y: f64| Move::new(MoveKind::Plunge, p(x, y, 12.0), p(x, y, 6.0), Some(100.0));
    near("on the arc", read(vec![half(), at(50.0, 70.0)]).deepest, 0.0, 1e-9);
    assert_eq!(read(vec![half(), at(50.0, 50.0)]).deepest, 4.0);
    // Down in the plane of X and Z on a quarter of 4 mm, from Z10 at X46 to Z6 at X50.
    let down = || arc(p(46.0, 50.0, 10.0), p(50.0, 50.0, 6.0), (50.0, 10.0), ArcPlane::Xz);
    let w = read(vec![down()]);
    assert_eq!(WaysDown { slopes: 0.0, ..w }, WaysDown::default(), "an arc is no chord, and not straight");
    assert!(read(vec![down(), at(46.0, 50.0)]).deepest > 1.0);
}

#[test]
fn chords_are_the_straight_feeds_that_go_down_with_a_run() {
    let (a, b) = (p(50.0, 50.0, 9.0), p(52.0, 50.0, 8.0));
    let w = read(vec![feed(a, b), feed(b, a), Move::new(MoveKind::Rapid, a, b, None), feed(a, p(60.0, 50.0, 9.0))]);
    assert_eq!(w.chords, 1);
}

/// Down 4 mm in the block, on a quarter of a circle that starts straight down: the stock over the tool times the part of the move that goes
/// down, 16 / 3 for each mm of height. A ramp of 1 in 10 over the same height takes a tenth of 8.
#[test]
fn a_steep_way_down_into_stock_counts_more_than_a_flat_one() {
    let down = |x: f64| arc(p(x, 50.0, 10.0), p(x + 4.0, 50.0, 6.0), (x + 4.0, 10.0), ArcPlane::Xz);
    let quarter = read(vec![down(46.0)]);
    near("a quarter", quarter.slopes, 16.0 / 3.0, 0.1);
    near("a ramp", read(vec![feed(p(20.0, 50.0, 10.0), p(60.0, 50.0, 6.0))]).slopes, 0.8, 0.02);
    assert_eq!(read(vec![down(-20.0)]).slopes, 0.0, "past the block");
    // The chords of the same quarter read the same.
    let turn = |k: u32| { let a = (11.25 * f64::from(k)).to_radians(); p(50.0 - 4.0 * a.cos(), 50.0, 10.0 - 4.0 * a.sin()) };
    let chords = read((0..8).map(|k| feed(turn(k), turn(k + 1))).collect());
    near("its chords", chords.slopes, quarter.slopes, 0.03 * quarter.slopes);
    assert_eq!((quarter.chords, chords.chords), (0, 8));
    // What was cut before is not there.
    assert_eq!(read(vec![feed(p(20.0, 50.0, 6.0), p(80.0, 50.0, 6.0)), down(46.0)]).slopes, 0.0);
}

/// A step: 10 mm high to X50, 4 mm from there.
#[test]
fn the_stock_is_read_where_the_tool_is() {
    let step = [cube(p(0.0, 0.0, 0.0), p(50.0, 100.0, 10.0)).facets.to_vec(), cube(p(50.0, 0.0, 0.0), p(100.0, 100.0, 4.0)).facets.to_vec()].concat();
    let down = |x: f64| path(vec![Move::new(MoveKind::Plunge, p(x, 50.0, 12.0), p(x, 50.0, 2.0), Some(100.0))]);
    for (x, want) in [(20.0, 8.0), (80.0, 2.0)] {
        assert_eq!(WaysDown::read(&down(x), R, &stock(&step), Bound::Most).deepest, want);
    }
    // A slope reads at the height over each point.
    let slope = [Triangle::new(p(0.0, 0.0, 0.0), p(100.0, 0.0, 10.0), p(100.0, 100.0, 10.0)), Triangle::new(p(0.0, 0.0, 0.0), p(100.0, 100.0, 10.0), p(0.0, 100.0, 0.0))];
    near("a slope", WaysDown::read(&down(50.0), R, &stock(&slope), Bound::Most).deepest, 3.0 + 0.1 * (R - 0.1), 1e-6);
}

#[test]
fn what_is_cut_ahead_and_what_is_not_known_bound_the_stock() {
    let facets = block();
    let grid = |z: f64| {
        let mut d = Dexel::block(0.0, 0.0, 100.0, 100.0, 10.0, 1.0).expect("a grid");
        d.cut_chord(p(45.0, 50.0, z), p(55.0, 50.0, z), 8.0);
        d
    };
    let (left, sure) = (grid(7.0), grid(9.0));
    let (left, sure) = (Columns::of_grid(&left), Columns::of_grid(&sure));
    let t = path(vec![plunge(50.0)]);
    let deepest = |s: &StartStock<'_>, b: Bound| WaysDown::read(&t, R, s, b).deepest;
    let both = StartStock { left: Some(&left), sure: Some(&sure), ..stock(&facets) };
    assert_eq!((deepest(&both, Bound::Least), deepest(&both, Bound::Most)), (1.0, 3.0));
    // No sure grid: the block itself is the most.
    assert_eq!(deepest(&StartStock { sure: None, ..both }, Bound::Most), 4.0);
    // Past the grid nothing is read: the block itself is the most, and the least is no stock.
    let small = Dexel::block(0.0, 0.0, 30.0, 100.0, 7.0, 1.0).expect("a grid");
    let small = Columns::of_grid(&small);
    let past = StartStock { left: Some(&small), sure: Some(&small), ..both };
    assert_eq!((deepest(&past, Bound::Least), deepest(&past, Bound::Most)), (0.0, 4.0));
    // Something ahead is not known: the least is no stock.
    let open = StartStock { known: false, ..both };
    assert_eq!((deepest(&open, Bound::Least), deepest(&open, Bound::Most)), (0.0, 3.0));
    // No stock is stated: it can stand everywhere, up to where the tool comes from.
    let none = StartStock { facets: None, left: None, sure: None, known: true };
    assert_eq!((deepest(&none, Bound::Least), deepest(&none, Bound::Most)), (0.0, 6.0));
    // The least stock of a cell is the lowest one of the cells round it: the wall of the cut, 8 mm from its line, stands at Y58.
    let beside = path(vec![Move::new(MoveKind::Plunge, p(50.0, 61.6, 12.0), p(50.0, 61.6, 6.0), Some(100.0))]);
    let wall = |b: Bound| WaysDown::read(&beside, R, &StartStock { sure: Some(&left), ..both }, b).bulk;
    assert!(wall(Bound::Least) < wall(Bound::Most) - 0.01, "{} {}", wall(Bound::Least), wall(Bound::Most));
}

#[test]
fn one_worse_reading_is_enough_to_stay() {
    let old = WaysDown { chords: 36, deepest: 2.0, total: 6.0, bulk: 3.0, slopes: 5.0, reach: 1.6 };
    let new = WaysDown { chords: 0, ..old };
    assert!(new.is_better_than(&old));
    assert!(WaysDown { deepest: 0.0, total: 0.0, bulk: 0.0, slopes: 0.0, reach: 0.0, ..new }.is_better_than(&old));
    assert!(WaysDown { deepest: 2.005, total: 6.005, bulk: 3.005, reach: 1.605, slopes: 5.2, ..new }.is_better_than(&old));
    for worse in [
        WaysDown { chords: 36, ..new },
        WaysDown { deepest: 2.02, ..new },
        WaysDown { total: 6.02, ..new },
        WaysDown { bulk: 3.02, ..new },
        WaysDown { reach: 3.2, ..new },
        WaysDown { slopes: 5.3, ..new },
    ] {
        assert!(!worse.is_better_than(&old), "{worse:?}");
    }
}

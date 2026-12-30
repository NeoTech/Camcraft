//! Pins of #9670: thin metal between two walls is held whatever else the record has, the
//! limit of the search is on the safe side, and each part of the side search is needed.
//! Provenance: our own synthetic fixtures; the heights are plane geometry.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::stock_sim::cut::SimOp;
use crate::stock_sim::{CarriedStock, CarryTurn, Dexel, TiltRead};

const CELL: f64 = 0.375;
const TOP: f64 = 20.0;

fn feed(a: [f64; 3], b: [f64; 3]) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]), Some(600.0))
}

fn turn(axis: usize, deg: f64) -> CarryTurn {
    let (s, c) = deg.to_radians().sin_cos();
    let r = if axis == 0 { [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]] } else { [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]] };
    CarryTurn::from_matrix(r, [0.0; 3]).expect("turn")
}

/// The form of a tool: ball, cone and corner.
type Tip = (bool, Option<f64>, Option<f64>);
const FLAT: Tip = (false, None, None);
const BALL: Tip = (true, None, None);

fn block(half: f64) -> CarriedStock {
    CarriedStock::Column(Body::on_floor(Dexel::block(-half, -half, half, half, TOP, CELL).expect("block"), 0.0))
}

fn cut(stock: &mut CarriedStock, moves: &[Move], radius: f64, (ball, cone, corner): Tip) {
    stock.simulate(&[SimOp { moves, radius, ball, cone, corner }]).expect("cut");
}

fn body(stock: CarriedStock) -> Body {
    stock.into_body().expect("a column body")
}

/// A finish of `n` passes at low X, then a post of 0.04 x 0.04 mm at (0, 9.02) from Z10 to
/// the top of the stock.
fn post_beside(n: u32, tip: Tip) -> CarriedStock {
    let mut stock = block(20.0);
    let finish: Vec<Move> = (0..n).map(|i| -18.0 + 6.0 * f64::from(i) / f64::from(n)).map(|x| feed([x, -22.0, 10.0], [x, 22.0, 10.0])).collect();
    if n > 0 {
        cut(&mut stock, &finish, 3.0, tip);
    }
    let post = [
        feed([-5.02, -25.0, 10.0], [-5.02, 25.0, 10.0]),
        feed([5.02, -25.0, 10.0], [5.02, 25.0, 10.0]),
        feed([-25.0, 4.0, 10.0], [25.0, 4.0, 10.0]),
        feed([-25.0, 14.04, 10.0], [25.0, 14.04, 10.0]),
    ];
    cut(&mut stock, &post, 5.0, FLAT);
    stock
}

/// The top of the column over a place of the old frame after a turn about Z.
fn top_over(seen: &Body, by: &CarryTurn, x: f64, y: f64) -> f64 {
    let p = by.apply(Point3::new(x, y, 0.0));
    let k = seen.dex.col(crate::geo2d::Point2::new(p.x, p.y)).expect("on the grid");
    seen.dex.top_at(k)
}

/// A search of the sides takes seconds on a body with many cuts. The laws and the box of the
/// stock share one, and a new cut starts a new one.
#[test]
fn the_sides_of_a_body_are_searched_one_time() {
    let searches = || super::super::side_reach::SEARCHES.with(std::cell::Cell::get);
    let start = searches();
    let mut side = body(post_beside(20, BALL).carry_through(&turn(0, 90.0)).expect("carry"));
    let first = (side.side_reach(), side.holding_bounds());
    assert_eq!(searches() - start, 4, "four sides");
    assert_eq!((side.side_reach(), side.holding_bounds()), first);
    assert_eq!(searches() - start, 4, "the same body");
    let mut stock = CarriedStock::Column(side);
    // The post is at Y -20 there: a pass takes its last 2 mm off.
    cut(&mut stock, &[feed([-25.0, -23.0, -25.0], [25.0, -23.0, -25.0])], 5.0, FLAT);
    side = body(stock);
    let after = side.side_reach().expect("a side").0.y;
    assert_eq!(searches() - start, 8, "a new cut");
    assert!((after + 18.0).abs() < 0.01, "the side is at {after}");
}

/// The finish of the review of #9824. With 50 ball passes the post read 10.459 mm.
#[test]
fn a_post_is_held_beside_a_finish_of_many_passes() {
    let z30 = turn(2, 30.0);
    for (n, tip) in [(0, FLAT), (20, BALL), (50, BALL), (150, BALL), (250, FLAT), (250, BALL)] {
        let seen = body(post_beside(n, tip).carry_read(&z30, TiltRead::Covering).expect("carry"));
        let top = top_over(&seen, &z30, 0.0, 9.02);
        assert!(top >= TOP - 1e-6, "{n} passes, {tip:?}: the post reads {top}");
        // The floor between the finish and the post is not metal.
        let floor = top_over(&seen, &z30, -8.0, 0.0);
        assert!(floor < 11.0, "{n} passes, {tip:?}: the floor reads {floor}");
    }
}

/// The passes of a finish cover the crossings of each other.
#[test]
fn a_finish_adds_no_thin_metal() {
    let lines = |n| body(post_beside(n, BALL)).dex.history.expect("record").thin(CELL).len();
    let (alone, beside) = (lines(0), lines(250));
    assert!(alone >= 4, "the four corners of the post, got {alone}");
    assert!(beside < alone + 60, "250 passes: {beside} lines, {alone} without them");
}

/// A search with no pairs left counts all that the cuts can leave there as metal: the post
/// is held after a turn about Z, and on the side.
#[test]
fn past_its_limit_the_search_counts_metal() {
    let made = body(post_beside(50, BALL));
    let history = made.dex.history.as_ref().expect("record");
    let unread = features(history, CELL, 0);
    assert!(!unread.is_empty() && unread.iter().all(|f| f.unread));
    let z30 = turn(2, 30.0);
    let CarryTurn::Tilted(t) = &z30 else { panic!("a tilted turn") };
    let (mut seen, _) = made.tilted_and_exact(t).expect("carry");
    super::super::side_cross::fold_tilted_features(&mut seen, &unread, Frame::tilted(t), 0.0);
    let highest = (-2..=2).flat_map(|i| (-2..=2).map(move |j| (f64::from(i) * CELL, f64::from(j) * CELL)));
    let highest = highest.map(|(x, y)| top_over(&seen, &z30, x, 9.02 + y)).fold(f64::NEG_INFINITY, f64::max);
    assert!(highest >= TOP - 1e-6, "the columns at the post read {highest}");
    // On the side, the strip is blind and not a place.
    let x90 = turn(0, 90.0);
    let side = body(post_beside(50, BALL).carry_through(&x90).expect("carry"));
    let unread = features(side.dex.history.as_ref().expect("record"), CELL, 0);
    let (places, blind) = super::super::side_cross::side_crossings(&unread, false, 15.0, -1.0, (-20.0, 20.0), CELL);
    assert!(places.is_empty() && blind.iter().any(|b| b.0 <= 0.0 && b.1 >= 0.0), "{blind:?}");
}

/// Metal that an earlier setup cut away from another side does not come back.
#[test]
fn a_post_that_a_later_side_cut_away_is_no_metal() {
    let x90 = turn(0, 90.0);
    let mut stock = post_beside(0, FLAT).carry_through(&x90).expect("carry");
    // In this frame the old top is at -Y: a pass through all of it down to Y -15.
    cut(&mut stock, &[feed([-25.0, -20.0, -25.0], [25.0, -20.0, -25.0])], 5.0, FLAT);
    let z30 = turn(2, 30.0);
    let seen = body(stock.carry_read(&z30, TiltRead::Covering).expect("carry"));
    let history_top = top_over(&seen, &z30, 0.0, -18.5);
    assert!(history_top == f64::NEG_INFINITY || history_top < 0.0, "the post is cut away there, and reads {history_top}");
}

/// How far `side_reach` ends short of `real` on the side of the old top, over 40 places of
/// the same cuts on the grid.
fn worst(real: f64, cuts: impl Fn(&mut CarriedStock, f64)) -> f64 {
    let x90 = turn(0, 90.0);
    let short = |i: u32| {
        let mut stock = block(10.0);
        cuts(&mut stock, 0.0123 * f64::from(i));
        let (lo, _) = body(stock.carry_through(&x90).expect("carry")).side_reach().expect("a side");
        real + lo.y
    };
    most_of((0..40).map(short))
}

/// The most of how far some sides are short. None goes past the metal by more than a read.
fn most_of(short: impl Iterator<Item = f64>) -> f64 {
    let short: Vec<f64> = short.collect();
    let least = short.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(least >= -0.0065, "a side is {} mm past the metal", -least);
    short.into_iter().fold(f64::NEG_INFINITY, f64::max)
}

/// `cut_steep`: a ridge between two passes 1.4 mm apart. Its flanks are steeper than 4 to 1,
/// and no two walls of the cuts are near to its top.
#[test]
fn a_ridge_with_steep_flanks_is_held_at_each_place() {
    let cot = 1.0 / 5.0_f64.to_radians().tan();
    let short = worst(10.0 + 0.7 * cot, |stock, x| {
        // Past 1 mm from the ridge all is cut away: nothing there stands as high as it.
        cut(stock, &[feed([x - 6.0, -12.0, 10.0], [x - 6.0, 12.0, 10.0]), feed([x + 6.0, -12.0, 10.0], [x + 6.0, 12.0, 10.0])], 5.0, FLAT);
        cut(stock, &[feed([x - 0.7, -12.0, 10.0], [x - 0.7, 12.0, 10.0]), feed([x + 0.7, -12.0, 10.0], [x + 0.7, 12.0, 10.0])], 3.0, (false, Some(cot), None));
    });
    assert!(short <= 0.005, "a cone leaves {short} mm out");
}

/// The same between two passes of a large ball, 0.38 mm wide where the balls are widest. A
/// shelf that is 0.05 mm lower is read first: with a flank of 4 to 1 at the most, no read
/// beside the ridge would go closer.
#[test]
fn a_ridge_between_two_balls_is_held_at_each_place() {
    let (r, half) = (20.0_f64, 19.81_f64);
    let real = 1.0 + r - (r * r - half * half).sqrt();
    let short = worst(real, |stock, x| {
        // The ridge stands at Y -10 to -8, and the shelf at the other end, past the left ball.
        cut(stock, &[feed([x - half, -40.0, 1.0], [x - half, -8.0, 1.0]), feed([x + half, -40.0, 1.0], [x + half, 40.0, 1.0])], r, BALL);
        cut(stock, &[feed([-10.0, -40.0, real - 0.05], [-10.0, 40.0, real - 0.05])], 5.0, FLAT);
        cut(stock, &[feed([0.0, -2.9, 10.0], [0.0, 20.0, 10.0])], 5.0, FLAT);
    });
    assert!(short <= 0.005, "a ball leaves {short} mm out");
}

/// A body that is not turned: two passes 5 degrees off Y leave a tooth to -Y. The tool cuts
/// through the block, and it is narrowest at the bottom.
fn worst_tooth(radius: f64, at_bottom: f64, z: f64, tip: Tip) -> f64 {
    let (s, c) = 5.0_f64.to_radians().sin_cos();
    let short = |i: u32| {
        let (mut stock, x) = (block(10.0), 0.0123 * f64::from(i));
        for side in [-1.0, 1.0] {
            // The wall goes through (x, -7) and away from it to +Y.
            let at = |along: f64| [x + side * (along * s + at_bottom * c), -7.0 + along * c - at_bottom * s, z];
            cut(&mut stock, &[feed(at(-1.0), at(30.0))], radius, tip);
        }
        // All the metal before the tooth.
        cut(&mut stock, &[feed([-20.0, -12.0, -12.0], [20.0, -12.0, -12.0])], 5.0, FLAT);
        let clear = [feed([-20.0, -7.0, -12.0], [x - 5.6, -7.0, -12.0]), feed([20.0, -7.0, -12.0], [x + 5.6, -7.0, -12.0])];
        cut(&mut stock, &clear, 5.0, FLAT);
        let (lo, _) = body(stock).side_reach().expect("a side");
        lo.y + 7.0
    };
    most_of((0..40).map(short))
}

#[test]
fn a_tooth_between_two_walls_is_held_at_each_place() {
    let flat = worst_tooth(3.0, 3.0, -12.0, FLAT);
    assert!(flat <= 0.005, "a flat tool leaves {flat} mm out");
    let cot = 1.0 / 5.0_f64.to_radians().tan();
    let cone = worst_tooth(3.0, 12.0 / cot, -12.0, (false, Some(cot), None));
    // The film at the bottom counts as air: the tooth gets 0.02 mm shorter in 0.02 mm of height.
    assert!(cone <= 0.025, "a cone leaves {cone} mm out");
}

/// Ramps from the top and from the bottom leave an edge to -X. Beside them a wall 0.2 mm
/// further in is read first. Two floors meet there on one level, and no metal is between
/// them.
#[test]
fn an_edge_between_two_ramps_is_held_at_each_place() {
    let (x180, x90, rise) = (turn(0, 180.0), turn(0, 90.0), 5.0_f64.to_radians().tan());
    let short = |i: u32| {
        let (mut stock, z) = (block(10.0), 10.0 + 0.0123 * f64::from(i));
        // The floor is level with the end of the tool that is behind.
        let ramp = |from: f64, side: f64| -> Vec<Move> {
            let lines = (0..=20).map(|k| side * 0.5 * f64::from(k));
            lines.map(|y| feed([-20.0, y, from + rise * (-20.0 + 14.0)], [20.0, y, from + rise * (20.0 + 14.0)])).collect()
        };
        // The edge stands at Y -10 to 0. At Y 5 to 10, metal from Z14 up ends at X -8.8.
        cut(&mut stock, &ramp(z, -1.0), 5.0, FLAT);
        cut(&mut stock, &[feed([-13.8, -5.0, 14.0], [-13.8, 20.0, 14.0])], 5.0, FLAT);
        let mut stock = stock.carry_through(&x180).expect("carry");
        cut(&mut stock, &ramp(-z, 1.0), 5.0, FLAT);
        cut(&mut stock, &[feed([-20.0, -5.0, -14.0], [0.0, -5.0, -14.0])], 5.0, FLAT);
        let turned = body(stock.carry_through(&x90).expect("carry"));
        let (lo, _) = turned.side_reach().expect("a side");
        // Between two passes the round tool leaves the edge a little longer.
        lo.x + 9.0 + 5.0 - (25.0_f64 - 0.0625).sqrt()
    };
    let short = most_of((0..40).map(short));
    assert!(short <= 0.005, "a ramp leaves {short} mm out");
}

/// `side_crossings`: a tooth between four slanted slots. No end of a cut is near to it.
#[test]
fn a_tooth_between_slanted_slots_is_held_at_each_place() {
    let short = worst(TOP, |stock, x| {
        for deg in [20.0_f64, 65.0] {
            let (s, c) = deg.to_radians().sin_cos();
            for n in [-4.02, 4.02] {
                let (px, py) = (x + n * c, -n * s);
                cut(stock, &[feed([px - 30.0 * s, py - 30.0 * c, 15.0], [px + 30.0 * s, py + 30.0 * c, 15.0])], 4.0, FLAT);
            }
        }
        // All that stands past the slots.
        let round = [[-9.0, -9.0], [9.0, -9.0], [9.0, 9.0], [-9.0, 9.0], [-9.0, -9.0]];
        let moves: Vec<Move> = round.windows(2).map(|w| feed([w[0][0], w[0][1], 15.0], [w[1][0], w[1][1], 15.0])).collect();
        cut(stock, &moves, 5.0, FLAT);
    });
    assert!(short <= 0.005, "a tooth is left out by {short} mm");
}

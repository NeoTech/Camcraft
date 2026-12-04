//! #4652: the start side of the order stage keeps the old planner's
//! meaning on the rings of all the walls (`RingRef::Boundary`). Inside
//! starts at the island or the part and cuts the outer edge last; Outside
//! starts at the outer edge and cuts the island or the part last. Climb
//! keeps the uncut stock on the right of each ring: from the island out
//! the rings run counter-clockwise, from the outer edge in clockwise, and
//! a lobe where the two fronts meet is cut from its core out,
//! counter-clockwise.

use camcraft_pathkernel::guide::{Curve, GuideChoice, GuidePlanner, RingPlanner, RingRef, RingsChoice};
use camcraft_pathkernel::order::{Direction, OrderChoice, OrderPlanner, OrderStage, OrderedSet, StartSide};
use camcraft_pathkernel::{KernelRegion, Point2};

use super::guide_kit::{around, circle, pocket, rect};

const R: f64 = 4.0;
const STEP: f64 = 2.0;

fn order(r: &KernelRegion, start: StartSide, direction: Direction) -> OrderedSet {
    let g = GuideChoice::Rings(RingsChoice::new(RingRef::Boundary, 0.0, STEP, None, None).unwrap());
    let set = RingPlanner.guide(r, &g, 1e-3).unwrap().out().unwrap().clone();
    OrderStage.order(set, r, &OrderChoice { start, direction }, None).unwrap().out().unwrap().clone()
}

/// The signed area of a closed curve: above 0 when it runs counter-clockwise.
fn turn(c: &Curve) -> f64 {
    let p: Vec<Point2> = c.pts().iter().map(|q| q.at()).collect();
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f64>() / 2.0
}

/// The largest distance of a point of `c` from the origin.
fn reach(c: &Curve) -> f64 {
    c.pts().iter().map(|q| q.at().x.hypot(q.at().y)).fold(0.0, f64::max)
}

/// A 40 mm square pocket with a round island of radius 6 in its middle.
fn island_pocket() -> KernelRegion {
    let mut hole = circle(0.0, 0.0, 6.0, 96);
    hole.reverse();
    pocket(rect(-20.0, -20.0, 20.0, 20.0), vec![hole], R)
}

#[test]
fn inside_starts_at_the_island_and_cuts_the_outer_wall_last() {
    let r = island_pocket();
    let o = order(&r, StartSide::Inside, Direction::Climb);
    let (first, last) = (o.curves().first().unwrap(), o.curves().last().unwrap());
    assert!(first.k() == 0 && reach(first) < 10.5, "Inside starts at the island ring: k {} reach {}", first.k(), reach(first));
    assert!(last.k() == 0 && reach(last) > 20.0, "Inside cuts the outer wall last: k {} reach {}", last.k(), reach(last));
    assert!(o.curves().iter().all(|c| turn(c) > 0.0), "climb from the island out runs counter-clockwise");
    let conv = order(&r, StartSide::Inside, Direction::Conventional);
    assert!(conv.curves().iter().all(|c| turn(c) < 0.0), "conventional reverses each ring");
}

#[test]
fn outside_starts_at_the_outer_wall_and_cuts_the_island_last() {
    let r = island_pocket();
    let o = order(&r, StartSide::Outside, Direction::Climb);
    let (first, last) = (o.curves().first().unwrap(), o.curves().last().unwrap());
    assert!(first.k() == 0 && reach(first) > 20.0, "Outside starts at the outer wall: k {} reach {}", first.k(), reach(first));
    assert!(last.k() == 0 && reach(last) < 10.5, "Outside cuts the island ring last: k {} reach {}", last.k(), reach(last));
    // A ring of one front runs clockwise: the uncut stock is on its right
    // (inside it from the outer wall, outside it toward the island). A lobe
    // where the two fronts meet is cut from its core out, counter-clockwise.
    assert!(turn(first) < 0.0 && turn(last) < 0.0, "climb from the outer wall in runs clockwise");
}

#[test]
fn auto_on_a_closed_pocket_keeps_the_core_first_order() {
    let r = island_pocket();
    let o = order(&r, StartSide::Auto, Direction::Climb);
    assert_eq!(o.resolved(), StartSide::Inside);
    let ks: Vec<u32> = o.curves().iter().map(Curve::k).collect();
    let top = ks.iter().copied().max().unwrap();
    assert_eq!(ks[0], top, "Auto starts at the core: {ks:?}");
}

#[test]
fn outside_round_a_part_starts_at_the_stock_edge() {
    // The band round a disc of radius 12 in an 80 x 50 stock: Outside
    // starts at the stock edge, not in the middle of the band (#4652).
    let r = around(circle(0.0, 0.0, 12.0, 128), rect(-40.0, -25.0, 40.0, 25.0), R);
    for start in [StartSide::Outside, StartSide::Auto] {
        let o = order(&r, start, Direction::Climb);
        assert_eq!(o.resolved(), StartSide::Outside);
        let first = o.curves().first().unwrap();
        assert!(first.k() == 0 && reach(first) > 30.0, "{start:?} starts at the stock edge: k {} reach {}", first.k(), reach(first));
        let last = o.curves().last().unwrap();
        assert!(last.k() == 0 && reach(last) < 16.5, "{start:?} cuts the part ring last: k {} reach {}", last.k(), reach(last));
        assert!(turn(first) < 0.0 && turn(last) < 0.0, "climb from the stock edge in runs clockwise");
    }
    let o = order(&r, StartSide::Inside, Direction::Climb);
    let first = o.curves().first().unwrap();
    assert!(first.k() == 0 && reach(first) < 16.5, "Inside starts at the part: k {} reach {}", first.k(), reach(first));
    assert!(o.curves().iter().filter(|c| c.closed()).all(|c| turn(c) > 0.0), "climb from the part out runs counter-clockwise (the lobes from their core out too)");
}
